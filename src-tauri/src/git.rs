//! Lee el estado de un repositorio con el programa git instalado.
//!
//! Las acciones que cambian el repositorio están en `actions`. Aquí todo es de
//! solo lectura, salvo `fetch`, que únicamente actualiza lo que git
//! sabe del servidor y no toca los archivos ni las ramas del usuario.

use serde::Serialize;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

const LOCAL_TIMEOUT: Duration = Duration::from_secs(60);
/// Da tiempo a iniciar sesión si git abre una ventana para hacerlo.
const NETWORK_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// Una diferencia mayor se corta: la interfaz no podría mostrarla con fluidez.
const MAX_DIFF_BYTES: usize = 400_000;
const MAX_FILES: usize = 1000;
const MAX_COMMITS: &str = "200";

#[derive(Debug, PartialEq, Eq)]
pub enum GitError {
    /// El programa git no está instalado.
    Missing,
    NotARepository,
    Timeout,
    /// Falta el nombre o el correo con que git firma los commits.
    Identity,
    /// El servidor no aceptó las credenciales.
    Auth(String),
    Network(String),
    /// El servidor tiene commits que faltan aquí.
    Rejected,
    /// La acción pisaría cambios sin commit.
    LocalChanges,
    /// Archivos que chocan al combinar los commits del servidor.
    Conflicts(String),
    /// El usuario dejó una combinación a medias.
    Unfinished,
    BranchName,
    BranchExists,
    /// La dirección del repositorio no es válida.
    RemoteUrl,
    FolderExists(String),
    /// El archivo aún tiene las marcas de conflicto de git.
    Markers(String),
    /// La papelera no pudo guardar la copia de un archivo.
    Trash(String),
    Failed(String),
}

