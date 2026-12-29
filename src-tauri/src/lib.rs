mod detect;
mod git;
mod measure;
mod rules;
mod store;
#[cfg(test)]
mod testing;

use detect::Found;
use git::GitError;
use measure::Size;
use rules::{Recovery, Selection};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use store::{Language, Project, Store};
use tauri::{Manager, State};

type AppStore = Mutex<Store>;

/// Errores que la interfaz traduce al idioma elegido.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "code", content = "detail")]
enum AppError {
    NotFound,
    NotAProject,
    UnknownProject,
    Save(String),
    GitMissing,
    NotARepository,
    GitTimeout,
    Git(String),
    Internal(String),
}

impl From<GitError> for AppError {
    fn from(error: GitError) -> Self {
        match error {
            GitError::Missing => Self::GitMissing,
            GitError::NotARepository => Self::NotARepository,
            GitError::Timeout => Self::GitTimeout,
            GitError::Failed(detail) => Self::Git(detail),
        }
    }
}

#[derive(Serialize)]
struct ProjectView {
    #[serde(flatten)]
    project: Project,
    /// Falso si la carpeta se movió o su disco no está conectado.
    exists: bool,
}

#[derive(Serialize)]
struct AppState {
    language: Language,
    projects: Vec<ProjectView>,
}

#[derive(Debug, Serialize)]
struct Folder {
    path: PathBuf,
    relative: PathBuf,
    selection: Selection,
    recovery: Recovery,
    #[serde(flatten)]
    size: Size,
}

fn lock(store: &AppStore) -> MutexGuard<'_, Store> {
    // Los datos solo cambian después de guardarse, así que siguen siendo válidos.
    store.lock().unwrap_or_else(|e| e.into_inner())
}

fn view(store: &Store) -> AppState {
    AppState {
        language: store.data.language,
        projects: store
            .data
            .projects
            .iter()
            .map(|p| ProjectView {
                exists: p.path.is_dir(),
                project: p.clone(),
            })
            .collect(),
    }
}

fn save(store: &mut Store, change: impl FnOnce(&mut store::Data)) -> Result<(), AppError> {
    store
        .update(change)
        .map_err(|e| AppError::Save(e.to_string()))
}

/// Ruta real de la carpeta, para no agregar dos veces el mismo proyecto.
fn real_dir(path: &Path) -> Result<PathBuf, AppError> {
    let real = dunce::canonicalize(path).map_err(|_| AppError::NotFound)?;
    if real.is_dir() {
        Ok(real)
    } else {
        Err(AppError::NotFound)
    }
}

fn read_project(path: &Path) -> Result<Project, AppError> {
    let path = real_dir(path)?;
    let kind = detect::detect(&path).ok_or(AppError::NotAProject)?;
    let name = match path.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => path.display().to_string(),
    };
    Ok(Project { path, name, kind })
}

fn measure_folders(project: &Project) -> Vec<Folder> {
    let mut folders: Vec<Folder> = rules::candidates(&project.path, project.kind)
        .into_iter()
        .map(|c| Folder {
            relative: c
                .path
                .strip_prefix(&project.path)
                .unwrap_or(&c.path)
                .to_path_buf(),
            size: measure::measure(&c.path),
            path: c.path,
            selection: c.selection,
            recovery: c.recovery,
        })
        .collect();
    folders.sort_by_key(|f| std::cmp::Reverse(f.size.bytes));
    folders
}

/// Ejecuta trabajo de disco fuera del hilo de la interfaz.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command(async)]
fn load_state(store: State<AppStore>) -> AppState {
    view(&lock(&store))
}

/// Agrega las carpetas indicadas. Si alguna no es válida, no agrega ninguna.
#[tauri::command(async)]
fn add_projects(paths: Vec<PathBuf>, store: State<AppStore>) -> Result<AppState, AppError> {
    let new = paths
        .iter()
        .map(|p| read_project(p))
        .collect::<Result<Vec<_>, _>>()?;
    let mut store = lock(&store);
    save(&mut store, |data| {
        for project in new {
            if !data.projects.iter().any(|p| p.path == project.path) {
                data.projects.push(project);
            }
        }
        data.projects.sort_by_key(|p| p.name.to_lowercase());
    })?;
    Ok(view(&store))
}

/// Quita el proyecto de la lista. Nunca toca sus archivos.
#[tauri::command(async)]
fn remove_project(path: PathBuf, store: State<AppStore>) -> Result<AppState, AppError> {
    let mut store = lock(&store);
    save(&mut store, |data| data.projects.retain(|p| p.path != path))?;
    Ok(view(&store))
}

