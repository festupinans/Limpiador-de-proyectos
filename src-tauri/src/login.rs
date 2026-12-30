//! Inicio de sesión con Google en el navegador del sistema (OAuth con PKCE).
//!
//! La sesión solo identifica a la persona: se guarda su nombre y su correo, y
//! los permisos que entrega Google se descartan sin guardarlos.
//! <https://developers.google.com/identity/protocols/oauth2/native-app>

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

const LOGIN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// Identificador estable de Google: el correo puede cambiar.
    pub id: String,
    pub name: Option<String>,
    pub email: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LoginError {
    Cancelled,
    /// Nadie terminó de iniciar sesión a tiempo.
    Timeout,
    Failed(String),
}

type Result<T> = std::result::Result<T, LoginError>;

fn failed(error: impl ToString) -> LoginError {
    LoginError::Failed(error.to_string())
}

pub struct Google {
    pub client_id: &'static str,
    /// Google lo exige también a las aplicaciones de escritorio, aunque aclara
    /// que en ellas no puede ser confidencial. La protección la da PKCE.
    pub client_secret: &'static str,
    pub auth_url: String,
    pub token_url: String,
}

/// Cliente de escritorio registrado en Google. Es un dato público.
const CLIENT_ID: &str = "830251683195-rgn67qfv5blr2bi0p8sedgcf7nl2n3pb.apps.googleusercontent.com";

/// `None` si la aplicación se compiló sin `GOOGLE_CLIENT_SECRET`: entonces no
/// se ofrece iniciar sesión, porque Google lo rechazaría.
pub fn google() -> Option<Google> {
    let client_secret = option_env!("GOOGLE_CLIENT_SECRET").filter(|v| !v.is_empty())?;
    Some(Google {
        client_id: CLIENT_ID,
        client_secret,
        auth_url: "https://accounts.google.com/o/oauth2/v2/auth".into(),
        token_url: "https://oauth2.googleapis.com/token".into(),
    })
}

/// Abre el navegador con `open` y espera a que la persona termine.
pub fn login(
    google: &Google,
    open: impl FnOnce(&str) -> std::result::Result<(), String>,
    cancelled: impl Fn() -> bool,
) -> Result<Account> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(failed)?;
    let port = listener.local_addr().map_err(failed)?.port();
    let redirect = format!("http://127.0.0.1:{port}");
    let (state, nonce, verifier) = (random()?, random()?, random()?);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
    let query = encode(&[
        ("client_id", google.client_id),
        ("redirect_uri", &redirect),
        ("response_type", "code"),
        ("scope", "openid email profile"),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("state", &state),
        ("nonce", &nonce),
        ("prompt", "select_account"),
    ]);
    open(&format!("{}?{query}", google.auth_url)).map_err(LoginError::Failed)?;

    let code = wait_for_code(&listener, &state, cancelled)?;
    let form = [
        ("client_id", google.client_id),
        ("client_secret", google.client_secret),
        ("code", &code),
        ("code_verifier", &verifier),
        ("grant_type", "authorization_code"),
        ("redirect_uri", &redirect),
    ];
    let token = exchange(&google.token_url, &encode(&form))?;
    read_account(&token, google.client_id, &nonce)
}

/// 32 bytes al azar, en letras que valen dentro de una dirección.
fn random() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(failed)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn encode(pairs: &[(&str, &str)]) -> String {
    let escape = |text: &str| -> String {
        text.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                    char::from(b).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    let pairs: Vec<_> = pairs
        .iter()
        .map(|(key, value)| format!("{key}={}", escape(value)))
        .collect();
    pairs.join("&")
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                i += 2;
            }
            (b'+', _) => out.push(b' '),
            (byte, _) => out.push(byte),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Espera la vuelta del navegador. Ignora cualquier petición sin el `state`
/// de este intento, porque otro programa o página podría enviarla.
fn wait_for_code(
    listener: &TcpListener,
    state: &str,
    cancelled: impl Fn() -> bool,
) -> Result<String> {
    listener.set_nonblocking(true).map_err(failed)?;
    let started = Instant::now();
    loop {
        if cancelled() {
            return Err(LoginError::Cancelled);
        }
        if started.elapsed() > LOGIN_TIMEOUT {
            return Err(LoginError::Timeout);
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(answer) = answer(stream, state) {
                    return answer;
                }
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(100));
            }
            Err(e) => return Err(failed(e)),
        }
    }
}

