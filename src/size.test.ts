import { expect, test } from "vitest";
import type { Folder, Rule } from "./api";
import { formatSize, sum } from "./size";

const folder = (path: string, bytes: number, blocked = false, rule: Rule | null = null): Folder => ({
  path,
  relative: path,
  bytes,
  selection: "auto",
  blocker: blocked ? { code: "tracked" } : null,
  warnings: [],
  rule,
  recovery: "runOrBuild",
  files: 1,
  unreadable: 0,
});

test("elige la unidad y el separador decimal de cada idioma", () => {
  expect(formatSize(0, "es")).toBe("0 B");
  expect(formatSize(1536, "es")).toBe("1,5 KB");
  expect(formatSize(1536, "en")).toBe("1.5 KB");
  expect(formatSize(6 * 1024 ** 3, "es")).toBe("6 GB");
});

test("no muestra 1024 cuando el redondeo alcanza la unidad siguiente", () => {
  expect(formatSize(1024 ** 2 - 1, "en")).toBe("1 MB");
});

test("no cuenta dos veces una carpeta ni suma las bloqueadas ni las ignoradas", () => {
  const extra = [folder("c", 99, true), folder("d", 99, false, "never")];
  expect(sum([folder("a", 10), folder("b", 5), folder("a", 10), ...extra])).toBe(15);
});
