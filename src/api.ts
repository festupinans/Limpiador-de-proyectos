import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

export type Kind = "unity" | "unreal" | "web";
export type Language = "es" | "en";
export type Theme = "system" | "light" | "dark";
export type Sort = "name" | "size" | "activity";
export type AutoClean = "never" | "weekly" | "monthly";
/** Lo que el usuario decidió para una carpeta; sin regla decide la aplicación. */
export type Rule = "always" | "never";
export type Selection = "auto" | "review";
export type Recovery =
  | "unityLibrary"
  | "editorUse"
  | "gameBuild"
  | "unrealOpen"
  | "newLogs"
  | "cppBuild"
  | "installDependencies"
  | "installWithoutLock"
  | "runOrBuild"
  | "webBuild"
  | "cache";

export interface Project {
  path: string;
  name: string;
  kind: Kind;
  exists: boolean;
}

export interface Account {
  id: string;
  name: string | null;
  email: string;
}

export interface AppState {
  language: Language;
  theme: Theme;
  sort: Sort;
  /** Opción inicial al limpiar: borrar en vez de usar la papelera. */
  permanent: boolean;
  autoClean: AutoClean;
  account: Account | null;
  canLogIn: boolean;
  projects: Project[];
}

export interface Found {
  path: string;
  kind: Kind;
}

export type BlockerCode =
  | "tracked"
  | "protected"
  | "repository"
  | "gitFailed"
  | "unreadable"
  | "notRegenerable"
  | "ignored"
  | "inUse"
  | "programsUnknown";

/** Motivo que impide borrar; `detail` es el archivo o el programa. */
export interface Blocker {
  code: BlockerCode;
  detail?: string;
}

export type WarningCode = "noGit" | "notIgnored" | "containsEnv";

export interface Warning {
  code: WarningCode;
  detail?: string;
}

export interface Folder {
  path: string;
  relative: string;
  selection: Selection;
  recovery: Recovery;
  blocker: Blocker | null;
  warnings: Warning[];
  rule: Rule | null;
  bytes: number;
  files: number;
  unreadable: number;
}

export type Cleaned = { path: string; relative: string } & (
  | { status: "removed"; bytes: number }
  | { status: "blocked"; blocker: Blocker }
  | { status: "failed"; detail: string }
);

export interface LogEntry {
  date: number;
  project: string;
  folder: string;
  bytes: number;
  permanent: boolean;
}

export type Change = "added" | "modified" | "deleted" | "renamed" | "conflicted" | "untracked";

export interface ChangedFile {
  path: string;
  from: string | null;
  change: Change;
}

export interface GitStatus {
  root: string;
  branch: string | null;
  upstream: string | null;
  hasRemote: boolean;
  hasCommits: boolean;
  ahead: number;
  behind: number;
  files: ChangedFile[];
  fileCount: number;
  lastFetch: number | null;
  /** Hay una combinación de ramas sin terminar. */
  merging: boolean;
  /** Página para crear un pull request de esta rama. */
  pullRequest: string | null;
}

export interface Branches {
  local: string[];
  /** Ramas del servidor que aún no existen en el equipo, como `origin/idea`. */
  remote: string[];
}

/** Qué versión de un archivo en conflicto se conserva. */
export type Keep = "mine" | "theirs" | "edited";

export type SwitchTo = "local" | "remote" | "new";

export interface Commit {
  hash: string;
  author: string;
  date: number;
  subject: string;
  local: boolean;
}

export interface Diff {
  text: string;
  truncated: boolean;
}

export type ErrorCode =
  | "notFound"
  | "notAProject"
  | "unknownProject"
  | "save"
  | "gitMissing"
  | "notARepository"
  | "gitTimeout"
  | "gitIdentity"
  | "gitAuth"
  | "gitNetwork"
  | "gitRejected"
  | "gitLocalChanges"
  | "gitConflicts"
  | "gitUnfinished"
  | "branchName"
  | "branchExists"
  | "remoteUrl"
  | "folderExists"
  | "gitMarkers"
  | "trash"
  | "git"
  | "loginCancelled"
  | "loginTimeout"
  | "login"
  | "internal";

export interface AppError {
  code: ErrorCode;
  /** Mensaje técnico, sin traducir. */
  detail?: string;
}

/** Datos que se piden a Rust y pueden tardar o fallar. */
export type Loadable<T> =
  | { status: "loading" }
  | { status: "ready"; value: T }
  | { status: "error"; error: AppError };

export const loadState = () => invoke<AppState>("load_state");
export const addProjects = (paths: string[]) => invoke<AppState>("add_projects", { paths });
export const removeProject = (path: string) => invoke<AppState>("remove_project", { path });
export const setLanguage = (language: Language) => invoke<void>("set_language", { language });
export const setTheme = (theme: Theme) => invoke<void>("set_theme", { theme });
export const setSort = (sort: Sort) => invoke<void>("set_sort", { sort });
export const setPermanent = (permanent: boolean) => invoke<void>("set_permanent", { permanent });
export const setAutoClean = (autoClean: AutoClean) =>
  invoke<void>("set_auto_clean", { autoClean });
