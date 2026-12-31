//! Comprobaciones que deciden si una carpeta regenerable se puede borrar.

use crate::detect::{self, ProjectKind, is_real_dir};
use crate::git::{self, GitError};
use crate::rules::{Candidate, Recovery, Selection};
use rayon::prelude::*;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use sysinfo::{ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind};

/// Motivo que impide borrar. El texto es el archivo, el programa o el detalle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "code", content = "detail")]
pub enum Blocker {
    /// git guarda archivos de esta carpeta: son parte del proyecto.
    Tracked(String),
    /// Contiene un archivo que no se regenera, como `.env` o una clave.
    Protected(String),
    /// Contiene otro repositorio, que podría tener trabajo sin subir.
    Repository(String),
    /// git no pudo responder, así que no se sabe si la carpeta es segura.
    GitFailed(String),
    /// Parte de la carpeta no se puede leer ni comprobar.
    Unreadable(String),
    /// Ya no es una carpeta regenerable de este proyecto.
    NotRegenerable,
    /// El usuario pidió no borrarla nunca.
    Ignored,
    /// Un programa está usando el proyecto.
    InUse(String),
    /// No se pudo consultar qué programas están abiertos.
    ProgramsUnknown(String),
}

/// Motivo para que el usuario revise la carpeta antes de borrarla.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "code", content = "detail")]
pub enum Warning {
    NoGit,
    /// git la muestra como trabajo sin agregar: falta en `.gitignore`.
    NotIgnored,
    ContainsEnv(String),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub blocker: Option<Blocker>,
    pub warnings: Vec<Warning>,
}

impl Report {
    /// Sin git, o si git la ve como trabajo pendiente, nunca se marca sola.
    pub fn selection(&self, original: Selection) -> Selection {
        let review = self
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::NoGit | Warning::NotIgnored));
        if review { Selection::Review } else { original }
    }
}

/// Revisa una carpeta. No comprueba los programas abiertos: ver `program_using`.
pub fn inspect(project: &Path, candidate: &Candidate) -> Report {
    let mut report = Report::default();
    if !is_inside(project, &candidate.path) {
        report.blocker = Some(Blocker::NotRegenerable);
        return report;
    }
    match git::folder_use(&candidate.path) {
        Ok(folder) => {
            if let Some(file) = folder.tracked {
                report.blocker = Some(Blocker::Tracked(file));
                return report;
            }
            if folder.not_ignored {
                report.warnings.push(Warning::NotIgnored);
            }
        }
        Err(GitError::NotARepository) => report.warnings.push(Warning::NoGit),
        // Sin el programa git, solo se sigue si tampoco hay un repositorio.
        Err(GitError::Missing) if !has_repository_above(&candidate.path) => {
            report.warnings.push(Warning::NoGit);
        }
        Err(e) => {
            report.blocker = Some(Blocker::GitFailed(match e {
                GitError::Failed(detail) => detail,
                _ => String::new(),
            }));
            return report;
        }
    }

    let found = scan(&candidate.path);
    let output = is_build_output(candidate.recovery);
    report.blocker = if let Some(path) = found.repository {
        Some(Blocker::Repository(display(project, &path)))
    } else if let Some(path) = found.unreadable {
        Some(Blocker::Unreadable(display(project, &path)))
    } else if output {
        found
            .env
            .or(found.sensitive)
            .map(|path| Blocker::Protected(display(project, &path)))
    } else {
        // Los paquetes instalados traen `.env` y certificados de ejemplo.
        if let Some(path) = found.env {
            report
                .warnings
                .push(Warning::ContainsEnv(display(project, &path)));
        }
        None
    };
    report
}

/// Carpetas donde alguien pudo guardar algo a mano junto a lo compilado.
fn is_build_output(recovery: Recovery) -> bool {
    matches!(
        recovery,
        Recovery::GameBuild | Recovery::WebBuild | Recovery::CppBuild
    )
}

fn display(project: &Path, path: &Path) -> String {
    path.strip_prefix(project)
        .unwrap_or(path)
        .display()
        .to_string()
}

