//! Cachés compartidas por todos los proyectos del equipo.
//!
//! Solo se ofrecen las carpetas de esta lista, en su lugar predeterminado.

use crate::clean::Outcome;
use crate::detect::is_real_dir;
use crate::measure::{self, Size};
use crate::safety::{self, Blocker};
use std::path::{Path, PathBuf};

/// Carpetas del usuario según el sistema.
pub struct Places {
    pub home: PathBuf,
    pub cache: PathBuf,
    pub local_data: PathBuf,
    pub config: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cache {
    pub name: &'static str,
    pub path: PathBuf,
    /// Programas que la usan. No se borra mientras haya alguno abierto.
    programs: &'static [&'static str],
}

const NPM: &[&str] = &["npm", "npx", "npm-cli", "npx-cli"];
const UNREAL: &[&str] = &["unrealeditor", "unrealeditor-cmd", "ue4editor", "zenserver"];

/// Las cachés conocidas que existen en este equipo.
pub fn find(places: &Places) -> Vec<Cache> {
    let Places {
        home,
        cache,
        local_data,
        config,
    } = places;
    let (npm, yarn, pip, unity, unreal) = if cfg!(windows) {
        (
            local_data.join("npm-cache").join("_cacache"),
            local_data.join("Yarn").join("Cache"),
            local_data.join("pip").join("Cache"),
            local_data.join("Unity").join("cache").join("upm"),
            local_data.join("UnrealEngine").join("Common"),
        )
    } else {
        (
            home.join(".npm/_cacache"),
            cache.join("yarn"),
            cache.join("pip"),
            cache.join("Unity/upm"),
            config.join("Epic/UnrealEngine/Common"),
        )
    };
    let all = [
        ("npm", npm, NPM),
        ("Yarn", yarn, &["yarn", "yarnpkg"]),
        (
            "pnpm",
            local_data.join("pnpm").join("store"),
            &["pnpm", "pnpx"],
        ),
        ("pip", pip, &["pip", "pip3"]),
        ("Unity", unity, &["unity"]),
        ("Unreal", unreal.join("DerivedDataCache"), UNREAL),
        ("Unreal (Zen)", unreal.join("Zen").join("Data"), UNREAL),
    ];
    all.into_iter()
        .map(|(name, path, programs)| Cache {
            name,
            path,
            programs,
        })
        .filter(|c| is_real_dir(&c.path))
        .collect()
}

impl Cache {
    pub fn blocker(&self) -> Option<Blocker> {
        safety::program_named(self.programs)
    }

    pub fn size(&self) -> Size {
        measure::measure(&self.path)
    }
}

/// Borra una caché. Solo acepta las que `find` sigue ofreciendo.
pub fn clean(
    known: &[Cache],
    path: &Path,
    remove: impl Fn(&Path) -> Result<(), String>,
) -> Outcome {
    let Some(cache) = known.iter().find(|c| c.path == path) else {
        return Outcome::Blocked {
            blocker: Blocker::NotRegenerable,
        };
    };
    if let Some(blocker) = cache.blocker() {
        return Outcome::Blocked { blocker };
    }
    crate::clean::remove_folder(path, cache.size().bytes, remove)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Tree;

    #[test]
    fn only_known_caches_are_offered_and_deleted() {
        let t = Tree::new();
        let places = Places {
            home: t.root().to_path_buf(),
            cache: t.path("cache"),
            local_data: t.path("datos"),
            config: t.path("config"),
        };
        t.file("datos/pnpm/store/v10/a", 30);
        t.file("datos/pnpm/ajustes", 5);
        t.file("cache/navegador/a", 5);
        let found = find(&places);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name, found[0].size().bytes), ("pnpm", 30));

        let delete = crate::clean::delete;
        let other = clean(&found, &t.path("cache/navegador"), delete);
        assert!(matches!(other, Outcome::Blocked { .. }));
        // Sin programas que comprobar: en el equipo podría haber un pnpm abierto.
        let free = [Cache {
            programs: &[],
            ..found[0].clone()
        }];
        let done = clean(&free, &found[0].path, delete);
        assert_eq!(done, Outcome::Removed { bytes: 30 });
        assert!(t.path("datos/pnpm/ajustes").exists() && t.path("cache/navegador/a").exists());
    }
}
