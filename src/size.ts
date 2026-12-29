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

/** Suma por ruta: dos proyectos de la lista pueden compartir una carpeta. */
export function totals(folders: Folder[]): { auto: number; review: number } {
  const unique = new Map(folders.map((f) => [f.path, f]));
  const result = { auto: 0, review: 0 };
  for (const folder of unique.values()) {
    result[folder.selection] += folder.bytes;
  }
  return result;
}
