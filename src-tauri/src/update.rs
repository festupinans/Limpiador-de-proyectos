//! Avisa si hay una versión más nueva publicada en GitHub.

use serde::Deserialize;
use std::time::Duration;

const LATEST: &str =
    "https://api.github.com/repos/festupinans/Limpiador-de-proyectos/releases/latest";
/// La página se escribe aquí: así la respuesta no puede abrir otra dirección.
pub const DOWNLOADS: &str = "https://github.com/festupinans/Limpiador-de-proyectos/releases/latest";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

/// La versión publicada, si es más nueva que esta. Sin conexión o sin
/// versiones publicadas no hay nada que avisar.
pub fn newer() -> Option<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent("limpiador-de-proyectos")
        .build()
        .into();
    let mut response = agent.get(LATEST).call().ok()?;
    let release: Release =
        serde_json::from_str(&response.body_mut().read_to_string().ok()?).ok()?;
    let version = release.tag_name.trim_start_matches('v');
    (parse(version)? > parse(env!("CARGO_PKG_VERSION"))?).then(|| version.to_string())
}

/// Solo acepta `1.2.3`: las versiones de prueba, como `1.2.3-beta`, no avisan.
fn parse(version: &str) -> Option<[u32; 3]> {
    let numbers: Option<Vec<u32>> = version.split('.').map(|n| n.parse().ok()).collect();
    numbers?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_as_numbers() {
        assert!(parse("0.10.0") > parse("0.9.9"));
        assert!(parse("1.0.0") > parse("0.99.99"));
        assert_eq!(parse("0.2.0-beta"), None);
        assert_eq!(parse("0.2"), None);
        assert!(parse(env!("CARGO_PKG_VERSION")).is_some());
    }

    #[test]
    fn every_file_has_the_same_version() {
        let version = env!("CARGO_PKG_VERSION");
        let tauri = include_str!("../tauri.conf.json");
        assert!(tauri.contains(&format!("\"version\": \"{version}\"")));
        let arch = include_str!("../../packaging/arch/PKGBUILD");
        assert!(arch.lines().any(|l| l == format!("pkgver={version}")));
    }
}
