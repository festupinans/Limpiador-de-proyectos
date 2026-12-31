//! Crear repositorios, copiarlos de un servidor y conectar con él.

use crate::actions::act;
use crate::detect::ProjectKind;
use crate::git::{self, GitError, Result, execute, root, run};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Un proyecto grande con una conexión lenta puede tardar horas.
const CLONE_TIMEOUT: Duration = Duration::from_secs(12 * 60 * 60);

/// Copia un repositorio en una carpeta nueva dentro de `parent`.
pub fn clone(url: &str, parent: &Path) -> Result<PathBuf> {
    let url = checked(url)?;
    let name = folder_name(url).ok_or(GitError::RemoteUrl)?;
    let target = parent.join(name);
    if fs::symlink_metadata(&target).is_ok() {
        return Err(GitError::FolderExists(target.display().to_string()));
    }
    let args = ["clone", "--quiet", "--", url, name];
    crate::actions::check(execute(parent, &args, 10_000, CLONE_TIMEOUT)?)?;
    Ok(target)
}

/// Rechaza opciones de git y `transporte::`, que puede ejecutar programas.
fn checked(url: &str) -> Result<&str> {
    let url = url.trim();
    let valid = !url.starts_with('-')
        && !url.contains("::")
        && url.contains([':', '/'])
        && !url.contains(|c: char| c.is_control());
    valid.then_some(url).ok_or(GitError::RemoteUrl)
}

fn folder_name(url: &str) -> Option<&str> {
    let url = url.trim_end_matches(['/', '\\']);
    let name = url.rsplit(['/', '\\', ':']).next()?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    (!name.is_empty() && name != "." && name != "..").then_some(name)
}

/// Activa git en un proyecto que no lo usa. No hace ningún commit.
pub fn init(project: &Path, kind: ProjectKind) -> Result<()> {
    match root(project) {
        Err(GitError::NotARepository) => {}
        Ok(_) => return Ok(()),
        Err(e) => return Err(e),
    }
    act(project, &["init", "--quiet", "--initial-branch=main"])?;
    // Sin esto, el primer commit incluiría todo lo regenerable. Nunca
    // reemplaza un `.gitignore` que ya exista.
    match fs::File::create_new(project.join(".gitignore")) {
        Ok(mut file) => file
            .write_all(ignored(project, kind).as_bytes())
            .map_err(|e| GitError::Failed(e.to_string())),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(GitError::Failed(e.to_string())),
    }
}

fn ignored(project: &Path, kind: ProjectKind) -> String {
    let mut lines = match kind {
        ProjectKind::Unity => vec![
            "/Library/",
            "/Temp/",
            "/Logs/",
            "/obj/",
            "/Build/",
            "/Builds/",
            "/UserSettings/",
            "/*.csproj",
            "/*.sln",
            "/*.slnx",
        ],
        ProjectKind::Unreal => vec![
            "/Intermediate/",
            "/DerivedDataCache/",
            "/Saved/",
            "/Plugins/**/Intermediate/",
            "/*.sln",
        ],
        ProjectKind::Web => vec![
            "node_modules/",
            ".next/",
            ".nuxt/",
            ".svelte-kit/",
            ".turbo/",
            ".parcel-cache/",
            ".angular/cache/",
            ".venv/",
            "venv/",
            "__pycache__/",
            ".env",
            ".env.*",
            "!.env.example",
        ],
    };
    // Los binarios solo se pueden volver a crear si está el código.
    if kind == ProjectKind::Unreal && project.join("Source").is_dir() {
        lines.push("/Binaries/");
    }
    if kind == ProjectKind::Web && project.join("composer.json").is_file() {
        lines.push("vendor/");
    }
    lines.extend([".vs/", ".DS_Store", "Thumbs.db", ""]);
    lines.join("\n")
}

/// Conecta un repositorio que todavía no tiene servidor.
pub fn connect(project: &Path, url: &str) -> Result<()> {
    act(&root(project)?, &["remote", "add", "origin", checked(url)?])
}

/// Página para crear un pull request de la rama actual, si ya se subió y su
/// servidor es conocido.
pub fn pull_request(root: &Path, upstream: &str) -> Option<String> {
    let remotes = run(root, &["remote"]).ok()?;
    let (remote, branch) = remotes.lines().find_map(|remote| {
        let branch = upstream.strip_prefix(remote)?.strip_prefix('/')?;
        Some((remote, branch))
    })?;
    let head = format!("refs/remotes/{remote}/HEAD");
    let main = run(root, &["symbolic-ref", "--quiet", "--short", &head]);
    let is_main = match &main {
        Ok(name) => name.trim() == upstream,
        Err(_) => branch == "main" || branch == "master",
    };
    if is_main {
        return None;
    }
    let url = run(root, &["remote", "get-url", remote]).ok()?;
    pull_request_page(url.trim(), branch)
}