pub(crate) type Result<T> = std::result::Result<T, GitError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    Added,
    Modified,
    Deleted,
    Renamed,
    Conflicted,
    Untracked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangedFile {
    pub path: String,
    /// Ruta anterior, si git detectó que el archivo cambió de nombre.
    pub from: Option<String>,
    pub change: Change,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Carpeta del repositorio: puede estar por encima del proyecto.
    pub root: PathBuf,
    /// `None` si no hay una rama activa (HEAD separado).
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub has_remote: bool,
    pub has_commits: bool,
    /// Commits que solo están en este equipo.
    pub ahead: u32,
    /// Commits del servidor que faltan aquí, según la última consulta.
    pub behind: u32,
    /// Lista recortada a `MAX_FILES`; `file_count` tiene el total.
    pub files: Vec<ChangedFile>,
    pub file_count: usize,
    /// Última consulta al servidor, en milisegundos desde 1970.
    pub last_fetch: Option<u64>,
    /// Hay una combinación de ramas sin terminar.
    pub merging: bool,
    /// Página para crear un pull request de esta rama.
    pub pull_request: Option<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Commit {
    pub hash: String,
    pub author: String,
    /// Milisegundos desde 1970.
    pub date: u64,
    pub subject: String,
    /// Verdadero si el commit no se ha subido.
    pub local: bool,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Diff {
    pub text: String,
    pub truncated: bool,
}

fn command(dir: &Path) -> Command {
    let mut cmd = Command::new("git");
    // `core.fsmonitor` puede ejecutar un programa definido por el repositorio.
    cmd.arg("-C")
        .arg(dir)
        .args(["-c", "core.fsmonitor=false", "-c", "core.quotepath=false"])
        // Sin correo configurado, git inventaría uno con el nombre del equipo.
        .args(["-c", "user.useConfigOnly=true"])
        .env("LC_ALL", "C")
        // Sin esto, consultar el estado puede bloquear otro git en marcha.
        .env("GIT_OPTIONAL_LOCKS", "0")
        // La aplicación no tiene terminal donde escribir una contraseña.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if std::env::var_os("APPIMAGE").is_some() {
        // git debe usar las bibliotecas del sistema, no las de la AppImage.
        cmd.env_remove("LD_LIBRARY_PATH");
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub(crate) struct Output {
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: String,
    truncated: bool,
}

/// Lee hasta `limit` bytes y descarta el resto para que git pueda terminar.
fn read_limited(mut from: impl Read, limit: usize) -> (Vec<u8>, bool) {
    let mut kept = Vec::new();
    let _ = from.by_ref().take(limit as u64).read_to_end(&mut kept);
    let extra = std::io::copy(&mut from, &mut std::io::sink()).unwrap_or(0);
    (kept, extra > 0)
}

pub(crate) fn execute(
    dir: &Path,
    args: &[&str],
    limit: usize,
    timeout: Duration,
) -> Result<Output> {
    execute_with(dir, args, None, limit, timeout)
}

/// Igual que `execute`, con `input` como entrada estándar de git.
pub(crate) fn execute_with(
    dir: &Path,
    args: &[&str],
    input: Option<&[u8]>,
    limit: usize,
    timeout: Duration,
) -> Result<Output> {
    let mut cmd = command(dir);
    if input.is_some() {
        cmd.stdin(Stdio::piped());
    }
    let mut child = cmd.args(args).spawn().map_err(|e| {
        if e.kind() == ErrorKind::NotFound {
            GitError::Missing
        } else {
            GitError::Failed(e.to_string())
        }
    })?;
    if let (Some(mut stdin), Some(input)) = (child.stdin.take(), input) {
        let input = input.to_vec();
        // Si git termina sin leerlo todo, su propio error explica por qué.
        thread::spawn(move || stdin.write_all(&input));
    }
    let stdout = child.stdout.take().expect("stdout redirigido");
    let stderr = child.stderr.take().expect("stderr redirigido");
    let stdout = thread::spawn(move || read_limited(stdout, limit));
    let stderr = thread::spawn(move || read_limited(stderr, 10_000).0);

    let started = Instant::now();
    let mut pause = Duration::from_millis(1);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < timeout => {
                thread::sleep(pause);
                pause = (pause * 2).min(Duration::from_millis(50));
            }
            result => {
                // No se espera a los lectores: un proceso hijo de git podría
                // mantener abierta la salida.
                let _ = child.kill();
                let _ = child.wait();
                return Err(match result {
                    Err(e) => GitError::Failed(e.to_string()),
                    Ok(_) => GitError::Timeout,
                });
            }
        }
    };
    let (stdout, truncated) = stdout.join().unwrap_or_default();
    Ok(Output {
        code: status.code(),
        stdout,
        stderr: String::from_utf8_lossy(&stderr.join().unwrap_or_default())
            .trim()
            .to_string(),
        truncated,
    })
}

pub(crate) fn run(dir: &Path, args: &[&str]) -> Result<String> {
    let out = execute(dir, args, usize::MAX, LOCAL_TIMEOUT)?;
    if out.code == Some(0) {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(GitError::Failed(out.stderr))
    }
}

/// Carpeta raíz del repositorio que contiene `dir`.
pub(crate) fn root(dir: &Path) -> Result<PathBuf> {
    match run(dir, &["rev-parse", "--show-toplevel"]) {
        Ok(text) => Ok(PathBuf::from(text.trim_end_matches(['\r', '\n']))),
        Err(GitError::Failed(e)) if e.contains("not a git repository") => {
            Err(GitError::NotARepository)
        }
        Err(e) => Err(e),
    }
}

pub fn status(project: &Path) -> Result<Status> {
    let root = root(project)?;
    let text = run(
        &root,
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "-z",
            "--untracked-files=all",
        ],
    )?;
    let mut status = parse_status(&text);
    status.has_remote = !run(&root, &["remote"])?.trim().is_empty();
    if status.has_commits {
        status.ahead = count(&root, &local_range(&root))?;
    }
    status.last_fetch = last_fetch(&root);
    status.merging = run(&root, &["rev-parse", "--verify", "--quiet", "MERGE_HEAD"]).is_ok();
    if let Some(upstream) = &status.upstream {
        status.pull_request = crate::remote::pull_request(&root, upstream);
    }
    status.root = root;
    Ok(status)
}