/** Bytes que envió a la papelera la limpieza automática desde la última consulta. */
export const autoCleaned = () => invoke<number>("auto_cleaned");
export const onAutoCleaned = (action: () => void) => listen("auto-cleaned", action);
export const setRule = (path: string, folder: string, rule: Rule | null) =>
  invoke<void>("set_rule", { path, folder, rule });
/** Milisegundos desde 1970, o `null` si no hay archivos propios. */
export const lastActivity = (path: string) => invoke<number | null>("last_activity", { path });
/** Número de la versión nueva, si hay una publicada. */
export const newVersion = () => invoke<string | null>("new_version");
export const openDownloads = () => invoke<void>("open_downloads");
export const logIn = () => invoke<Account>("log_in");
export const cancelLogIn = () => invoke<void>("cancel_log_in");
export const logOut = () => invoke<void>("log_out");
export const discoverProjects = (root: string) => invoke<Found[]>("discover_projects", { root });
export const measureProject = (path: string) => invoke<Folder[]>("measure_project", { path });

/** Nombre con el que se tratan las cachés del equipo, como si fueran un proyecto. */
export const CACHES = "caches";
export const measureCaches = () => invoke<Folder[]>("measure_caches");
export const cleanCaches = (folders: string[], permanent: boolean) =>
  invoke<Cleaned[]>("clean_caches", { folders, permanent });
export const cleanFolders = (path: string, folders: string[], permanent: boolean) =>
  invoke<Cleaned[]>("clean_folders", { path, folders, permanent });
export const cleanupLog = (path: string) => invoke<LogEntry[]>("cleanup_log", { path });
export const gitStatus = (path: string) => invoke<GitStatus>("git_status", { path });
export const gitFetch = (path: string) => invoke<void>("git_fetch", { path });
export const gitHistory = (path: string) => invoke<Commit[]>("git_history", { path });
export const gitCommitDiff = (path: string, hash: string) =>
  invoke<Diff>("git_commit_diff", { path, hash });
const fileRef = (file: ChangedFile) => ({
  path: file.path,
  from: file.from,
  untracked: file.change === "untracked",
});
export const gitFileDiff = (path: string, file: ChangedFile) =>
  invoke<Diff>("git_file_diff", { path, file: fileRef(file) });
export const gitCommit = (path: string, message: string, files: ChangedFile[]) =>
  invoke<void>("git_commit", { path, message, files: files.map(fileRef) });
/** Devuelve archivos al último commit; su contenido actual va a la papelera. */
export const gitDiscard = (path: string, files: ChangedFile[]) =>
  invoke<void>("git_discard", { path, files: files.map((f) => f.path) });
export const gitPush = (path: string) => invoke<void>("git_push", { path });
/** Con `keepConflicts`, los conflictos quedan abiertos para resolverlos. */
export const gitPull = (path: string, keepConflicts = false) =>
  invoke<void>("git_pull", { path, keepConflicts });
export const gitMerge = (path: string, branch: string) =>
  invoke<void>("git_merge", { path, branch });
export const gitResolve = (path: string, file: string, keep: Keep) =>
  invoke<void>("git_resolve", { path, file, keep });
export const gitFinishMerge = (path: string) => invoke<void>("git_finish_merge", { path });
export const gitAbortMerge = (path: string) => invoke<void>("git_abort_merge", { path });
export const gitInit = (path: string) => invoke<void>("git_init", { path });
export const gitConnect = (path: string, url: string) =>
  invoke<void>("git_connect", { path, url });
export const gitClone = (url: string, parent: string) =>
  invoke<string>("git_clone", { url, parent });
export const gitPullRequest = (path: string) => invoke<void>("git_pull_request", { path });
export const gitBranches = (path: string) => invoke<Branches>("git_branches", { path });
export const gitSwitch = (path: string, branch: string, to: SwitchTo) =>
  invoke<void>("git_switch", { path, branch, to });

export const pickFolder = (title: string) => open({ directory: true, title });

/** Error de Rust; cualquier otro fallo se trata como interno. */
export function toError(error: unknown): AppError {
  if (typeof error === "object" && error !== null && "code" in error) {
    return error as AppError;
  }
  return { code: "internal", detail: String(error) };
}

/** Espera un dato y guarda el resultado o el error. */
export async function load<T>(request: Promise<T>): Promise<Loadable<T>> {
  try {
    return { status: "ready", value: await request };
  } catch (e) {
    return { status: "error", error: toError(e) };
  }
}
