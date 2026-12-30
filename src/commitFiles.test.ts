import { expect, test } from "vitest";
import type { Change } from "./api";
import { isNestedRepository, maybeSecret } from "./commitFiles";

const file = (path: string, change: Change = "untracked") => ({ path, from: null, change });

test("reconoce archivos nuevos que suelen guardar claves", () => {
  for (const path of [".env", "api/.env.local", "certs/servidor.pem", "id_rsa", "firma.PFX"]) {
    expect(maybeSecret(file(path)), path).toBe(true);
  }
  for (const path of [".env.example", "src/env.ts", "entorno.envio", "teclas.keyboard"]) {
    expect(maybeSecret(file(path)), path).toBe(false);
  }
  // Si git ya lo guarda, avisar no evita nada.
  expect(maybeSecret(file(".env", "modified"))).toBe(false);
});

test("reconoce un repositorio dentro de otro", () => {
  expect(isNestedRepository(file("plugins/otro/"))).toBe(true);
  expect(isNestedRepository(file("plugins/otro.ts"))).toBe(false);
});
