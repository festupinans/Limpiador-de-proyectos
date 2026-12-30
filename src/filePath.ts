export interface FileLabel {
  /** Nombre sin extensión. */
  stem: string;
  /** Extensión con el punto, o vacía. */
  extension: string;
  /** Carpeta desde el proyecto; vacía si el archivo está en la principal. */
  folder: string;
  /** Está en el mismo repositorio, pero en otra carpeta. */
  outside: boolean;
}

/** Separa la ruta que da git, que empieza en el repositorio y no en el proyecto. */
export function describePath(path: string, root: string, project: string): FileLabel {
  const inside = projectFolder(root, project);
  const outside = inside !== "" && !path.startsWith(`${inside}/`);
  const relative = outside || inside === "" ? path : path.slice(inside.length + 1);

  // git termina en `/` la ruta de un repositorio que está dentro de otro.
  const slash = relative.replace(/\/$/, "").lastIndexOf("/");
  const name = relative.slice(slash + 1);
  const dot = name.lastIndexOf(".");
  // En `.gitignore` el punto inicial es parte del nombre.
  const split = dot > 0 ? dot : name.length;
  return {
    stem: name.slice(0, split),
    extension: name.slice(split),
    folder: relative.slice(0, Math.max(slash, 0)),
    outside,
  };
}

/** Carpeta del proyecto dentro del repositorio: `""` si son la misma. */
function projectFolder(root: string, project: string): string {
  // Windows y git escriben la misma ruta con barras y mayúsculas distintas.
  const clean = (p: string) => p.replaceAll("\\", "/").replace(/\/$/, "");
  const [from, to] = [clean(root), clean(project)];
  return to.toLowerCase().startsWith(`${from.toLowerCase()}/`) ? to.slice(from.length + 1) : "";
}
