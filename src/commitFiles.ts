import type { ChangedFile } from "./api";

const SECRET = /(^|\/)(\.env(\..+)?|id_(rsa|dsa|ecdsa|ed25519)|.+\.(pem|key|pfx|p12|keystore|jks))$/i;
const EXAMPLE = /\.(example|sample|template|dist)$/i;

/** Archivo nuevo que suele guardar claves: subirlo por error es difícil de deshacer. */
export const maybeSecret = (file: ChangedFile) =>
  file.change === "untracked" && SECRET.test(file.path) && !EXAMPLE.test(file.path);

/** git muestra un repositorio dentro de otro como una carpeta sin agregar. */
export const isNestedRepository = (file: ChangedFile) =>
  file.change === "untracked" && file.path.endsWith("/");

/**
 * Junta cada archivo de Unity con su `.meta`, que siempre deben viajar juntos.
 * El primero de cada grupo es el que se muestra.
 */
export function groupMeta(files: ChangedFile[]): ChangedFile[][] {
  const metas = new Map<string, ChangedFile>();
  const names = new Set(files.filter((f) => f.change !== "conflicted").map((f) => f.path));
  for (const file of files) {
    const owner = file.path.replace(/\.meta$/, "");
    if (owner !== file.path && file.change !== "conflicted" && names.has(owner)) {
      metas.set(owner, file);
    }
  }
  const grouped = new Set(metas.values());
  return files
    .filter((f) => !grouped.has(f))
    .map((f) => {
      const meta = metas.get(f.path);
      return meta ? [f, meta] : [f];
    });
}
