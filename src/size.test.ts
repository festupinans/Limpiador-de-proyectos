import { expect, test } from "vitest";
import type { Folder, Selection } from "./api";
import { formatSize, totals } from "./size";

const folder = (path: string, bytes: number, selection: Selection): Folder => ({
  path,
  relative: path,
  bytes,
  selection,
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

test("separa lo automático de lo que exige revisión y no cuenta dos veces", () => {
  const folders = [folder("a", 10, "auto"), folder("b", 5, "review"), folder("a", 10, "auto")];
  expect(totals(folders)).toEqual({ auto: 10, review: 5 });
});