fn answer(mut stream: TcpStream, state: &str) -> Option<Result<String>> {
    stream.set_nonblocking(false).ok()?;
    // El navegador puede abrir una conexión de más y no escribir nada en ella.
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut request = Vec::new();
    let mut buffer = [0; 2048];
    while !request.contains(&b'\n') && request.len() < 16_384 {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(n) => request.extend_from_slice(&buffer[..n]),
        }
    }
    let request = String::from_utf8_lossy(&request);
    let target = request.lines().next()?.strip_prefix("GET /")?;
    let query = target.split(' ').next()?.strip_prefix('?').unwrap_or("");
    let value = |name: &str| {
        query.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            (key == name).then(|| decode(value))
        })
    };
    if value("state").as_deref() != Some(state) {
        let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
        return None;
    }
    let result = match (value("code"), value("error")) {
        (Some(code), _) => Ok(code),
        (None, Some(e)) if e == "access_denied" => Err(LoginError::Cancelled),
        (None, e) => Err(LoginError::Failed(e.unwrap_or_default())),
    };
    let body = "<!doctype html><meta charset=utf-8><title>Limpiador de proyectos</title>\
        <p style='font:18px system-ui;margin:20vh auto;max-width:24em;text-align:center'>\
        Ya puedes cerrar esta página y volver a la aplicación.<br><br>\
        You can close this page and return to the app.";
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    Some(result)
}

