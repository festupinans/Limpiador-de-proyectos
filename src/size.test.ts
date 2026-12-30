import { expect, test } from "vitest";
import type { Folder } from "./api";
import { formatSize, sum } from "./size";

const folder = (path: string, bytes: number, blocked = false): Folder => ({
  path,
  relative: path,
  bytes,
  selection: "auto",
  blocker: blocked ? { code: "tracked" } : null,
  warnings: [],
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

test("no cuenta dos veces una carpeta ni suma las bloqueadas", () => {
  expect(sum([folder("a", 10), folder("b", 5), folder("a", 10), folder("c", 99, true)])).toBe(15);
});
