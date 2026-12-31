//! Reglas: qué carpetas de cada tipo de proyecto se pueden regenerar.
//!
//! Solo se ofrecen carpetas de estas listas. Que git no rastree un archivo no
//! significa que se pueda borrar.

use crate::detect::{ProjectKind, has_file_with_extension, is_real_dir, subdirs};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// `Auto` aparece marcada en la vista previa; `Review` exige que el usuario la revise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Selection {
    Auto,
    Review,
}

/// Cómo se recupera la carpeta. La interfaz traduce cada valor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Recovery {
    UnityLibrary,
    EditorUse,
    GameBuild,
    UnrealOpen,
    NewLogs,
    CppBuild,
    InstallDependencies,
    InstallWithoutLock,
    RunOrBuild,
    WebBuild,
    /// Se descarga o se crea otra vez cuando hace falta.
    Cache,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub path: PathBuf,
    pub selection: Selection,
    pub recovery: Recovery,
}

const LOCK_FILES: &[&str] = &[
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lock",
    "bun.lockb",
];
const WEB_CACHES: &[&str] = &[
    ".next",
    ".nuxt",
    ".svelte-kit",
    ".turbo",
    ".parcel-cache",
    ".angular/cache",
];
const WEB_OUTPUTS: &[&str] = &["dist", "build", "out"];

/// Niveles que se recorren para encontrar paquetes de un monorepositorio.
const MAX_PACKAGE_DEPTH: usize = 5;
/// Niveles dentro de `Plugins`, porque Unreal admite agruparlos en carpetas.
const MAX_PLUGIN_DEPTH: usize = 3;

/// Carpetas regenerables que existen en el proyecto. No sigue enlaces.
pub fn candidates(root: &Path, kind: ProjectKind) -> Vec<Candidate> {
    let mut out = Collector::default();
    match kind {
        ProjectKind::Unity => unity(root, &mut out),
        ProjectKind::Unreal => unreal(root, &mut out),
        ProjectKind::Web => web(root, root, 0, &mut out),
    }
    out.0
}

#[derive(Default)]
struct Collector(Vec<Candidate>);

impl Collector {
    fn add(&mut self, base: &Path, name: &str, selection: Selection, recovery: Recovery) {
        // Se comprueba cada tramo: en `.angular/cache` cualquiera puede ser un enlace.
        let mut path = base.to_path_buf();
        for part in name.split('/') {
            path.push(part);
            if !is_real_dir(&path) {
                return;
            }
        }
        self.0.push(Candidate {
            path,
            selection,
            recovery,
        });
    }
}

fn unity(root: &Path, out: &mut Collector) {
    out.add(root, "Library", Selection::Auto, Recovery::UnityLibrary);
    for name in ["Temp", "Logs", "obj"] {
        out.add(root, name, Selection::Auto, Recovery::EditorUse);
    }
    for name in ["Build", "Builds"] {
        out.add(root, name, Selection::Review, Recovery::GameBuild);
    }
}

fn unreal(root: &Path, out: &mut Collector) {
    for name in ["Intermediate", "DerivedDataCache"] {
        out.add(root, name, Selection::Auto, Recovery::UnrealOpen);
    }
    out.add(root, "Saved/Logs", Selection::Auto, Recovery::NewLogs);
    // Sin código fuente, los binarios no se pueden volver a crear: no se ofrecen.
    if root.join("Source").is_dir() {
        out.add(root, "Binaries", Selection::Review, Recovery::CppBuild);
    }
    let plugins = root.join("Plugins");
    if is_real_dir(&plugins) {
        unreal_plugins(&plugins, 0, out);
    }
}

fn unreal_plugins(dir: &Path, depth: usize, out: &mut Collector) {
    if has_file_with_extension(dir, "uplugin") {
        if dir.join("Source").is_dir() {
            for name in ["Binaries", "Intermediate"] {
                out.add(dir, name, Selection::Review, Recovery::CppBuild);
            }
        }
    } else if depth < MAX_PLUGIN_DEPTH {
        for sub in subdirs(dir) {
            unreal_plugins(&sub, depth + 1, out);
        }
    }
}

fn web(root: &Path, dir: &Path, depth: usize, out: &mut Collector) {
    let first = out.0.len();
    if dir.join("package.json").is_file() {
        let (selection, recovery) = if has_lock_file(root, dir) {
            (Selection::Auto, Recovery::InstallDependencies)
        } else {
            (Selection::Review, Recovery::InstallWithoutLock)
        };
        out.add(dir, "node_modules", selection, recovery);
        for name in WEB_CACHES {
            out.add(dir, name, Selection::Auto, Recovery::RunOrBuild);
        }
        for name in WEB_OUTPUTS {
            out.add(dir, name, Selection::Review, Recovery::WebBuild);
        }
    }
    if dir.join("composer.json").is_file() {
        let recovery = if dir.join("composer.lock").is_file() {
            Recovery::InstallDependencies
        } else {
            Recovery::InstallWithoutLock
        };
        out.add(dir, "vendor", Selection::Review, recovery);
    }
    for name in [".venv", "venv"] {
        // `pyvenv.cfg` confirma que es un entorno creado por Python.
        if dir.join(name).join("pyvenv.cfg").is_file() {
            out.add(dir, name, Selection::Review, Recovery::InstallWithoutLock);
        }
    }
    if depth == MAX_PACKAGE_DEPTH {
        return;
    }
    let taken: Vec<PathBuf> = out.0[first..].iter().map(|c| c.path.clone()).collect();
    for sub in subdirs(dir) {
        let name = sub.file_name().unwrap_or_default().to_string_lossy();
        if !name.starts_with('.')
            && name != "node_modules"
            && name != "vendor"
            && !taken.contains(&sub)
        {
            web(root, &sub, depth + 1, out);
        }
    }
}

