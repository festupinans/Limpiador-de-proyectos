//! Reconoce el tipo de un proyecto y busca proyectos dentro de una carpeta.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProjectKind {
    Unity,
    Unreal,
    Web,
}

/// Niveles que se recorren al buscar proyectos dentro de una carpeta.
const MAX_DISCOVER_DEPTH: usize = 6;

/// Carpetas en las que nunca hay proyectos del usuario.
const NOT_SEARCHED: &[&str] = &[
    "node_modules",
    "vendor",
    "$RECYCLE.BIN",
    "System Volume Information",
];

/// Archivos que identifican un proyecto web.
const WEB_MARKERS: &[&str] = &["package.json", "composer.json", "manage.py", "index.html"];

/// Verdadero solo para carpetas reales: los enlaces simbólicos no cuentan.
pub fn is_real_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// Carpetas reales contenidas en `dir`, en orden alfabético.
pub fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    dirs.sort();
    dirs
}

/// Indica si `dir` contiene directamente un archivo con esa extensión.
pub fn has_file_with_extension(dir: &Path, extension: &str) -> bool {
    fs::read_dir(dir).is_ok_and(|entries| {
        entries.flatten().map(|e| e.path()).any(|p| {
            p.is_file()
                && p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(extension))
        })
    })
}

pub fn detect(dir: &Path) -> Option<ProjectKind> {
    if has_file_with_extension(dir, "uproject") {
        Some(ProjectKind::Unreal)
    } else if dir.join("Assets").is_dir()
        && dir.join("ProjectSettings/ProjectVersion.txt").is_file()
    {
        Some(ProjectKind::Unity)
    } else if WEB_MARKERS.iter().any(|m| dir.join(m).is_file()) {
        Some(ProjectKind::Web)
    } else {
        None
    }
}

#[derive(Debug, Serialize)]
pub struct Found {
    pub path: PathBuf,
    pub kind: ProjectKind,
}

/// Busca proyectos dentro de `root`.
///
/// No entra en los proyectos que encuentra. La excepción es la propia `root`,
/// porque una carpeta general puede tener un `package.json` suelto.
pub fn discover(root: &Path) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, 0, &mut found);
    found
}

fn visit(dir: &Path, depth: usize, found: &mut Vec<Found>) {
    if let Some(kind) = detect(dir) {
        found.push(Found {
            path: dir.to_path_buf(),
            kind,
        });
        if depth > 0 || kind != ProjectKind::Web {
            return;
        }
    }
    if depth == MAX_DISCOVER_DEPTH {
        return;
    }
    for sub in subdirs(dir) {
        let name = sub.file_name().unwrap_or_default().to_string_lossy();
        if !name.starts_with('.') && !NOT_SEARCHED.contains(&name.as_ref()) {
            visit(&sub, depth + 1, found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Tree;

    #[test]
    fn detects_each_kind() {
        let t = Tree::new();
        t.file("unity/ProjectSettings/ProjectVersion.txt", 1);
        t.dir("unity/Assets");
        t.file("unreal/Juego.uproject", 1);
        t.file("web/package.json", 1);
        t.file("php/composer.json", 1);
        t.file("otro/notas.txt", 1);
        // `Assets` sin `ProjectSettings` no basta para ser un proyecto de Unity.
        t.dir("casi/Assets");

        assert_eq!(detect(&t.path("unity")), Some(ProjectKind::Unity));
        assert_eq!(detect(&t.path("unreal")), Some(ProjectKind::Unreal));
        assert_eq!(detect(&t.path("web")), Some(ProjectKind::Web));
        assert_eq!(detect(&t.path("php")), Some(ProjectKind::Web));
        assert_eq!(detect(&t.path("otro")), None);
        assert_eq!(detect(&t.path("casi")), None);
    }

    #[test]
    fn discover_does_not_enter_projects_or_dependencies() {
        let t = Tree::new();
        t.file("juegos/a/A.uproject", 1);
        t.file("juegos/a/Plugins/web/package.json", 1);
        t.file("webs/tienda/package.json", 1);
        t.file("webs/tienda/node_modules/react/package.json", 1);
        t.file("node_modules/suelto/package.json", 1);
        t.file(".cache/x/package.json", 1);

        let paths: Vec<_> = discover(t.root()).into_iter().map(|f| f.path).collect();
        assert_eq!(paths, vec![t.path("juegos/a"), t.path("webs/tienda")]);
    }

    #[test]
    fn discover_continues_past_a_stray_package_json_in_the_root() {
        let t = Tree::new();
        t.file("package.json", 1);
        t.file("tienda/package.json", 1);
        assert_eq!(discover(t.root()).len(), 2);
    }
}