#[tauri::command(async)]
fn set_language(language: Language, store: State<AppStore>) -> Result<(), AppError> {
    save(&mut lock(&store), |data| data.language = language)
}

#[tauri::command]
async fn discover_projects(root: PathBuf) -> Result<Vec<Found>, AppError> {
    blocking(move || Ok(detect::discover(&real_dir(&root)?))).await
}

/// Ejecuta trabajo sobre un proyecto de la lista. Rechaza rutas arbitrarias.
async fn on_project<T: Send + 'static>(
    store: State<'_, AppStore>,
    path: PathBuf,
    work: impl FnOnce(&Project) -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    let project = lock(&store)
        .data
        .projects
        .iter()
        .find(|p| p.path == path)
        .cloned()
        .ok_or(AppError::UnknownProject)?;
    blocking(move || {
        if project.path.is_dir() {
            work(&project)
        } else {
            Err(AppError::NotFound)
        }
    })
    .await
}

#[tauri::command]
async fn measure_project(
    path: PathBuf,
    store: State<'_, AppStore>,
) -> Result<Vec<Folder>, AppError> {
    on_project(store, path, |p| Ok(measure_folders(p))).await
}

#[tauri::command]
async fn git_status(path: PathBuf, store: State<'_, AppStore>) -> Result<git::Status, AppError> {
    on_project(store, path, |p| Ok(git::status(&p.path)?)).await
}

#[tauri::command]
async fn git_fetch(path: PathBuf, store: State<'_, AppStore>) -> Result<(), AppError> {
    on_project(store, path, |p| Ok(git::fetch(&p.path)?)).await
}

#[tauri::command]
async fn git_history(
    path: PathBuf,
    store: State<'_, AppStore>,
) -> Result<Vec<git::Commit>, AppError> {
    on_project(store, path, |p| Ok(git::history(&p.path)?)).await
}

#[tauri::command]
async fn git_file_diff(
    path: PathBuf,
    file: git::ChangedFileRef,
    store: State<'_, AppStore>,
) -> Result<git::Diff, AppError> {
    on_project(store, path, move |p| Ok(git::file_diff(&p.path, &file)?)).await
}

#[tauri::command]
async fn git_commit_diff(
    path: PathBuf,
    hash: String,
    store: State<'_, AppStore>,
) -> Result<git::Diff, AppError> {
    on_project(store, path, move |p| Ok(git::commit_diff(&p.path, &hash)?)).await
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let file = app.path().app_data_dir()?.join("projects.json");
            app.manage(Mutex::new(Store::open(file)?));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_state,
            add_projects,
            remove_project,
            set_language,
            discover_projects,
            measure_project,
            git_status,
            git_fetch,
            git_history,
            git_file_diff,
            git_commit_diff
        ])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar la aplicación");
}

#[cfg(test)]
mod tests {
    use super::*;
    use testing::Tree;

    /// Ruta, tamaño y fecha de cada archivo, para comprobar que nada cambia.
    fn snapshot(dir: &Path) -> Vec<(PathBuf, u64, std::time::SystemTime)> {
        let mut all = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            // En Windows, `entry.metadata()` puede traer la fecha de una carpeta
            // con retraso; esta consulta lee la del propio elemento.
            let meta = std::fs::symlink_metadata(entry.path()).unwrap();
            if meta.is_dir() {
                all.extend(snapshot(&entry.path()));
            }
            all.push((entry.path(), meta.len(), meta.modified().unwrap()));
        }
        all.sort();
        all
    }

    #[test]
    fn measures_a_project_without_changing_it() {
        let t = Tree::new();
        t.file("ProjectSettings/ProjectVersion.txt", 5);
        t.file("Assets/escena.unity", 300);
        t.file("Library/cache.bin", 1000);
        t.file("Builds/juego.exe", 4000);
        let before = snapshot(t.root());

        let project = read_project(t.root()).unwrap();
        let folders = measure_folders(&project);

        let sizes: Vec<_> = folders
            .iter()
            .map(|f| (f.relative.to_string_lossy().into_owned(), f.size.bytes))
            .collect();
        assert_eq!(
            sizes,
            vec![("Builds".into(), 4000), ("Library".into(), 1000)]
        );
        assert_eq!(snapshot(t.root()), before);
    }

    #[test]
    fn rejects_folders_that_are_not_projects() {
        let t = Tree::new();
        assert_eq!(read_project(t.root()), Err(AppError::NotAProject));
        assert_eq!(read_project(&t.path("nada")), Err(AppError::NotFound));
    }
}