/// La ruta real de la carpeta está dentro del proyecto y ningún tramo es un enlace.
fn is_inside(project: &Path, folder: &Path) -> bool {
    let Ok(relative) = folder.strip_prefix(project) else {
        return false;
    };
    let mut path = project.to_path_buf();
    let mut parts = 0;
    for part in relative.components() {
        let std::path::Component::Normal(part) = part else {
            return false;
        };
        path.push(part);
        parts += 1;
        if !is_real_dir(&path) {
            return false;
        }
    }
    let real = dunce::canonicalize(folder)
        .ok()
        .zip(dunce::canonicalize(project).ok());
    parts > 0 && real.is_some_and(|(folder, project)| folder.starts_with(project))
}

fn has_repository_above(folder: &Path) -> bool {
    folder.ancestors().any(|a| a.join(".git").exists())
}

#[derive(Default)]
struct Found {
    repository: Option<PathBuf>,
    env: Option<PathBuf>,
    sensitive: Option<PathBuf>,
    unreadable: Option<PathBuf>,
}

impl Found {
    fn merge(self, other: Self) -> Self {
        Self {
            repository: self.repository.or(other.repository),
            env: self.env.or(other.env),
            sensitive: self.sensitive.or(other.sensitive),
            unreadable: self.unreadable.or(other.unreadable),
        }
    }
}

/// Busca archivos que no se regeneran. No sigue enlaces.
fn scan(dir: &Path) -> Found {
    let mut found = Found::default();
    let mut dirs = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        found.unreadable = Some(dir.to_path_buf());
        return found;
    };
    for entry in entries {
        let Ok((entry, kind)) = entry.and_then(|e| e.file_type().map(|t| (e, t))) else {
            found.unreadable = Some(dir.to_path_buf());
            continue;
        };
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name == ".git" {
            found.repository = Some(entry.path());
        } else if kind.is_dir() {
            dirs.push(entry.path());
        } else if is_env(&name) {
            found.env = Some(entry.path());
        } else if is_sensitive(&name) {
            found.sensitive = Some(entry.path());
        }
    }
    dirs.par_iter()
        .map(|d| scan(d))
        .reduce(Found::default, Found::merge)
        .merge(found)
}

fn is_env(name: &str) -> bool {
    const TEMPLATES: &[&str] = &["example", "sample", "template", "dist"];
    name == ".env"
        || name
            .strip_prefix(".env.")
            .is_some_and(|rest| !TEMPLATES.iter().any(|t| rest.ends_with(t)))
}

fn is_sensitive(name: &str) -> bool {
    const EXTENSIONS: &[&str] = &[
        "pem", "key", "pfx", "p12", "jks", "keystore", "db", "sqlite", "sqlite3", "mdb",
    ];
    const NAMES: &[&str] = &["id_rsa", "id_ed25519", "id_ecdsa"];
    let extension = Path::new(name).extension().and_then(|e| e.to_str());
    // Windows crea `thumbs.db` solo, para las miniaturas.
    (extension.is_some_and(|e| EXTENSIONS.contains(&e)) && name != "thumbs.db")
        || NAMES.contains(&name)
}

/// Motivo para no borrar si hay un programa abierto que usa el proyecto.
pub fn program_using(project: &Path, kind: ProjectKind) -> Option<Blocker> {
    find_program(|running| uses(project, kind, running))
}

/// Motivo para no borrar si está abierto alguno de estos programas.
pub fn program_named(names: &[&str]) -> Option<Blocker> {
    let is_one = |name: &str| names.contains(&name.to_lowercase().as_str());
    find_program(|running| {
        // npm, por ejemplo, es un archivo que ejecuta Node: `node …/npm-cli.js`.
        running.is(is_one)
            || running.args.iter().take(4).any(|arg| {
                let file = arg.rsplit(['/', '\\']).next().unwrap_or(arg);
                is_one(file.split('.').next().unwrap_or(file))
            })
    })
}

