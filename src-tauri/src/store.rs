//! Guarda la lista de proyectos y los ajustes en un archivo local.

use crate::detect::ProjectKind;
use crate::login::Account;
use crate::schedule::AutoClean;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Es,
    En,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// Orden de la lista de proyectos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Name,
    Size,
    Activity,
}

/// Lo que el usuario decidió para una carpeta de un proyecto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rule {
    /// Aparece marcada, aunque normalmente pida revisión.
    Always,
    /// No se borra ni cuenta como espacio que se puede liberar.
    Never,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub path: PathBuf,
    pub name: String,
    pub kind: ProjectKind,
    /// Por ruta relativa, siempre con `/`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rules: BTreeMap<String, Rule>,
}

impl Project {
    pub fn relative(&self, folder: &Path) -> PathBuf {
        folder
            .strip_prefix(&self.path)
            .unwrap_or(folder)
            .to_path_buf()
    }

    pub fn rule(&self, folder: &Path) -> Option<Rule> {
        self.rules.get(&rule_key(&self.relative(folder))).copied()
    }
}

pub fn rule_key(relative: &Path) -> String {
    let parts: Vec<_> = relative.iter().map(|p| p.to_string_lossy()).collect();
    parts.join("/")
}

/// Una carpeta que la aplicación borró.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    /// Milisegundos desde 1970.
    pub date: u64,
    pub project: PathBuf,
    pub folder: PathBuf,
    pub bytes: u64,
    /// Falso si se envió a la papelera.
    pub permanent: bool,
}

const MAX_LOG: usize = 1000;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub language: Language,
    pub theme: Theme,
    pub sort: Sort,
    /// Opción inicial al limpiar: borrar en vez de usar la papelera.
    pub permanent: bool,
    pub auto_clean: AutoClean,
    /// Milisegundos desde 1970.
    pub last_auto_clean: u64,
    /// Quien inició sesión con Google, si alguien lo hizo.
    pub account: Option<Account>,
    pub projects: Vec<Project>,
    /// De la más antigua a la más reciente.
    pub log: Vec<LogEntry>,
}

impl Data {
    pub fn record(&mut self, entry: LogEntry) {
        self.log.push(entry);
        let excess = self.log.len().saturating_sub(MAX_LOG);
        self.log.drain(..excess);
    }
}

pub struct Store {
    file: PathBuf,
    pub data: Data,
}

impl Store {
    /// Abre el archivo. Si está dañado lo aparta, para no perder su contenido.
    pub fn open(file: PathBuf) -> io::Result<Self> {
        let data = match fs::read(&file) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(data) => data,
                Err(_) => {
                    fs::rename(&file, file.with_extension("damaged.json"))?;
                    Data::default()
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => Data::default(),
            Err(e) => return Err(e),
        };
        Ok(Self { file, data })
    }

    /// Aplica un cambio y lo guarda. Si no se puede guardar, el cambio se descarta.
    pub fn update(&mut self, change: impl FnOnce(&mut Data)) -> io::Result<()> {
        let mut next = self.data.clone();
        change(&mut next);
        write_atomic(&self.file, &serde_json::to_vec_pretty(&next)?)?;
        self.data = next;
        Ok(())
    }
}

/// Escribe en un archivo temporal y lo renombra, para no dejarlo a medias.
fn write_atomic(file: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = file.with_extension("tmp");
    fs::write(&temp, bytes)?;
    fs::rename(&temp, file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Tree;

    #[test]
    fn keeps_changes_between_sessions() {
        let t = Tree::new();
        let file = t.path("datos/proyectos.json");
        let project = Project {
            path: t.path("web"),
            name: "web".into(),
            kind: ProjectKind::Web,
            rules: BTreeMap::from([("apps/web/dist".into(), Rule::Never)]),
        };
        let mut store = Store::open(file.clone()).unwrap();
        store
            .update(|d| {
                d.projects.push(project.clone());
                d.language = Language::En;
            })
            .unwrap();
        // La segunda escritura reemplaza un archivo que ya existe.
        store.update(|d| d.projects.push(project.clone())).unwrap();

        let again = Store::open(file).unwrap();
        assert_eq!(again.data.projects.len(), 2);
        assert_eq!(again.data.language, Language::En);
    }

    #[test]
    fn sets_a_damaged_file_aside() {
        let t = Tree::new();
        let file = t.path("proyectos.json");
        fs::write(&file, "{ roto").unwrap();
        assert_eq!(Store::open(file).unwrap().data, Data::default());
        assert_eq!(
            fs::read_to_string(t.path("proyectos.damaged.json")).unwrap(),
            "{ roto"
        );
    }
}
