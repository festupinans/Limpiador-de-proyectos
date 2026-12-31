//! Borra carpetas regenerables, comprobándolas otra vez justo antes.

use crate::measure;
use crate::safety::{self, Blocker};
use crate::store::{Project, Rule};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "status")]
pub enum Outcome {
    Removed { bytes: u64 },
    Blocked { blocker: Blocker },
    Failed { detail: String },
}

#[derive(Debug, Serialize)]
pub struct Cleaned {
    pub path: PathBuf,
    pub relative: PathBuf,
    #[serde(flatten)]
    pub outcome: Outcome,
}

/// Borra las carpetas pedidas con `remove`. Un fallo no detiene las demás.
///
/// `done` recibe cada carpeta borrada en cuanto termina, para registrarla.
pub fn clean(
    project: &Project,
    folders: &[PathBuf],
    remove: impl Fn(&Path) -> Result<(), String>,
    mut done: impl FnMut(&Path, u64),
) -> Vec<Cleaned> {
    folders
        .iter()
        .map(|folder| {
            let relative = project.relative(folder);
            let outcome = clean_one(project, folder, &remove);
            if let Outcome::Removed { bytes } = outcome {
                done(&relative, bytes);
            }
            Cleaned {
                path: folder.clone(),
                relative,
                outcome,
            }
        })
        .collect()
}

fn clean_one(
    project: &Project,
    folder: &Path,
    remove: impl Fn(&Path) -> Result<(), String>,
) -> Outcome {
    let blocked = |blocker| Outcome::Blocked { blocker };
    // Solo se aceptan carpetas que las reglas siguen ofreciendo ahora mismo.
    let Some(candidate) = safety::find_candidate(&project.path, project.kind, folder) else {
        return blocked(Blocker::NotRegenerable);
    };
    if project.rule(folder) == Some(Rule::Never) {
        return blocked(Blocker::Ignored);
    }
    if let Some(blocker) = safety::program_using(&project.path, project.kind) {
        return blocked(blocker);
    }
    let bytes = measure::measure(folder).bytes;
    if let Some(blocker) = safety::inspect(&project.path, &candidate).blocker {
        return blocked(blocker);
    }
    remove_folder(folder, bytes, remove)
}

pub fn remove_folder(
    folder: &Path,
    bytes: u64,
    remove: impl Fn(&Path) -> Result<(), String>,
) -> Outcome {
    match remove(folder) {
        Ok(()) if !folder.exists() => Outcome::Removed { bytes },
        Ok(()) => Outcome::Failed {
            detail: String::new(),
        },
        Err(detail) => Outcome::Failed { detail },
    }
}

/// Borrado definitivo. No sigue enlaces: borra el enlace, no su destino.
pub fn delete(path: &Path) -> Result<(), String> {
    fs::remove_dir_all(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::ProjectKind;
    use crate::testing::{Tree, commit_all, git};

    fn project(t: &Tree, kind: ProjectKind) -> Project {
        Project {
            path: t.root().to_path_buf(),
            name: "prueba".into(),
            kind,
            rules: Default::default(),
        }
    }

    fn run(t: &Tree, kind: ProjectKind, names: &[&str]) -> (Vec<Outcome>, Vec<(String, u64)>) {
        let folders: Vec<_> = names.iter().map(|n| t.path(n)).collect();
        let mut log = Vec::new();
        let results = clean(&project(t, kind), &folders, delete, |path, bytes| {
            log.push((path.to_string_lossy().replace('\\', "/"), bytes));
        });
        (results.into_iter().map(|c| c.outcome).collect(), log)
    }

    #[test]
    fn removes_only_what_was_asked() {
        let t = Tree::new();
        t.file("ProjectSettings/ProjectVersion.txt", 1);
        t.file("Assets/escena.unity", 20);
        t.file("Library/cache/a.bin", 300);
        t.file("Temp/b.bin", 40);
        let (results, log) = run(&t, ProjectKind::Unity, &["Library"]);
        assert_eq!(results, vec![Outcome::Removed { bytes: 300 }]);
        assert_eq!(log, vec![("Library".into(), 300)]);
        assert!(!t.path("Library").exists());
        for kept in [
            "Temp/b.bin",
            "Assets/escena.unity",
            "ProjectSettings/ProjectVersion.txt",
        ] {
            assert!(t.path(kept).exists(), "{kept}");
        }
    }

    #[test]
    fn refuses_folders_outside_the_rules() {
        let t = Tree::new();
        t.file("ProjectSettings/ProjectVersion.txt", 1);
        t.file("Assets/escena.unity", 20);
        t.file("Library/a", 1);
        for name in ["Assets", "ProjectSettings", "Library/../Assets", "."] {
            let (results, log) = run(&t, ProjectKind::Unity, &[name]);
            assert_eq!(
                results,
                vec![Outcome::Blocked {
                    blocker: Blocker::NotRegenerable
                }],
                "{name}"
            );
            assert!(log.is_empty());
        }
        assert!(t.path("Assets/escena.unity").exists());
    }

    #[test]
    fn a_blocked_folder_does_not_stop_the_others() {
        let t = Tree::new();
        t.file("package.json", 1);
        t.file("dist/app.js", 5);
        t.file("node_modules/a.js", 7);
        t.text(".gitignore", "node_modules\n");
        git(t.root(), &["init", "-q"]);
        commit_all(t.root(), "base");
        let (results, log) = run(&t, ProjectKind::Web, &["dist", "node_modules"]);
        assert!(matches!(
            results[0],
            Outcome::Blocked {
                blocker: Blocker::Tracked(_)
            }
        ));
        assert_eq!(results[1], Outcome::Removed { bytes: 7 });
        assert_eq!(log.len(), 1);
        assert!(t.path("dist/app.js").exists());
    }

    #[test]
    fn an_ignored_folder_is_never_deleted() {
        let t = Tree::new();
        t.file("package.json", 1);
        t.file("apps/web/package.json", 1);
        t.file("apps/web/dist/app.js", 5);
        let mut project = project(&t, ProjectKind::Web);
        project.rules.insert("apps/web/dist".into(), Rule::Never);
        let folders = [t.path("apps/web/dist")];
        let results = clean(&project, &folders, delete, |_, _| panic!("no se borra"));
        assert_eq!(
            results[0].outcome,
            Outcome::Blocked {
                blocker: Blocker::Ignored
            }
        );
        assert!(t.path("apps/web/dist/app.js").exists());
    }

    #[test]
    fn a_failure_is_reported_and_not_logged() {
        let t = Tree::new();
        t.file("package.json", 1);
        t.file("node_modules/a.js", 7);
        let folders = [t.path("node_modules")];
        let fail = |_: &Path| Err("sin permiso".to_string());
        let results = clean(&project(&t, ProjectKind::Web), &folders, fail, |_, _| {
            panic!("no se debe registrar");
        });
        assert_eq!(
            results[0].outcome,
            Outcome::Failed {
                detail: "sin permiso".into()
            }
        );
    }

    #[cfg(unix)]
    #[test]
    fn deleting_does_not_follow_links() {
        let t = Tree::new();
        let other = Tree::new();
        other.file("importante.txt", 5);
        t.file("package.json", 1);
        t.dir("node_modules");
        std::os::unix::fs::symlink(other.root(), t.path("node_modules/enlace")).unwrap();
        let (results, _) = run(&t, ProjectKind::Web, &["node_modules"]);
        assert!(matches!(results[0], Outcome::Removed { .. }));
        assert!(other.path("importante.txt").exists());
    }
}
