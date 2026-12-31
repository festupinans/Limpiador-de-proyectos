//! Limpieza automática. Solo borra lo que el usuario marcó siempre.

use crate::store::{Data, Project, Rule};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AutoClean {
    #[default]
    Never,
    Weekly,
    Monthly,
}

const DAY: u64 = 24 * 60 * 60 * 1000;

/// Indica si ya pasó el tiempo elegido. Las fechas son milisegundos.
pub fn is_due(data: &Data, now: u64) -> bool {
    let days = match data.auto_clean {
        AutoClean::Never => return false,
        AutoClean::Weekly => 7,
        AutoClean::Monthly => 30,
    };
    now.saturating_sub(data.last_auto_clean) >= days * DAY
}

/// Proyectos con carpetas marcadas siempre, y esas carpetas.
pub fn targets(data: &Data) -> Vec<(Project, Vec<PathBuf>)> {
    data.projects
        .iter()
        .filter_map(|project| {
            let folders: Vec<_> = project
                .rules
                .iter()
                .filter(|(_, rule)| **rule == Rule::Always)
                .map(|(key, _)| key.split('/').fold(project.path.clone(), |p, s| p.join(s)))
                .filter(|folder| folder.is_dir())
                .collect();
            (!folders.is_empty()).then(|| (project.clone(), folders))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::ProjectKind;
    use crate::testing::Tree;

    #[test]
    fn waits_for_the_chosen_time() {
        let mut data = Data {
            last_auto_clean: 100 * DAY,
            ..Data::default()
        };
        assert!(!is_due(&data, 900 * DAY));
        data.auto_clean = AutoClean::Weekly;
        assert!(!is_due(&data, 107 * DAY - 1) && is_due(&data, 107 * DAY));
        data.auto_clean = AutoClean::Monthly;
        assert!(!is_due(&data, 129 * DAY) && is_due(&data, 130 * DAY));
        // Un reloj atrasado no adelanta la limpieza.
        assert!(!is_due(&data, 0));
    }

    #[test]
    fn only_takes_folders_marked_always() {
        let t = Tree::new();
        for dir in ["Library", "Temp", "Logs", "apps/web/dist"] {
            t.dir(dir);
        }
        let rules = [
            ("Library", Rule::Never),
            ("Temp", Rule::Always),
            ("apps/web/dist", Rule::Always),
            ("ya-no-existe", Rule::Always),
        ];
        let project = Project {
            path: t.root().to_path_buf(),
            name: "prueba".into(),
            kind: ProjectKind::Unity,
            rules: rules.map(|(k, r)| (k.to_string(), r)).into(),
        };
        let data = Data {
            projects: vec![project],
            ..Data::default()
        };
        let found = targets(&data);
        assert_eq!(found[0].1, [t.path("Temp"), t.path("apps/web/dist")]);
    }
}
