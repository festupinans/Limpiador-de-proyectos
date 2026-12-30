import { expect, test } from "vitest";
import type { Change } from "./api";
import { groupMeta, isNestedRepository, maybeSecret } from "./commitFiles";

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

test("junta cada archivo de Unity con su .meta", () => {
  const files = [
    file("Assets/Jugador.cs", "modified"),
    file("Assets/Jugador.cs.meta"),
    file("Assets/Nueva.meta"),
    file("Assets/a.png", "conflicted"),
    file("Assets/a.png.meta", "modified"),
  ];
  expect(groupMeta(files).map((g) => g.map((x) => x.path))).toEqual([
    ["Assets/Jugador.cs", "Assets/Jugador.cs.meta"],
    ["Assets/Nueva.meta"],
    ["Assets/a.png"],
    ["Assets/a.png.meta"],
  ]);
});
