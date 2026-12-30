import { expect, test } from "vitest";
import { describePath } from "./filePath";

const label = (path: string, root = "/dev/juego", project = "/dev/juego") => {
  const { stem, extension, folder, outside } = describePath(path, root, project);
  return [stem, extension, folder, outside];
};

test("separa nombre, extensión y carpeta", () => {
  expect(label("Assets/Scripts/Jugador.cs")).toEqual(["Jugador", ".cs", "Assets/Scripts", false]);
  expect(label("Assets/Jugador.cs.meta")).toEqual(["Jugador.cs", ".meta", "Assets", false]);
  expect(label("README.md")).toEqual(["README", ".md", "", false]);
  expect(label(".gitignore")).toEqual([".gitignore", "", "", false]);
  expect(label("Plugins/v1.2/LICENSE")).toEqual(["LICENSE", "", "Plugins/v1.2", false]);
  expect(label("Plugins/otro/")).toEqual(["otro/", "", "Plugins", false]);
});

test("acorta la ruta cuando el proyecto está dentro del repositorio", () => {
  const web = (path: string) => label(path, "C:/dev/mono", "c:\\dev\\mono\\apps\\web");
  expect(web("apps/web/src/App.tsx")).toEqual(["App", ".tsx", "src", false]);
  expect(web("apps/web2/src/App.tsx")).toEqual(["App", ".tsx", "apps/web2/src", true]);
  expect(web("README.md")).toEqual(["README", ".md", "", true]);
});
