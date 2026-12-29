import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

export type Kind = "unity" | "unreal" | "web";
export type Language = "es" | "en";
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
  | "webBuild";

export interface Project {
  path: string;
  name: string;
  kind: Kind;
  exists: boolean;
}

export interface AppState {
  language: Language;
  projects: Project[];
}

export interface Found {
  path: string;
  kind: Kind;
}

export interface Folder {
  path: string;
  relative: string;
  selection: Selection;
  recovery: Recovery;
  bytes: number;
  files: number;
  unreadable: number;
}

export type ErrorCode = "notFound" | "notAProject" | "unknownProject" | "save" | "internal";

export const loadState = () => invoke<AppState>("load_state");
export const addProjects = (paths: string[]) => invoke<AppState>("add_projects", { paths });
export const removeProject = (path: string) => invoke<AppState>("remove_project", { path });
export const setLanguage = (language: Language) => invoke<void>("set_language", { language });
export const discoverProjects = (root: string) => invoke<Found[]>("discover_projects", { root });
export const measureProject = (path: string) => invoke<Folder[]>("measure_project", { path });

export const pickFolder = (title: string) => open({ directory: true, title });

/** Código de un error de Rust; cualquier otro fallo se trata como interno. */
export function errorCode(error: unknown): ErrorCode {
  if (typeof error === "object" && error !== null && "code" in error) {
    return error.code as ErrorCode;
  }
  return "internal";
}
