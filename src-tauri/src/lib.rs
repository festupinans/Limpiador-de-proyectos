mod actions;
mod clean;
mod detect;
mod git;
mod login;
mod measure;
mod rules;
mod safety;
mod store;
#[cfg(test)]
mod testing;
mod trash;

use detect::Found;
use git::GitError;
use login::{Account, LoginError};
use measure::Size;
use rules::{Recovery, Selection};
use safety::{Blocker, Warning};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};
use store::{Language, LogEntry, Project, Rule, Sort, Store, Theme};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

type AppStore = Mutex<Store>;

/// Número del último intento de iniciar sesión. Al cambiar, el anterior termina.
#[derive(Default)]
struct LoginAttempt(AtomicU32);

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
    GitIdentity,
    GitAuth(String),
    GitNetwork(String),
    GitRejected,
    GitLocalChanges,
    GitConflicts(String),
    GitUnfinished,
    BranchName,
    BranchExists,
    Trash(String),
    Git(String),
    LoginCancelled,
    LoginTimeout,
    Login(String),
    Internal(String),
}

impl From<LoginError> for AppError {
    fn from(error: LoginError) -> Self {
        match error {
            LoginError::Cancelled => Self::LoginCancelled,
            LoginError::Timeout => Self::LoginTimeout,
            LoginError::Failed(detail) => Self::Login(detail),
        }
    }
}

