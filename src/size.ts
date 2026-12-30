import type { Folder, Language } from "./api";

const UNITS = ["B", "KB", "MB", "GB", "TB"];

/** Usa 1024 como base, igual que el Explorador de Windows. */
export function formatSize(bytes: number, language: Language): string {
  let value = bytes;
  let unit = 0;
  while (unit < UNITS.length - 1 && Math.round(value * 10) / 10 >= 1024) {
    value /= 1024;
    unit += 1;
  }
  const digits = unit === 0 || value >= 100 ? 0 : 1;
  return `${value.toLocaleString(language, { maximumFractionDigits: digits })} ${UNITS[unit]}`;
}

/** Se puede borrar: nada la bloquea y el usuario no pidió ignorarla. */
export const isCleanable = (folder: Folder) => !folder.blocker && folder.rule !== "never";

/**
 * Suma lo que se puede borrar. Cuenta cada ruta una vez, porque dos proyectos
 * de la lista pueden compartir una carpeta.
 */
export function sum(folders: Folder[]): number {
  const unique = new Map(folders.filter(isCleanable).map((f) => [f.path, f.bytes]));
  return [...unique.values()].reduce((total, bytes) => total + bytes, 0);
}