fn parse_status(text: &str) -> Status {
    let mut status = Status::default();
    let mut records = text.split('\0');
    while let Some(record) = records.next() {
        let Some((kind, rest)) = record.split_once(' ') else {
            continue;
        };
        // La ruta es el último campo y puede contener espacios.
        let path = |fields: usize| rest.splitn(fields, ' ').last().unwrap_or("").to_string();
        let (path, from, change) = match kind {
            "#" => {
                parse_header(rest, &mut status);
                continue;
            }
            "1" => (path(8), None, change_of(rest)),
            "2" => (path(9), records.next().map(str::to_string), change_of(rest)),
            "u" => (path(10), None, Change::Conflicted),
            "?" => (rest.to_string(), None, Change::Untracked),
            _ => continue,
        };
        status.file_count += 1;
        if status.files.len() < MAX_FILES {
            status.files.push(ChangedFile { path, from, change });
        }
    }
    status
}

fn parse_header(header: &str, status: &mut Status) {
    match header.split_once(' ') {
        Some(("branch.oid", oid)) => status.has_commits = oid != "(initial)",
        Some(("branch.head", name)) if name != "(detached)" => {
            status.branch = Some(name.to_string());
        }
        Some(("branch.upstream", name)) => status.upstream = Some(name.to_string()),
        Some(("branch.ab", counts)) => {
            status.behind = counts
                .split_once(" -")
                .and_then(|(_, n)| n.parse().ok())
                .unwrap_or(0);
        }
        _ => {}
    }
}

/// Resume las dos letras de git: cambio preparado y cambio en la carpeta.
fn change_of(record: &str) -> Change {
    let xy = record.get(..2).unwrap_or("");
    if xy.contains('D') {
        Change::Deleted
    } else if xy.contains('R') {
        Change::Renamed
    } else if xy.contains(['A', 'C']) {
        Change::Added
    } else {
        Change::Modified
    }
}

/// Commits que solo están en este equipo. Sin rama remota se comparan con todas.
fn local_range(root: &Path) -> Vec<&'static str> {
    match run(root, &["rev-parse", "--verify", "--quiet", "@{upstream}"]) {
        Ok(_) => vec!["@{upstream}..HEAD"],
        Err(_) => vec!["HEAD", "--not", "--remotes"],
    }
}

fn count(root: &Path, range: &[&str]) -> Result<u32> {
    let args = [&["rev-list", "--count"], range].concat();
    Ok(run(root, &args)?.trim().parse().unwrap_or(0))
}

fn last_fetch(root: &Path) -> Option<u64> {
    let file = run(root, &["rev-parse", "--git-path", "FETCH_HEAD"]).ok()?;
    let modified = fs::metadata(root.join(file.trim_end())).ok()?.modified();
    let elapsed = modified.ok()?.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(elapsed.as_millis()).ok()
}

/// Relación de una carpeta con el repositorio que la contiene.
#[derive(Debug, PartialEq, Eq)]
pub struct FolderUse {
    /// Un archivo de la carpeta que git guarda, si hay alguno.
    pub tracked: Option<String>,
    /// Tiene archivos nuevos que `.gitignore` no excluye.
    pub not_ignored: bool,
}

