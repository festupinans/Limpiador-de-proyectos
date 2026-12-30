//! Árbol de archivos temporal para las pruebas.

use crate::git::GitError;
use std::fs;
use std::path::{Path, PathBuf};

pub struct Tree {
    _temp: tempfile::TempDir,
    root: PathBuf,
}

impl Tree {
    pub fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(temp.path()).unwrap();
        Self { _temp: temp, root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Une tramo a tramo para usar el separador de cada sistema.
    pub fn path(&self, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(self.root.clone(), |p, part| p.join(part))
    }

    pub fn relative(&self, path: &Path) -> String {
        let relative = path.strip_prefix(&self.root).unwrap();
        relative.to_string_lossy().replace('\\', "/")
    }

    pub fn dir(&self, relative: &str) {
        fs::create_dir_all(self.path(relative)).unwrap();
    }

    pub fn file(&self, relative: &str, bytes: usize) {
        let path = self.path(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0; bytes]).unwrap();
    }

    pub fn text(&self, relative: &str, text: &str) {
        self.file(relative, 0);
        fs::write(self.path(relative), text).unwrap();
    }
}

/// Ejecuta git con una identidad propia: la máquina puede no tener ninguna.
pub fn try_git(dir: &Path, args: &[&str]) -> Result<String, GitError> {
    let config = [
        "-c",
        "user.name=Prueba",
        "-c",
        "user.email=prueba@example.com",
        "-c",
        "commit.gpgsign=false",
    ];
    crate::git::run(dir, &[&config, args].concat())
}

pub fn git(dir: &Path, args: &[&str]) -> String {
    try_git(dir, args).unwrap()
}

pub fn commit_all(dir: &Path, message: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-q", "-m", message]);
}

/// Un servidor local y dos copias: `a`, con un commit subido, y `b`.
pub fn with_remote() -> (Tree, PathBuf, PathBuf) {
    let t = Tree::new();
    t.dir("servidor");
    git(&t.path("servidor"), &["init", "-q", "--bare", "-b", "main"]);
    let url = t.path("servidor");
    let (a, b) = (t.path("a"), t.path("b"));
    clone(&t, url.to_str().unwrap(), "a");
    git(&a, &["checkout", "-q", "-B", "main"]);
    fs::write(a.join("uno.txt"), "uno\n").unwrap();
    commit_all(&a, "primero");
    git(&a, &["push", "-q", "-u", "origin", "main"]);
    clone(&t, url.to_str().unwrap(), "b");
    (t, a, b)
}

/// Copia sin convertir los finales de línea, como hace git en Windows.
fn clone(t: &Tree, url: &str, name: &str) {
    let args = ["clone", "-q", "-c", "core.autocrlf=false", url, name];
    git(t.root(), &args);
}
