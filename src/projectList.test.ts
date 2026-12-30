import { expect, test } from "vitest";
import type { Folder, Loadable, Project } from "./api";
import { filterProjects, sortProjects } from "./projectList";

const project = (name: string, kind: Project["kind"]): Project => ({
  path: `/trabajo/${name}`,
  name,
  kind,
  exists: true,
});
const list = [project("Carreras", "unity"), project("Pokémon", "unity"), project("tienda", "web")];
const names = (projects: Project[]) => projects.map((p) => p.name);

test("filtra por nombre o tipo sin mirar tildes ni mayúsculas", () => {
  expect(names(filterProjects(list, "pokemon"))).toEqual(["Pokémon"]);
  expect(names(filterProjects(list, " UNITY carr "))).toEqual(["Carreras"]);
  expect(filterProjects(list, "")).toHaveLength(3);
  expect(filterProjects(list, "nada")).toEqual([]);
});

test("ordena por espacio o actividad y deja al final lo que no se sabe", () => {
  const ready = (bytes: number): Loadable<Folder[]> => ({
    status: "ready",
    value: [{ path: String(bytes), bytes, blocker: null, rule: null } as Folder],
  });
  const measured = { "/trabajo/Carreras": ready(5), "/trabajo/tienda": ready(9) };
  expect(names(sortProjects(list, "size", measured, {}))).toEqual(["tienda", "Carreras", "Pokémon"]);
  const active = { "/trabajo/Pokémon": 20, "/trabajo/tienda": 30, "/trabajo/Carreras": null };
  expect(names(sortProjects(list, "activity", {}, active))).toEqual([
    "tienda",
    "Pokémon",
    "Carreras",
  ]);
  expect(sortProjects(list, "name", measured, active)).toEqual(list);
});