/// Cambia el código por los datos de la persona, firmados por Google.
fn exchange(url: &str, form: &str) -> Result<String> {
    #[derive(Deserialize)]
    struct Answer {
        id_token: Option<String>,
        error: Option<String>,
        error_description: Option<String>,
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(REQUEST_TIMEOUT))
        // Así se puede leer el motivo que envía Google con un error 400.
        .http_status_as_error(false)
        .build()
        .into();
    let mut response = agent
        .post(url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(form)
        .map_err(failed)?;
    let text = response.body_mut().read_to_string().map_err(failed)?;
    let answer: Answer = serde_json::from_str(&text).map_err(failed)?;
    answer.id_token.ok_or_else(|| {
        let reason = [answer.error, answer.error_description];
        let reason: Vec<_> = reason.into_iter().flatten().collect();
        LoginError::Failed(reason.join(": "))
    })
}

/// Lee los datos de la persona. No hace falta comprobar la firma: llegan
/// directamente de Google por una conexión cifrada.
/// <https://developers.google.com/identity/openid-connect/openid-connect#validatinganidtoken>
fn read_account(token: &str, client_id: &str, nonce: &str) -> Result<Account> {
    #[derive(Deserialize)]
    struct Claims {
        iss: String,
        aud: String,
        nonce: Option<String>,
        sub: String,
        name: Option<String>,
        email: String,
    }
    let payload = token.split('.').nth(1).unwrap_or("");
    let bytes = URL_SAFE_NO_PAD.decode(payload).map_err(failed)?;
    let claims: Claims = serde_json::from_slice(&bytes).map_err(failed)?;
    let issuer = claims.iss.trim_start_matches("https://");
    if issuer != "accounts.google.com"
        || claims.aud != client_id
        || claims.nonce.as_deref() != Some(nonce)
    {
        return Err(LoginError::Failed("id_token".into()));
    }
    Ok(Account {
        id: claims.sub,
        name: claims.name,
        email: claims.email,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(url: &str) -> String {
        let (host, path) = url["http://".len()..].split_once('/').unwrap();
        let mut stream = TcpStream::connect(host).unwrap();
        write!(stream, "GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
        let mut text = String::new();
        stream.read_to_string(&mut text).unwrap();
        text
    }

    fn param(text: &str, name: &str) -> String {
        let query = text.split_once('?').map_or(text, |(_, q)| q);
        let pair = query
            .split('&')
            .find_map(|p| p.strip_prefix(&format!("{name}=")));
        decode(pair.unwrap_or_else(|| panic!("falta {name} en {text}")))
    }

    /// Responde una vez como Google y devuelve el formulario que recibió.
    fn token_server(
        status: &'static str,
        body: impl FnOnce() -> String + Send + 'static,
    ) -> (String, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/token", listener.local_addr().unwrap());
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut text = String::new();
            let mut buffer = [0; 4096];
            loop {
                let n = stream.read(&mut buffer).unwrap();
                text.push_str(&String::from_utf8_lossy(&buffer[..n]));
                if text.contains("redirect_uri=") || n == 0 {
                    break;
                }
            }
            let body = body();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            text.split_once("\r\n\r\n").unwrap().1.to_string()
        });
        (url, server)
    }

    fn google(token_url: String) -> Google {
        Google {
            client_id: "cliente",
            client_secret: "clave",
            auth_url: "https://ejemplo/auth".into(),
            token_url,
        }
    }

    fn id_token(aud: &str, nonce: &str) -> String {
        let claims = serde_json::json!({
            "iss": "https://accounts.google.com", "aud": aud, "nonce": nonce,
            "sub": "123", "name": "Ana Ñu", "email": "ana@example.com",
        });
        format!("x.{}.x", URL_SAFE_NO_PAD.encode(claims.to_string()))
    }

    #[test]
    fn signs_in_through_the_browser() {
        let (send, receive) = std::sync::mpsc::channel::<String>();
        let (url, server) = token_server("200 OK", move || {
            let nonce = receive.recv().unwrap();
            format!(r#"{{"id_token":"{}"}}"#, id_token("cliente", &nonce))
        });
        let mut challenge = String::new();
        let account = login(
            &google(url),
            |auth| {
                challenge = param(auth, "code_challenge");
                send.send(param(auth, "nonce")).unwrap();
                let back = param(auth, "redirect_uri");
                let state = param(auth, "state");
                thread::spawn(move || {
                    // Una petición ajena no interrumpe ni engaña al inicio de sesión.
                    assert!(get(&format!("{back}/?code=falso&state=otro")).contains("404"));
                    assert!(get(&format!("{back}/favicon.ico")).contains("404"));
                    let page = get(&format!("{back}/?state={state}&code=4%2Fabc"));
                    assert!(page.contains("200 OK"));
                });
                Ok(())
            },
            || false,
        )
        .unwrap();
        assert_eq!(account.name.as_deref(), Some("Ana Ñu"));
        assert_eq!(account.email, "ana@example.com");

        let form = server.join().unwrap();
        assert_eq!(param(&form, "code"), "4/abc");
        assert_eq!(param(&form, "client_secret"), "clave");
        let verifier = param(&form, "code_verifier");
        assert_eq!(URL_SAFE_NO_PAD.encode(Sha256::digest(verifier)), challenge);
    }

    #[test]
    fn stops_when_the_person_cancels() {
        let nowhere = google("http://127.0.0.1:1".into());
        let result = login(&nowhere, |_| Ok(()), || true);
        assert_eq!(result, Err(LoginError::Cancelled));

        let denied = |auth: &str| {
            let (back, state) = (param(auth, "redirect_uri"), param(auth, "state"));
            thread::spawn(move || get(&format!("{back}/?error=access_denied&state={state}")));
            Ok(())
        };
        assert_eq!(
            login(&nowhere, denied, || false),
            Err(LoginError::Cancelled)
        );
    }

    #[test]
    fn shows_why_google_refused() {
        let (url, _server) = token_server("400 Bad Request", || {
            r#"{"error":"invalid_request","error_description":"client_secret is missing."}"#.into()
        });
        let reason = "invalid_request: client_secret is missing.".to_string();
        assert_eq!(
            exchange(&url, "redirect_uri=x"),
            Err(LoginError::Failed(reason))
        );
    }

    #[test]
    fn rejects_data_meant_for_another_app_or_attempt() {
        assert!(read_account(&id_token("cliente", "n"), "cliente", "n").is_ok());
        assert!(read_account(&id_token("otro", "n"), "cliente", "n").is_err());
        assert!(read_account(&id_token("cliente", "viejo"), "cliente", "n").is_err());
        assert!(read_account("basura", "cliente", "n").is_err());
    }
}