fn find_program(matches: impl Fn(&Running) -> bool) -> Option<Blocker> {
    let mut system = match System::new() {
        Ok(system) => system,
        Err(e) => return Some(Blocker::ProgramsUnknown(e.to_string())),
    };
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cmd(UpdateKind::Always)
            .with_cwd(UpdateKind::Always)
            .with_exe(UpdateKind::Always),
    );
    system.processes().values().find_map(|process| {
        // Linux lista también los hilos, que repiten a su proceso, y los
        // programas terminados, que ya no usan ningún archivo.
        if process.thread_kind().is_some() || process.status() == ProcessStatus::Zombie {
            return None;
        }
        let running = Running {
            name: process.name().to_string_lossy().into_owned(),
            exe: process.exe().map(Path::to_path_buf),
            args: process
                .cmd()
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect(),
            cwd: process.cwd().map(Path::to_path_buf),
        };
        matches(&running).then(|| Blocker::InUse(running.label()))
    })
}

/// Lo que se sabe de un programa abierto. `exe` falta si es de otro usuario.
#[derive(Default)]
struct Running {
    name: String,
    exe: Option<PathBuf>,
    args: Vec<String>,
    cwd: Option<PathBuf>,
}

impl Running {
    fn exe_name(&self) -> Option<String> {
        Some(self.exe.as_ref()?.file_name()?.to_string_lossy().into())
    }

    fn label(&self) -> String {
        self.exe_name().unwrap_or_else(|| self.name.clone())
    }

    /// Prueba el nombre del proceso y el de su archivo. Los programas pueden
    /// cambiar el primero: Node 26 aparece en Linux como `node-MainThread`.
    fn is(&self, matches: impl Fn(&str) -> bool) -> bool {
        [Some(self.name.clone()), self.exe_name()]
            .into_iter()
            .flatten()
            .any(|name| {
                let name = name.to_lowercase();
                matches(name.strip_suffix(".exe").unwrap_or(&name))
            })
    }
}

fn uses(project: &Path, kind: ProjectKind, program: &Running) -> bool {
    let args = &program.args;
    let mentions = args.iter().any(|a| names_path_inside(a, project));
    match kind {
        // Si el editor no dice qué proyecto abrió, se supone que es este.
        ProjectKind::Unity => {
            // La herramienta de terminal de Unity se llama igual que el editor,
            // pero solo el editor está en una carpeta `Editor`.
            let editor = program.exe.as_ref().is_none_or(|exe| {
                exe.parent()
                    .and_then(Path::file_name)
                    .is_some_and(|dir| dir.eq_ignore_ascii_case("Editor"))
            });
            let names_project = || args.iter().any(|a| a.eq_ignore_ascii_case("-projectpath"));
            program.is(|n| n == "unity") && (mentions || (editor && !names_project()))
        }
        ProjectKind::Unreal => {
            program.is(|n| n.starts_with("unrealeditor") || n.starts_with("ue4editor"))
                && (mentions
                    || !args.iter().any(|a| {
                        a.to_lowercase()
                            .trim_end_matches('"')
                            .ends_with(".uproject")
                    }))
        }
        ProjectKind::Web => {
            const RUNTIMES: &[&str] = &["node", "nodejs", "bun", "deno", "esbuild"];
            // `python3.13` y `php8.4` llevan la versión en el nombre.
            let runtime =
                |n: &str| RUNTIMES.contains(&n) || n.starts_with("python") || n.starts_with("php");
            program.is(runtime)
                && (mentions
                    || program
                        .cwd
                        .as_ref()
                        .is_some_and(|c| names_path_inside(&c.to_string_lossy(), project)))
        }
    }
}