/// Pregunta desde la carpeta superior, para usar el repositorio más cercano.
pub fn folder_use(folder: &Path) -> Result<FolderUse> {
    let (Some(parent), Some(name)) = (folder.parent(), folder.file_name()) else {
        return Err(GitError::NotARepository);
    };
    root(parent)?;
    let spec = format!(":(literal){}", name.to_string_lossy());
    let first = |options: &[&str]| -> Result<Option<String>> {
        let args = [&["ls-files", "-z"], options, &["--", &spec]].concat();
        let out = execute(parent, &args, 4096, LOCAL_TIMEOUT)?;
        if out.code != Some(0) {
            return Err(GitError::Failed(out.stderr));
        }
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        Ok(text
            .split('\0')
            .next()
            .filter(|f| !f.is_empty())
            .map(str::to_string))
    };
    Ok(FolderUse {
        tracked: first(&["--cached"])?,
        not_ignored: first(&["--others", "--exclude-standard", "--directory"])?.is_some(),
    })
}

/// Diferencias de un archivo respecto al último commit.
pub fn file_diff(project: &Path, file: &ChangedFileRef) -> Result<Diff> {
    let root = root(project)?;
    if file.untracked {
        // `--no-index` compara rutas sueltas: no debe salir del repositorio.
        let inside = dunce::canonicalize(root.join(&file.path))
            .ok()
            .zip(dunce::canonicalize(&root).ok())
            .is_some_and(|(path, root)| path.starts_with(root));
        if !inside {
            return Err(GitError::Failed(file.path.clone()));
        }
        return diff(&root, &["--no-index", "--", "/dev/null", &file.path]);
    }
    let base = if run(&root, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_ok() {
        "HEAD".to_string()
    } else {
        // Sin commits, se compara con un árbol vacío.
        run(&root, &["hash-object", "-t", "tree", "--stdin"])?
            .trim()
            .to_string()
    };
    // `:(literal)` evita que git interprete `*` o `[` en el nombre.
    let path = format!(":(literal){}", file.path);
    let from = file.from.as_ref().map(|f| format!(":(literal){f}"));
    let mut args = vec!["-M", &base, "--", &path];
    args.extend(from.as_deref());
    diff(&root, &args)
}

#[derive(Debug, serde::Deserialize)]
pub struct ChangedFileRef {
    pub path: String,
    pub from: Option<String>,
    pub untracked: bool,
}

pub fn commit_diff(project: &Path, hash: &str) -> Result<Diff> {
    // Solo se aceptan identificadores: así no se puede colar una opción de git.
    if hash.len() < 7 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(GitError::Failed(hash.to_string()));
    }
    let root = root(project)?;
    limited(
        &root,
        &[
            "show",
            "--format=",
            "--patch",
            "--first-parent",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            hash,
        ],
    )
}

fn diff(root: &Path, args: &[&str]) -> Result<Diff> {
    let fixed: &[&str] = &["diff", "--no-color", "--no-ext-diff", "--no-textconv"];
    limited(root, &[fixed, args].concat())
}

fn limited(root: &Path, args: &[&str]) -> Result<Diff> {
    let out = execute(root, args, MAX_DIFF_BYTES, LOCAL_TIMEOUT)?;
    // `diff --no-index` termina con 1 cuando hay diferencias.
    if !matches!(out.code, Some(0 | 1)) || (out.stdout.is_empty() && !out.stderr.is_empty()) {
        return Err(GitError::Failed(out.stderr));
    }
    Ok(Diff {
        text: String::from_utf8_lossy(&out.stdout).into_owned(),
        truncated: out.truncated,
    })
}

