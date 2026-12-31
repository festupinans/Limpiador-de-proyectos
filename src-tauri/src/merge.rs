//! Unir ramas y resolver los conflictos que aparezcan.

use crate::actions::{act, has_ref};
use crate::git::{Change, GitError, Result, root, run, status};
use std::fs;
use std::path::Path;

/// Une otra rama a la actual. Si hay conflictos termina bien y deja la
/// combinación abierta, para resolverla o cancelarla.
pub fn merge(project: &Path, branch: &str) -> Result<()> {
    let root = root(project)?;
    if branch.starts_with('-') || !has_ref(&root, &format!("{branch}^{{commit}}")) {
        return Err(GitError::BranchName);
    }
    if has_ref(&root, "MERGE_HEAD") {
        return Err(GitError::Unfinished);
    }
    require_clean(&root)?;
    let result = act(&root, &["merge", "--quiet", "--ff", "--no-edit", branch]);
    if has_ref(&root, "MERGE_HEAD") {
        return Ok(());
    }
    result
}

/// Con cambios sin commit, cancelar una combinación es arriesgado.
pub fn require_clean(root: &Path) -> Result<()> {
    let dirty = run(root, &["status", "--porcelain", "--untracked-files=no"])?;
    if dirty.is_empty() {
        Ok(())
    } else {
        Err(GitError::LocalChanges)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Keep {
    /// La versión de la rama actual.
    Mine,
    /// La versión de la rama que se está uniendo.
    Theirs,
    /// El archivo como está en la carpeta, ya corregido por el usuario.
    Edited,
}

pub fn resolve(project: &Path, path: &str, keep: Keep) -> Result<()> {
    let status = status(project)?;
    let root = &status.root;
    let conflicted = |f: &crate::git::ChangedFile| f.path == path && f.change == Change::Conflicted;
    if !status.files.iter().any(conflicted) {
        return Err(GitError::Failed(path.into()));
    }
    let literal = |args: &[&str]| {
        act(
            root,
            &[&["--literal-pathspecs"], args, &["--", path]].concat(),
        )
    };
    let full = root.join(path);
    let exists = match keep {
        Keep::Edited => {
            let exists = fs::symlink_metadata(&full).is_ok();
            if full.is_file() && has_markers(&fs::read(&full).unwrap_or_default()) {
                return Err(GitError::Markers(path.into()));
            }
            exists
        }
        Keep::Mine | Keep::Theirs => {
            // git guarda como 2 la versión propia y como 3 la otra. Si falta
            // una, en esa rama el archivo se borró.
            let (stage, side) = if keep == Keep::Mine {
                ("2", "--ours")
            } else {
                ("3", "--theirs")
            };
            let args = ["--literal-pathspecs", "ls-files", "-u", "-z", "--", path];
            let exists = run(root, &args)?.split('\0').any(|entry| {
                let mut fields = entry.split(['\t', ' ']);
                fields.nth(2) == Some(stage)
            });
            if exists {
                literal(&["checkout", "--quiet", side])?;
            }
            exists
        }
    };
    if exists {
        literal(&["add", "--force"])
    } else {
        literal(&["rm", "--quiet", "--force", "--ignore-unmatch"])
    }
}

fn has_markers(content: &[u8]) -> bool {
    let mut lines = content.split(|b| *b == b'\n');
    lines.any(|l| l.starts_with(b"<<<<<<< ") || l.starts_with(b">>>>>>> "))
}

/// Guarda la combinación cuando ya no quedan conflictos.
pub fn finish(project: &Path) -> Result<()> {
    let root = merging(project)?;
    act(
        &root,
        &["commit", "--quiet", "--no-edit", "--cleanup=strip"],
    )
}

/// Deja la rama como estaba antes de empezar a combinar.
pub fn abort(project: &Path) -> Result<()> {
    act(&merging(project)?, &["merge", "--abort"])
}

fn merging(project: &Path) -> Result<std::path::PathBuf> {
    let root = root(project)?;
    if has_ref(&root, "MERGE_HEAD") {
        Ok(root)
    } else {
        Err(GitError::Failed("MERGE_HEAD".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Tree, commit_all, git};

    fn write(dir: &Path, name: &str, text: &str) {
        fs::write(dir.join(name), text).unwrap();
    }

    fn read(dir: &Path, name: &str) -> String {
        fs::read_to_string(dir.join(name)).unwrap()
    }

    /// Dos ramas que cambian los mismos archivos; `borrado` falta en `idea`.
    fn diverged() -> Tree {
        let t = Tree::new();
        let dir = t.root();
        git(dir, &["init", "-q", "-b", "main"]);
        for (key, value) in [("user.name", "Prueba"), ("user.email", "p@example.com")] {
            git(dir, &["config", key, value]);
        }
        git(dir, &["config", "commit.gpgsign", "false"]);
        git(dir, &["config", "core.autocrlf", "false"]);
        let names = ["a.txt", "b [1].txt", "c.txt", "borrado.txt"];
        let all = |text: &str| names.iter().for_each(|n| write(dir, n, text));
        all("base\n");
        commit_all(dir, "base");
        git(dir, &["switch", "-q", "-c", "idea"]);
        all("idea\n");
        fs::remove_file(dir.join("borrado.txt")).unwrap();
        commit_all(dir, "idea");
        git(dir, &["switch", "-q", "main"]);
        all("main\n");
        commit_all(dir, "main");
        t
    }

    #[test]
    fn resolves_each_file_and_finishes() {
        let t = diverged();
        let dir = t.root();
        merge(dir, "idea").unwrap();
        assert!(status(dir).unwrap().merging);
        assert!(finish(dir).is_err());

        resolve(dir, "a.txt", Keep::Mine).unwrap();
        resolve(dir, "b [1].txt", Keep::Theirs).unwrap();
        resolve(dir, "borrado.txt", Keep::Theirs).unwrap();
        assert_eq!(
            resolve(dir, "c.txt", Keep::Edited),
            Err(GitError::Markers("c.txt".into()))
        );
        write(dir, "c.txt", "los dos\n");
        resolve(dir, "c.txt", Keep::Edited).unwrap();
        assert!(resolve(dir, "c.txt", Keep::Mine).is_err());
        finish(dir).unwrap();

        assert_eq!(read(dir, "a.txt"), "main\n");
        assert_eq!(read(dir, "b [1].txt"), "idea\n");
        assert_eq!(read(dir, "c.txt"), "los dos\n");
        assert!(!dir.join("borrado.txt").exists());
        let after = status(dir).unwrap();
        assert!(!after.merging && after.file_count == 0);
        let message = git(dir, &["log", "-1", "--format=%B"]);
        assert_eq!(message.trim(), "Merge branch 'idea'");
    }

    #[test]
    fn cancelling_leaves_everything_as_it_was() {
        let t = diverged();
        let dir = t.root();
        let before = git(dir, &["rev-parse", "HEAD"]);
        write(dir, "suelto.txt", "mío\n");
        merge(dir, "idea").unwrap();
        resolve(dir, "a.txt", Keep::Theirs).unwrap();
        abort(dir).unwrap();
        assert_eq!(git(dir, &["rev-parse", "HEAD"]), before);
        assert_eq!(read(dir, "a.txt"), "main\n");
        assert_eq!(git(dir, &["status", "--porcelain"]), "?? suelto.txt\n");
        assert!(abort(dir).is_err());
    }

    #[test]
    fn does_not_start_with_uncommitted_work_or_a_bad_name() {
        let t = diverged();
        write(t.root(), "a.txt", "sin guardar\n");
        assert_eq!(merge(t.root(), "idea"), Err(GitError::LocalChanges));
        for bad in ["--abort", "nada", ""] {
            assert_eq!(merge(t.root(), bad), Err(GitError::BranchName));
        }
    }
}
