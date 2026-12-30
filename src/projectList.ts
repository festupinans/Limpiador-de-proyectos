import type { Loadable, Project, Folder, Sort } from "./api";
import { sum } from "./size";

const plain = (text: string) =>
  text.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

/** Busca todas las palabras en el nombre, el tipo o la ruta, sin mirar tildes. */
export function filterProjects(projects: Project[], text: string): Project[] {
  const words = plain(text).split(/\s+/).filter(Boolean);
  return projects.filter((p) => {
    const where = plain(`${p.name} ${p.kind} ${p.path}`);
    return words.every((word) => where.includes(word));
  });
}

/** Lo más grande o reciente va primero, y lo que aún no se sabe, al final. */
export function sortProjects(
  projects: Project[],
  sort: Sort,
  measurements: Record<string, Loadable<Folder[]>>,
  activity: Record<string, number | null>,
): Project[] {
  // La lista ya llega ordenada por nombre, y `sort` conserva los empates.
  if (sort === "name") return projects;
  const value = ({ path }: Project) => {
    if (sort === "activity") return activity[path] ?? -1;
    const m = measurements[path];
    return m?.status === "ready" ? sum(m.value) : -1;
  };
  return [...projects].sort((a, b) => value(b) - value(a));
}
