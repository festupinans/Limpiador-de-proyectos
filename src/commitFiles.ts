import type { ChangedFile } from "./api";

const SECRET = /(^|\/)(\.env(\..+)?|id_(rsa|dsa|ecdsa|ed25519)|.+\.(pem|key|pfx|p12|keystore|jks))$/i;
const EXAMPLE = /\.(example|sample|template|dist)$/i;

/** Archivo nuevo que suele guardar claves: subirlo por error es difícil de deshacer. */
export const maybeSecret = (file: ChangedFile) =>
  file.change === "untracked" && SECRET.test(file.path) && !EXAMPLE.test(file.path);

/** git muestra un repositorio dentro de otro como una carpeta sin agregar. */
export const isNestedRepository = (file: ChangedFile) =>
  file.change === "untracked" && file.path.endsWith("/");