/// En un monorepositorio el archivo de bloqueo suele estar en la carpeta raíz.
fn has_lock_file(root: &Path, dir: &Path) -> bool {
    dir.ancestors()
        .take_while(|a| a.starts_with(root))
        .any(|a| LOCK_FILES.iter().any(|l| a.join(l).is_file()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Tree;

    fn names(t: &Tree, kind: ProjectKind) -> Vec<(String, Selection)> {
        candidates(t.root(), kind)
            .into_iter()
            .map(|c| (t.relative(&c.path), c.selection))
            .collect()
    }

    fn pairs(list: &[(&str, Selection)]) -> Vec<(String, Selection)> {
        list.iter().map(|(n, s)| (n.to_string(), *s)).collect()
    }

    #[test]
    fn unity_never_offers_user_content() {
        let t = Tree::new();
        for d in [
            "Assets",
            "Packages",
            "ProjectSettings",
            "UserSettings",
            "Library",
            "Temp",
            "Builds",
        ] {
            t.dir(d);
        }
        assert_eq!(
            names(&t, ProjectKind::Unity),
            pairs(&[
                ("Library", Selection::Auto),
                ("Temp", Selection::Auto),
                ("Builds", Selection::Review)
            ])
        );
    }

    #[test]
    fn unreal_only_offers_binaries_that_can_be_rebuilt() {
        let t = Tree::new();
        for d in [
            "Content",
            "Config",
            "Build",
            "Binaries",
            "Intermediate",
            "Saved/SaveGames",
            "Saved/Logs",
        ] {
            t.dir(d);
        }
        t.file("Plugins/Comprado/Comprado.uplugin", 1);
        t.dir("Plugins/Comprado/Binaries");
        t.file("Plugins/Grupo/Propio/Propio.uplugin", 1);
        t.dir("Plugins/Grupo/Propio/Source");
        t.dir("Plugins/Grupo/Propio/Binaries");

        assert_eq!(
            names(&t, ProjectKind::Unreal),
            pairs(&[
                ("Intermediate", Selection::Auto),
                ("Saved/Logs", Selection::Auto),
                ("Plugins/Grupo/Propio/Binaries", Selection::Review)
            ])
        );
        t.dir("Source");
        assert!(names(&t, ProjectKind::Unreal).contains(&("Binaries".into(), Selection::Review)));
    }

    #[test]
    fn node_modules_needs_a_lock_file_to_be_automatic() {
        let t = Tree::new();
        t.file("package.json", 1);
        t.dir("node_modules");
        assert_eq!(
            names(&t, ProjectKind::Web),
            pairs(&[("node_modules", Selection::Review)])
        );
        t.file("yarn.lock", 1);
        assert_eq!(
            names(&t, ProjectKind::Web),
            pairs(&[("node_modules", Selection::Auto)])
        );
    }

    #[test]
    fn monorepo_packages_use_the_root_lock_file() {
        let t = Tree::new();
        t.file("package.json", 1);
        t.file("pnpm-lock.yaml", 1);
        t.file("apps/tienda/package.json", 1);
        t.dir("apps/tienda/node_modules");
        t.dir("apps/tienda/dist");
        // `dist` y `build` fuera de un paquete pueden ser contenido del usuario.
        t.dir("docs/build");
        assert_eq!(
            names(&t, ProjectKind::Web),
            pairs(&[
                ("apps/tienda/node_modules", Selection::Auto),
                ("apps/tienda/dist", Selection::Review)
            ])
        );
    }

    #[test]
    fn a_folder_named_venv_without_pyvenv_cfg_is_ignored() {
        let t = Tree::new();
        t.file("manage.py", 1);
        t.dir("venv");
        assert!(names(&t, ProjectKind::Web).is_empty());
        t.file("venv/pyvenv.cfg", 1);
        assert_eq!(
            names(&t, ProjectKind::Web),
            pairs(&[("venv", Selection::Review)])
        );
    }

    #[cfg(unix)]
    #[test]
    fn linked_folders_are_not_offered() {
        let t = Tree::new();
        t.file("package.json", 1);
        t.dir("afuera");
        std::os::unix::fs::symlink(t.path("afuera"), t.path("node_modules")).unwrap();
        assert!(names(&t, ProjectKind::Web).is_empty());
    }
}
