//! Mide cuánto ocupa una carpeta, sin seguir enlaces ni modificar nada.

use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::ops::AddAssign;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Size {
    pub bytes: u64,
    pub files: u64,
    /// Elementos que no se pudieron leer: si hay alguno, el tamaño real es mayor.
    pub unreadable: u64,
}

impl AddAssign for Size {
    fn add_assign(&mut self, other: Self) {
        self.bytes += other.bytes;
        self.files += other.files;
        self.unreadable += other.unreadable;
    }
}

/// Archivo con varios nombres en el disco: (veces visto, total de nombres, tamaño).
type HardLinks = HashMap<(u64, u64), (u64, u64, u64)>;

pub fn measure(dir: &Path) -> Size {
    let (mut size, links) = walk(dir);
    // El espacio solo se libera si todos los nombres del archivo están en esta
    // carpeta. pnpm, por ejemplo, enlaza los paquetes a un almacén común.
    size.bytes += links
        .values()
        .filter(|(seen, total, _)| seen >= total)
        .map(|(_, _, bytes)| bytes)
        .sum::<u64>();
    size
}

fn walk(dir: &Path) -> (Size, HardLinks) {
    let mut size = Size::default();
    let mut links = HardLinks::new();
    let mut dirs = Vec::new();

    let Ok(entries) = fs::read_dir(dir) else {
        size.unreadable += 1;
        return (size, links);
    };
    for entry in entries {
        // `DirEntry::metadata` no sigue enlaces.
        let Ok((path, meta)) = entry.and_then(|e| Ok((e.path(), e.metadata()?))) else {
            size.unreadable += 1;
            continue;
        };
        if meta.is_dir() {
            dirs.push(path);
        } else if meta.is_file() {
            size.files += 1;
            match hard_link_id(&meta) {
                Some((id, total)) => links.entry(id).or_insert((0, total, meta.len())).0 += 1,
                None => size.bytes += meta.len(),
            }
        }
    }

    let results: Vec<_> = dirs.par_iter().map(|d| walk(d)).collect();
    for (sub_size, sub_links) in results {
        size += sub_size;
        for (id, (seen, total, bytes)) in sub_links {
            links.entry(id).or_insert((0, total, bytes)).0 += seen;
        }
    }
    (size, links)
}

/// Fecha del archivo que cambió más tarde. No entra en `skip`, en los datos de
/// git ni en paquetes instalados, que cambian sin que el usuario trabaje.
pub fn last_change(dir: &Path, skip: &[PathBuf]) -> Option<SystemTime> {
    let mut last = None;
    let mut dirs = Vec::new();
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let name = entry.file_name();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            let path = entry.path();
            if name != ".git" && name != "node_modules" && !skip.contains(&path) {
                dirs.push(path);
            }
        } else if kind.is_file() && name != ".git" {
            last = last.max(entry.metadata().and_then(|m| m.modified()).ok());
        }
    }
    let below = dirs
        .par_iter()
        .map(|d| last_change(d, skip))
        .max()
        .flatten();
    last.max(below)
}

#[cfg(unix)]
fn hard_link_id(meta: &fs::Metadata) -> Option<((u64, u64), u64)> {
    use std::os::unix::fs::MetadataExt;
    (meta.nlink() > 1).then(|| ((meta.dev(), meta.ino()), meta.nlink()))
}

/// Rust estable no expone este dato en Windows: allí se suma cada nombre.
#[cfg(not(unix))]
fn hard_link_id(_: &fs::Metadata) -> Option<((u64, u64), u64)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Tree;

    #[test]
    fn adds_nested_files() {
        let t = Tree::new();
        t.file("a.bin", 100);
        t.file("b/c/d.bin", 50);
        t.dir("vacia");
        assert_eq!(
            measure(t.root()),
            Size {
                bytes: 150,
                files: 2,
                unreadable: 0
            }
        );
    }

    #[test]
    fn a_missing_folder_is_reported_as_unreadable() {
        let t = Tree::new();
        assert_eq!(measure(&t.path("no-existe")).unreadable, 1);
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_symlinks() {
        let t = Tree::new();
        t.file("afuera/grande.bin", 9000);
        t.file("dentro/a.bin", 10);
        std::os::unix::fs::symlink(t.path("afuera"), t.path("dentro/enlace")).unwrap();
        // Un enlace a la carpeta superior no debe causar un ciclo.
        std::os::unix::fs::symlink(t.path("dentro"), t.path("dentro/ciclo")).unwrap();
        assert_eq!(measure(&t.path("dentro")).bytes, 10);
    }

    #[cfg(unix)]
    #[test]
    fn hard_links_count_only_when_deleting_would_free_them() {
        let t = Tree::new();
        t.file("almacen/x.bin", 500);
        t.dir("dentro/sub");
        std::fs::hard_link(t.path("almacen/x.bin"), t.path("dentro/x.bin")).unwrap();
        assert_eq!(measure(&t.path("dentro")).bytes, 0);

        t.file("dentro/y.bin", 70);
        std::fs::hard_link(t.path("dentro/y.bin"), t.path("dentro/sub/y.bin")).unwrap();
        assert_eq!(measure(&t.path("dentro")).bytes, 70);
    }

    #[test]
    fn last_change_only_looks_at_the_users_files() {
        let t = Tree::new();
        let at = |name: &str, seconds: u64| {
            t.file(name, 1);
            let time = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
            let file = fs::File::options().write(true).open(t.path(name)).unwrap();
            file.set_modified(time).unwrap();
            time
        };
        at("package.json", 1000);
        let expected = at("src/a/b.js", 2000);
        at("dist/app.js", 9000);
        at(".git/index", 9000);
        at("node_modules/x/a.js", 9000);
        assert_eq!(last_change(t.root(), &[t.path("dist")]), Some(expected));
        t.dir("vacía");
        assert_eq!(last_change(&t.path("vacía"), &[]), None);
    }
}