impl From<GitError> for AppError {
    fn from(error: GitError) -> Self {
        match error {
            GitError::Missing => Self::GitMissing,
            GitError::NotARepository => Self::NotARepository,
            GitError::Timeout => Self::GitTimeout,
            GitError::Identity => Self::GitIdentity,
            GitError::Auth(detail) => Self::GitAuth(detail),
            GitError::Network(detail) => Self::GitNetwork(detail),
            GitError::Rejected => Self::GitRejected,
            GitError::LocalChanges => Self::GitLocalChanges,
            GitError::Conflicts(files) => Self::GitConflicts(files),
            GitError::Unfinished => Self::GitUnfinished,
            GitError::BranchName => Self::BranchName,
            GitError::BranchExists => Self::BranchExists,
            GitError::Trash(detail) => Self::Trash(detail),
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
#[serde(rename_all = "camelCase")]
struct AppState {
    language: Language,
    theme: Theme,
    sort: Sort,
    permanent: bool,
    account: Option<Account>,
    /// Falso si esta compilación no tiene los datos de Google.
    can_log_in: bool,
    projects: Vec<ProjectView>,
}

#[derive(Debug, Serialize)]
struct Folder {
    path: PathBuf,
    relative: PathBuf,
    selection: Selection,
    recovery: Recovery,
    blocker: Option<Blocker>,
    warnings: Vec<Warning>,
    rule: Option<Rule>,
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
        theme: store.data.theme,
        sort: store.data.sort,
        permanent: store.data.permanent,
        account: store.data.account.clone(),
        can_log_in: login::google().is_some(),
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
    Ok(Project {
        path,
        name,
        kind,
        rules: Default::default(),
    })
}

fn measure_folders(project: &Project) -> Vec<Folder> {
    let mut folders: Vec<Folder> = rules::candidates(&project.path, project.kind)
        .into_iter()
        .map(|c| {
            let report = safety::inspect(&project.path, &c);
            Folder {
                relative: project.relative(&c.path),
                rule: project.rule(&c.path),
                size: measure::measure(&c.path),
                selection: report.selection(c.selection),
                blocker: report.blocker,
                warnings: report.warnings,
                recovery: c.recovery,
                path: c.path,
            }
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

/// Aplica el tema también a la barra de título y a los cuadros del sistema.
fn apply_theme(app: &AppHandle, theme: Theme) {
    app.set_theme(match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    });
}

#[tauri::command(async)]
fn set_theme(theme: Theme, app: AppHandle, store: State<AppStore>) -> Result<(), AppError> {
    save(&mut lock(&store), |data| data.theme = theme)?;
    apply_theme(&app, theme);
    Ok(())
}

#[tauri::command(async)]
fn set_sort(sort: Sort, store: State<AppStore>) -> Result<(), AppError> {
    save(&mut lock(&store), |data| data.sort = sort)
}

#[tauri::command(async)]
fn set_permanent(permanent: bool, store: State<AppStore>) -> Result<(), AppError> {
    save(&mut lock(&store), |data| data.permanent = permanent)
}

/// Guarda qué hacer siempre con una carpeta. Sin `rule`, decide la aplicación.
#[tauri::command(async)]
fn set_rule(
    path: PathBuf,
    folder: PathBuf,
    rule: Option<Rule>,
    store: State<AppStore>,
) -> Result<(), AppError> {
    let mut store = lock(&store);
    if !store.data.projects.iter().any(|p| p.path == path) {
        return Err(AppError::UnknownProject);
    }
    save(&mut store, |data| {
        for project in data.projects.iter_mut().filter(|p| p.path == path) {
            let key = store::rule_key(&folder);
            match rule {
                Some(rule) => project.rules.insert(key, rule),
                None => project.rules.remove(&key),
            };
        }
    })
}

/// Abre el navegador y espera a que la persona inicie sesión con Google.
#[tauri::command]
async fn log_in(app: AppHandle) -> Result<Account, AppError> {
    blocking(move || {
        let google = login::google().ok_or(AppError::Login("GOOGLE_CLIENT_SECRET".into()))?;
        let attempt = &app.state::<LoginAttempt>().0;
        let number = attempt.fetch_add(1, Ordering::SeqCst) + 1;
        let account = login::login(
            &google,
            |url| {
                let opened = app.opener().open_url(url, None::<&str>);
                opened.map_err(|e| e.to_string())
            },
            || attempt.load(Ordering::SeqCst) != number,
        )?;
        let store = app.state::<AppStore>();
        save(&mut lock(&store), |data| {
            data.account = Some(account.clone())
        })?;
        // La persona está en el navegador: la aplicación vuelve a primer plano.
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.set_focus();
        }
        Ok(account)
    })
    .await
}

#[tauri::command(async)]
fn cancel_log_in(attempt: State<LoginAttempt>) {
    attempt.0.fetch_add(1, Ordering::SeqCst);
}

#[tauri::command(async)]
fn log_out(store: State<AppStore>) -> Result<(), AppError> {
    save(&mut lock(&store), |data| data.account = None)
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

/// Cuándo se cambió un archivo propio del proyecto por última vez.
#[tauri::command]
async fn last_activity(path: PathBuf, store: State<'_, AppStore>) -> Result<Option<u64>, AppError> {
    on_project(store, path, |p| {
        let regenerable = rules::candidates(&p.path, p.kind);
        let skip: Vec<_> = regenerable.into_iter().map(|c| c.path).collect();
        Ok(measure::last_change(&p.path, &skip)
            .and_then(|t| t.min(SystemTime::now()).duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64))
    })
    .await
}

/// Borra carpetas de un proyecto y registra cada una.
#[tauri::command]
async fn clean_folders(
    path: PathBuf,
    folders: Vec<PathBuf>,
    permanent: bool,
    app: AppHandle,
    store: State<'_, AppStore>,
) -> Result<Vec<clean::Cleaned>, AppError> {
    on_project(store, path, move |project| {
        let store = app.state::<AppStore>();
        let remove = if permanent {
            clean::delete
        } else {
            trash::trash
        };
        let mut unsaved = None;
        let results = clean::clean(project, &folders, remove, |folder, bytes| {
            let entry = LogEntry {
                date: now(),
                project: project.path.clone(),
                folder: folder.to_path_buf(),
                bytes,
                permanent,
            };
            unsaved = save(&mut lock(&store), |data| data.record(entry)).err();
        });
        // La carpeta ya se borró: el fallo del registro no debe ocultar el resultado.
        if let Some(e) = unsaved {
            eprintln!("No se pudo guardar el registro: {e:?}");
        }
        Ok(results)
    })
    .await
}

/// Carpetas borradas de un proyecto, primero las más recientes.
#[tauri::command(async)]
fn cleanup_log(path: PathBuf, store: State<AppStore>) -> Vec<LogEntry> {
    let store = lock(&store);
    let entries = store.data.log.iter().rev();
    entries.filter(|e| e.project == path).cloned().collect()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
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

#[tauri::command]
async fn git_commit(
    path: PathBuf,
    message: String,
    files: Vec<git::ChangedFileRef>,
    store: State<'_, AppStore>,
) -> Result<(), AppError> {
    on_project(store, path, move |p| {
        Ok(actions::commit(&p.path, &message, &files)?)
    })
    .await
}

/// Devuelve archivos al último commit. Su contenido actual va a la papelera.
#[tauri::command]
async fn git_discard(
    path: PathBuf,
    files: Vec<String>,
    store: State<'_, AppStore>,
) -> Result<(), AppError> {
    on_project(store, path, move |p| {
        Ok(actions::discard(&p.path, &files, trash::trash)?)
    })
    .await
}

#[tauri::command]
async fn git_push(path: PathBuf, store: State<'_, AppStore>) -> Result<(), AppError> {
    on_project(store, path, |p| Ok(actions::push(&p.path)?)).await
}

#[tauri::command]
async fn git_pull(path: PathBuf, store: State<'_, AppStore>) -> Result<(), AppError> {
    on_project(store, path, |p| Ok(actions::pull(&p.path)?)).await
}

#[tauri::command]
async fn git_branches(
    path: PathBuf,
    store: State<'_, AppStore>,
) -> Result<actions::Branches, AppError> {
    on_project(store, path, |p| Ok(actions::branches(&p.path)?)).await
}

#[tauri::command]
async fn git_switch(
    path: PathBuf,
    branch: String,
    to: actions::SwitchTo,
    store: State<'_, AppStore>,
) -> Result<(), AppError> {
    on_project(store, path, move |p| {
        Ok(actions::switch(&p.path, &branch, to)?)
    })
    .await
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(LoginAttempt::default())
        .setup(|app| {
            let file = app.path().app_data_dir()?.join("projects.json");
            let store = Store::open(file)?;
            apply_theme(app.handle(), store.data.theme);
            app.manage(Mutex::new(store));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_state,
            add_projects,
            remove_project,
            set_language,
            set_theme,
            set_sort,
            set_permanent,
            set_rule,
            last_activity,
            log_in,
            cancel_log_in,
            log_out,
            discover_projects,
            measure_project,
            clean_folders,
            cleanup_log,
            git_status,
            git_fetch,
            git_history,
            git_file_diff,
            git_commit_diff,
            git_commit,
            git_discard,
            git_push,
            git_pull,
            git_branches,
            git_switch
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
