import type { Folder, Loadable, Project } from "./api";
import { sum } from "./size";

interface Props {
  projects: Project[];
  measurements: Record<string, Loadable<Folder[]>>;
}

/** Reparte el espacio recuperable entre los proyectos, con el color de su tipo. */
export function SpaceBar({ projects, measurements }: Props) {
  const parts = projects
    .map(({ path, kind }) => {
      const m = measurements[path];
      return { path, kind, bytes: m?.status === "ready" ? sum(m.value) : 0 };
    })
    .filter((p) => p.bytes > 0)
    .sort((a, b) => b.bytes - a.bytes);
  return (
    <div className="space-bar" aria-hidden="true">
      {parts.map((p) => (
        <span key={p.path} className={p.kind} style={{ flexGrow: p.bytes }} />
      ))}
    </div>
  );
}