/// Últimos commits de la rama actual.
pub fn history(project: &Path) -> Result<Vec<Commit>> {
    let root = root(project)?;
    if run(&root, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_err() {
        return Ok(Vec::new());
    }
    let range = local_range(&root);
    let local = run(&root, &[&["rev-list"], range.as_slice()].concat())?;
    let local: std::collections::HashSet<&str> = local.lines().collect();
    let log = run(
        &root,
        &[
            "log",
            "-z",
            "--no-show-signature",
            "--max-count",
            MAX_COMMITS,
            "--format=%H%x1f%an%x1f%ct%x1f%s",
        ],
    )?;
    Ok(log
        .split('\0')
        .filter_map(|record| {
            let mut fields = record.splitn(4, '\x1f');
            let hash = fields.next().filter(|h| !h.is_empty())?;
            Some(Commit {
                author: fields.next()?.to_string(),
                date: fields.next()?.parse::<u64>().ok()? * 1000,
                subject: fields.next()?.to_string(),
                local: local.contains(hash),
                hash: hash.to_string(),
            })
        })
        .collect())
}

/// Pregunta al servidor si hay commits nuevos. No los baja a la rama.
pub fn fetch(project: &Path) -> Result<()> {
    let root = root(project)?;
    let out = execute(&root, &["fetch", "--quiet"], 10_000, NETWORK_TIMEOUT)?;
    if out.code == Some(0) {
        Ok(())
    } else {
        Err(crate::actions::explain(&out.stderr))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Tree, commit_all as commit, git, try_git, with_remote};

    fn write(dir: &Path, name: &str, text: &str) {
        fs::write(dir.join(name), text).unwrap();
    }

    fn changes(dir: &Path) -> Vec<(String, Change)> {
        let mut list: Vec<_> = status(dir)
            .unwrap()
            .files
            .into_iter()
            .map(|f| (f.path, f.change))
            .collect();
        list.sort_by(|a, b| a.0.cmp(&b.0));
        list
    }

    fn file(path: &str, untracked: bool) -> ChangedFileRef {
        ChangedFileRef {
            path: path.into(),
            from: None,
            untracked,
        }
    }

    #[test]
    fn a_folder_without_git_is_reported() {
        let t = Tree::new();
        assert_eq!(status(t.root()), Err(GitError::NotARepository));
    }

    #[test]
    fn a_clean_project_has_nothing_pending() {
        let (_t, a, _) = with_remote();
        let s = status(&a).unwrap();
        assert_eq!(s.branch.as_deref(), Some("main"));
        assert_eq!(s.upstream.as_deref(), Some("origin/main"));
        assert!(s.has_remote && s.has_commits && s.files.is_empty());
        assert_eq!((s.ahead, s.behind), (0, 0));
    }

    #[test]
    fn counts_commits_to_push_and_to_pull() {
        let (_t, a, b) = with_remote();
        write(&b, "b.txt", "b\n");
        commit(&b, "de b");
        git(&b, &["push", "-q"]);
        write(&a, "a.txt", "a\n");
        commit(&a, "de a");

        // Antes de consultar al servidor no se conoce el commit de `b`.
        assert_eq!(status(&a).unwrap().behind, 0);
        fetch(&a).unwrap();
        let s = status(&a).unwrap();
        assert_eq!((s.ahead, s.behind), (1, 1));
        assert!(s.last_fetch.is_some());
        // Consultar no cambia los archivos.
        assert!(!a.join("b.txt").exists());

        let log = history(&a).unwrap();
        let log: Vec<_> = log.iter().map(|c| (c.subject.as_str(), c.local)).collect();
        assert_eq!(log, vec![("de a", true), ("primero", false)]);
    }

    #[test]
    fn a_branch_that_was_never_pushed_counts_its_own_commits() {
        let (_t, a, _) = with_remote();
        git(&a, &["checkout", "-q", "-b", "nueva"]);
        write(&a, "x.txt", "x\n");
        commit(&a, "en la rama nueva");
        let s = status(&a).unwrap();
        assert_eq!(s.upstream, None);
        assert_eq!(s.ahead, 1);
    }

    #[test]
    fn without_a_remote_every_commit_is_local() {
        let t = Tree::new();
        git(t.root(), &["init", "-q", "-b", "main"]);
        write(t.root(), "a.txt", "a\n");
        let s = status(t.root()).unwrap();
        assert!(!s.has_commits && !s.has_remote);
        assert!(history(t.root()).unwrap().is_empty());

        commit(t.root(), "uno");
        let s = status(t.root()).unwrap();
        assert!(!s.has_remote);
        assert_eq!(s.ahead, 1);
        assert!(history(t.root()).unwrap()[0].local);
    }

    #[test]
    fn recognizes_each_kind_of_change() {
        let (_t, a, _) = with_remote();
        write(&a, "borrar.txt", "adiós\n");
        write(&a, "mover.txt", "contenido que no cambia\n");
        commit(&a, "base");

        write(&a, "uno.txt", "otro\n");
        fs::remove_file(a.join("borrar.txt")).unwrap();
        git(&a, &["mv", "mover.txt", "movido con espacios.txt"]);
        write(&a, "canción ñ.txt", "nuevo\n");
        write(&a, "preparado.txt", "nuevo\n");
        git(&a, &["add", "preparado.txt"]);

        assert_eq!(
            changes(&a),
            vec![
                ("borrar.txt".into(), Change::Deleted),
                ("canción ñ.txt".into(), Change::Untracked),
                ("movido con espacios.txt".into(), Change::Renamed),
                ("preparado.txt".into(), Change::Added),
                ("uno.txt".into(), Change::Modified),
            ]
        );
        let s = status(&a).unwrap();
        let moved = s.files.iter().find(|f| f.change == Change::Renamed);
        assert_eq!(moved.unwrap().from.as_deref(), Some("mover.txt"));
    }

    #[test]
    fn recognizes_conflicts_and_a_detached_head() {
        let (_t, a, _) = with_remote();
        git(&a, &["checkout", "-q", "-b", "otra"]);
        write(&a, "uno.txt", "otra\n");
        commit(&a, "en otra");
        git(&a, &["checkout", "-q", "main"]);
        write(&a, "uno.txt", "main\n");
        commit(&a, "en main");
        assert!(try_git(&a, &["merge", "otra"]).is_err());
        assert_eq!(changes(&a), vec![("uno.txt".into(), Change::Conflicted)]);

        git(&a, &["reset", "-q", "--hard"]);
        git(&a, &["checkout", "-q", "--detach"]);
        assert_eq!(status(&a).unwrap().branch, None);
    }

    #[test]
    fn shows_the_difference_of_each_file() {
        let (_t, a, _) = with_remote();
        write(&a, "uno.txt", "dos\n");
        write(&a, "nuevo[1].txt", "hola\n");
        let text = file_diff(&a, &file("uno.txt", false)).unwrap().text;
        assert!(text.contains("\n-uno") && text.contains("\n+dos"));
        let text = file_diff(&a, &file("nuevo[1].txt", true)).unwrap().text;
        assert!(text.contains("\n+hola"));
        // Un archivo de fuera del repositorio no se puede leer por esta vía.
        assert!(file_diff(&a, &file("../b/uno.txt", true)).is_err());

        commit(&a, "cambio");
        let hash = &history(&a).unwrap()[0].hash;
        assert!(commit_diff(&a, hash).unwrap().text.contains("\n+dos"));
        assert!(commit_diff(&a, "--output=x").is_err());
    }

    #[test]
    fn shows_differences_before_the_first_commit() {
        let t = Tree::new();
        git(t.root(), &["init", "-q"]);
        write(t.root(), "a.txt", "hola\n");
        git(t.root(), &["add", "a.txt"]);
        let text = file_diff(t.root(), &file("a.txt", false)).unwrap().text;
        assert!(text.contains("\n+hola"));
    }

    #[test]
    fn a_huge_difference_is_truncated() {
        let (_t, a, _) = with_remote();
        write(&a, "grande.txt", &"línea\n".repeat(200_000));
        let diff = file_diff(&a, &file("grande.txt", true)).unwrap();
        assert!(diff.truncated && diff.text.len() <= MAX_DIFF_BYTES + 3);
    }

    #[test]
    fn a_failed_fetch_explains_why() {
        let (t, a, _) = with_remote();
        fs::remove_dir_all(t.path("servidor")).unwrap();
        assert!(matches!(fetch(&a), Err(GitError::Failed(e)) if !e.is_empty()));
    }
}
