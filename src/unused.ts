import type { Folder, Loadable, Project } from "./api";
import { sum } from "./size";

const DAYS = 90;
const MIN_BYTES = 1024 ** 3;

/** Proyectos que llevan meses sin cambios y tienen mucho que liberar. */
export function unusedProjects(
  projects: Project[],
  measurements: Record<string, Loadable<Folder[]>>,
  activity: Record<string, number | null>,
  now = Date.now(),
): Project[] {
  return projects.filter(({ path }) => {
    const last = activity[path];
    const m = measurements[path];
    return (
      last != null &&
      now - last > DAYS * 24 * 60 * 60 * 1000 &&
      m?.status === "ready" &&
      sum(m.value) >= MIN_BYTES
    );
  });
}
