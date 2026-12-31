import { expect, test } from "vitest";
import type { Folder, Loadable } from "./api";
import { unusedProjects } from "./unused";

test("avisa solo de proyectos grandes sin cambios en tres meses", () => {
  const day = 24 * 60 * 60 * 1000;
  const now = 1000 * day;
  const project = (path: string) => ({ path, name: path, kind: "unity" as const, exists: true });
  const size = (gb: number): Loadable<Folder[]> => ({
    status: "ready",
    value: [{ path: "x", bytes: gb * 1024 ** 3, blocker: null, rule: null } as Folder],
  });
  const found = unusedProjects(
    ["viejo", "reciente", "chico", "midiendo", "vacio"].map(project),
    { viejo: size(2), reciente: size(9), chico: size(0.5), vacio: size(5) },
    { viejo: now - 91 * day, reciente: now - 89 * day, chico: 0, midiendo: 0, vacio: null },
    now,
  );
  expect(found.map((p) => p.path)).toEqual(["viejo"]);
});