fn pull_request_page(url: &str, branch: &str) -> Option<String> {
    let (host, path) = if let Some((scheme, rest)) = url.split_once("://") {
        let (host, path) = rest.split_once('/')?;
        let host = host.rsplit('@').next()?;
        // El puerto de ssh no sirve para la página web.
        let host = if scheme == "ssh" {
            host.split(':').next()?
        } else {
            host
        };
        (host, path)
    } else {
        let (host, path) = url.split_once(':')?;
        (host.rsplit('@').next()?, path)
    };
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let safe = |s: &str, more: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || more.contains(c))
    };
    if !safe(host, ".-:") || !safe(path, "/._-~") {
        return None;
    }
    let branch = encode(branch);
    if host.contains("github") {
        Some(format!("https://{host}/{path}/compare/{branch}?expand=1"))
    } else if host.contains("gitlab") {
        Some(format!(
            "https://{host}/{path}/-/merge_requests/new?merge_request%5Bsource_branch%5D={branch}"
        ))
    } else {
        None
    }
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// La página para el estado actual del proyecto.
pub fn current_pull_request(project: &Path) -> Result<String> {
    let page = git::status(project)?.pull_request;
    page.ok_or_else(|| GitError::Failed("pull request".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Tree, git, with_remote};

    #[test]
    fn clones_into_a_new_folder() {
        let (t, _, _) = with_remote();
        t.dir("copias");
        let server = t.path("servidor");
        let server = server.to_str().unwrap();
        let copy = clone(server, &t.path("copias")).unwrap();
        assert_eq!(copy, t.path("copias/servidor"));
        assert!(copy.join("uno.txt").is_file());
        assert!(matches!(
            clone(server, &t.path("copias")),
            Err(GitError::FolderExists(_))
        ));
        for bad in [
            "--upload-pack=x",
            "ext::sh -c x/y",
            "nada",
            "",
            "https://x/..",
        ] {
            assert_eq!(clone(bad, &t.path("copias")), Err(GitError::RemoteUrl));
        }
    }

    #[test]
    fn names_the_folder_like_git() {
        let same = [
            "https://github.com/yo/juego.git",
            "git@gitlab.com:yo/juego.git",
            "https://github.com/yo/juego/",
            "servidor:juego.git",
        ];
        for url in same {
            assert_eq!(folder_name(url), Some("juego"), "{url}");
        }
    }

    #[test]
    fn starts_git_without_touching_an_existing_gitignore() {
        let t = Tree::new();
        t.file("Library/x", 1);
        t.file("Assets/Library/mio.txt", 1);
        init(t.root(), ProjectKind::Unity).unwrap();
        let new = git(
            t.root(),
            &["status", "--porcelain", "--untracked-files=all"],
        );
        assert_eq!(new, "?? .gitignore\n?? Assets/Library/mio.txt\n");

        let t = Tree::new();
        t.text(".gitignore", "mío\n");
        init(t.root(), ProjectKind::Web).unwrap();
        let text = fs::read_to_string(t.path(".gitignore")).unwrap();
        assert_eq!(text, "mío\n");
    }

    #[test]
    fn connects_only_once() {
        let t = Tree::new();
        git(t.root(), &["init", "-q"]);
        connect(t.root(), " https://github.com/yo/juego.git ").unwrap();
        let url = git(t.root(), &["remote", "get-url", "origin"]);
        assert_eq!(url, "https://github.com/yo/juego.git\n");
        assert!(connect(t.root(), "https://github.com/yo/otro.git").is_err());
    }

    #[test]
    fn builds_the_pull_request_page() {
        let page = pull_request_page;
        let github = "https://github.com/yo/juego/compare/idea/nueva%231?expand=1";
        for url in [
            "https://github.com/yo/juego.git",
            "https://token@github.com/yo/juego",
            "git@github.com:yo/juego.git",
            "ssh://git@github.com:22/yo/juego.git",
        ] {
            assert_eq!(page(url, "idea/nueva#1").as_deref(), Some(github), "{url}");
        }
        assert_eq!(
            page("git@gitlab.com:grupo/sub/juego.git", "idea").unwrap(),
            "https://gitlab.com/grupo/sub/juego/-/merge_requests/new?merge_request%5Bsource_branch%5D=idea"
        );
        assert_eq!(page("/srv/github/juego", "idea"), None);
        assert_eq!(page("https://ejemplo.com/yo/juego", "idea"), None);
    }
}