/// Compara como texto, sin distinguir barras ni, en Windows, mayúsculas.
fn names_path_inside(text: &str, project: &Path) -> bool {
    let clean = |s: &str| {
        let s = s.trim_matches('"').replace('\\', "/");
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    let project = clean(&project.to_string_lossy());
    clean(text)
        .split_once(project.trim_end_matches('/'))
        .is_some_and(|(_, rest)| rest.is_empty() || rest.starts_with('/'))
}

/// Vuelve a buscar la carpeta en las reglas: la lista pudo cambiar.
pub fn find_candidate(project: &Path, kind: ProjectKind, folder: &Path) -> Option<Candidate> {
    if detect::detect(project) != Some(kind) {
        return None;
    }
    crate::rules::candidates(project, kind)
        .into_iter()
        .find(|c| c.path == folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Tree, commit_all, git};

    fn web() -> Tree {
        let t = Tree::new();
        t.file("package.json", 1);
        t.file("package-lock.json", 1);
        t.file("node_modules/lib/index.js", 10);
        t.file("dist/app.js", 10);
        t
    }

    fn report(t: &Tree, name: &str) -> Report {
        let path = t.path(name);
        let candidate = find_candidate(t.root(), ProjectKind::Web, &path).unwrap();
        inspect(t.root(), &candidate)
    }

    #[test]
    fn ignored_folders_are_safe() {
        let t = web();
        t.text(".gitignore", "node_modules\ndist\n");
        git(t.root(), &["init", "-q"]);
        commit_all(t.root(), "base");
        assert_eq!(report(&t, "node_modules"), Report::default());
        assert_eq!(report(&t, "dist"), Report::default());
    }

    #[test]
    fn tracked_files_block_the_folder() {
        let t = web();
        t.text(".gitignore", "node_modules\n");
        git(t.root(), &["init", "-q"]);
        commit_all(t.root(), "base");
        assert!(
            matches!(report(&t, "dist").blocker, Some(Blocker::Tracked(f)) if f.ends_with("app.js"))
        );

        // También si `.gitignore` se añadió después de guardar la carpeta.
        t.text(".gitignore", "node_modules\ndist\n");
        assert!(matches!(
            report(&t, "dist").blocker,
            Some(Blocker::Tracked(_))
        ));
    }

    #[test]
    fn a_package_that_is_its_own_repository_is_asked_directly() {
        let t = web();
        git(t.root(), &["init", "-q"]);
        t.file("packages/api/package.json", 1);
        t.file("packages/api/dist/api.js", 1);
        git(&t.path("packages/api"), &["init", "-q"]);
        commit_all(&t.path("packages/api"), "api");
        let blocker = report(&t, "packages/api/dist").blocker;
        assert!(matches!(blocker, Some(Blocker::Tracked(_))));
    }

    #[test]
    fn pending_work_is_never_selected_automatically() {
        let t = web();
        git(t.root(), &["init", "-q"]);
        let report = report(&t, "node_modules");
        assert_eq!(report.warnings, vec![Warning::NotIgnored]);
        assert_eq!(report.selection(Selection::Auto), Selection::Review);
    }

    #[test]
    fn without_git_the_user_must_review() {
        let t = web();
        let report = report(&t, "node_modules");
        assert_eq!(report.blocker, None);
        assert_eq!(report.selection(Selection::Auto), Selection::Review);
    }

    #[test]
    fn protected_files_block_a_build_but_not_dependencies() {
        let t = web();
        t.file("node_modules/lib/.env", 1);
        t.file("node_modules/lib/cert.pem", 1);
        let deps = report(&t, "node_modules");
        assert_eq!(deps.blocker, None);
        assert!(matches!(
            deps.warnings.last(),
            Some(Warning::ContainsEnv(_))
        ));

        for name in [".env", ".env.local", "datos.sqlite", "clave.pem"] {
            let file = format!("dist/sub/{name}");
            t.file(&file, 1);
            let blocker = report(&t, "dist").blocker;
            assert!(matches!(blocker, Some(Blocker::Protected(_))), "{name}");
            fs::remove_file(t.path(&file)).unwrap();
        }
        t.file("dist/.env.example", 1);
        assert_eq!(report(&t, "dist").blocker, None);
    }

    #[test]
    fn another_repository_inside_always_blocks() {
        let t = web();
        t.dir("node_modules/propio/.git");
        let blocker = report(&t, "node_modules").blocker;
        assert!(matches!(blocker, Some(Blocker::Repository(_))));
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_reached_through_a_link_is_rejected() {
        let t = web();
        let other = Tree::new();
        other.file("api/package.json", 1);
        other.file("api/node_modules/x.js", 1);
        std::os::unix::fs::symlink(other.path("api"), t.path("api")).unwrap();
        let candidate = Candidate {
            path: t.path("api/node_modules"),
            selection: Selection::Auto,
            recovery: Recovery::InstallDependencies,
        };
        let blocker = inspect(t.root(), &candidate).blocker;
        assert_eq!(blocker, Some(Blocker::NotRegenerable));
    }

    #[test]
    fn recognizes_the_program_that_uses_the_project() {
        let project = Path::new("/proyectos/juego");
        let check = |kind, name: &str, args: &[&str], cwd: Option<&str>| {
            let program = Running {
                name: name.into(),
                exe: None,
                args: args.iter().map(|a| a.to_string()).collect(),
                cwd: cwd.map(PathBuf::from),
            };
            uses(project, kind, &program)
        };
        use ProjectKind::{Unity, Unreal, Web};
        assert!(check(
            Unity,
            "Unity.exe",
            &["-projectPath", "/proyectos/juego"],
            None
        ));
        assert!(!check(
            Unity,
            "Unity",
            &["-projectPath", "/proyectos/juego2"],
            None
        ));
        assert!(check(Unity, "Unity", &[], None));
        assert!(!check(Unity, "unityhub", &[], None));
        assert!(check(
            Unreal,
            "UnrealEditor",
            &["/proyectos/juego/J.uproject"],
            None
        ));
        assert!(!check(
            Unreal,
            "UnrealEditor.exe",
            &["/otro/J.uproject"],
            None
        ));
        assert!(check(Web, "node", &["vite"], Some("/proyectos/juego/web")));
        assert!(!check(Web, "node", &["vite"], Some("/proyectos/otro")));
        assert!(!check(Web, "bash", &[], Some("/proyectos/juego")));
    }

    #[test]
    fn recognizes_programs_by_their_file() {
        let project = Path::new("/proyectos/juego");
        let program = |name: &str, exe: &str, args: &[&str]| Running {
            name: name.into(),
            exe: Some(exe.into()),
            args: args.iter().map(|a| a.to_string()).collect(),
            cwd: Some(project.into()),
        };
        // Programas que cambian el nombre de su proceso.
        for (name, exe) in [
            ("node-MainThread", "/usr/bin/node"),
            ("next-server (v16)", "/usr/bin/node"),
            ("python3.13", "/usr/bin/python3.13"),
        ] {
            assert!(
                uses(project, ProjectKind::Web, &program(name, exe, &[])),
                "{name}"
            );
        }
        let unity =
            |exe, args: &[&str]| uses(project, ProjectKind::Unity, &program("unity", exe, args));
        assert!(unity("/opt/Unity/6000.0/Editor/Unity", &[]));
        assert!(!unity("/home/ana/.local/bin/unity", &["unity", "mcp"]));
        assert!(unity(
            "/home/ana/.local/bin/unity",
            &["build", "/proyectos/juego"]
        ));
    }

    /// Linux sigue listando un proceso terminado hasta que su padre lo recoge.
    #[cfg(target_os = "linux")]
    #[test]
    fn ignores_programs_that_already_ended() {
        let t = Tree::new();
        let program = t.path("unity");
        std::os::unix::fs::symlink("/usr/bin/true", &program).unwrap();
        let mut child = std::process::Command::new(program).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        let blocker = program_using(t.root(), ProjectKind::Unity);
        child.wait().unwrap();
        assert_eq!(blocker, None);
    }

    #[test]
    fn finds_a_real_process_working_in_the_project() {
        let t = web();
        // Este mismo proceso no es un entorno web, así que no debe contar.
        assert_eq!(program_using(t.root(), ProjectKind::Web), None);
        let Ok(mut child) = std::process::Command::new("node")
            // Como hacen algunos servidores, cambia el nombre de su proceso.
            .args([
                "-e",
                "process.title = 'servidor'; setTimeout(() => {}, 20000)",
            ])
            .current_dir(t.root())
            .spawn()
        else {
            panic!("la prueba necesita node");
        };
        std::thread::sleep(std::time::Duration::from_millis(500));
        let program = program_using(t.root(), ProjectKind::Web);
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(matches!(program, Some(Blocker::InUse(_))));
    }
}
