// Abre la aplicación compilada y comprueba que mide proyectos, lee git
// y borra solo lo que debe. Deja una carpeta `node_modules` en la papelera.
// Uso: node e2e/smoke.mjs <ejecutable> [carpeta para las capturas]
// En Linux controla la ventana con tauri-driver. En Windows se conecta
// directamente a WebView2 por su puerto de depuración.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { openWithDriver, openWithWebView2 } from "./ventana.mjs";

const windows = process.platform === "win32";
const application = path.resolve(process.argv[2]);
const shots = path.resolve(process.argv[3] ?? "e2e-capturas");

const dataRoot = windows
  ? process.env.APPDATA
  : (process.env.XDG_DATA_HOME ?? path.join(os.homedir(), ".local/share"));
const dataFile = path.join(dataRoot, "com.festupinans.limpiador", "projects.json");
if (fs.existsSync(dataFile)) {
  console.error(`Ya hay datos en ${dataFile}. Esta prueba no los reemplaza.`);
  process.exit(1);
}

const temp = fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), "limpiador-")));
const write = (relative, content) => {
  const file = path.join(temp, relative);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, content);
};
const git = (dir, ...args) =>
  execFileSync(
    "git",
    ["-c", "user.name=Prueba", "-c", "user.email=prueba@example.com", ...args],
    { cwd: path.join(temp, dir), stdio: "pipe" },
  );
const MB = 1024 * 1024;

// Un proyecto web con un commit sin subir y dos cambios sin commit.
fs.mkdirSync(path.join(temp, "servidor"));
git("servidor", "init", "-q", "--bare", "-b", "main");
git(".", "clone", "-q", path.join(temp, "servidor"), "tienda");
write("tienda/package.json", "{}\n");
write("tienda/package-lock.json", "{}\n");
write("tienda/.gitignore", "node_modules\n");
write("tienda/dist/publicado.js", "guardado en git\n");
write("tienda/node_modules/lib/index.js", Buffer.alloc(3 * MB));
git("tienda", "checkout", "-q", "-B", "main");
git("tienda", "add", "-A");
git("tienda", "commit", "-q", "-m", "Primer commit");
git("tienda", "push", "-q", "-u", "origin", "main");
write("tienda/index.html", "<h1>Hola</h1>\n");
git("tienda", "add", "-A");
git("tienda", "commit", "-q", "-m", "Agregar portada");
write("tienda/index.html", "<h1>Tienda</h1>\n");
write("tienda/notas.txt", "pendiente\n");
write("tienda/Enemigo.cs", "class Enemigo {}\n");
write("tienda/Enemigo.cs.meta", "guid: 1\n");
// La aplicación usa la identidad del repositorio, y la máquina puede no tener.
git("tienda", "config", "user.name", "Prueba");
git("tienda", "config", "user.email", "prueba@example.com");
git("tienda", "config", "commit.gpgsign", "false");
// Proyectos de Unity y Unreal sin git.
write("carreras/ProjectSettings/ProjectVersion.txt", "m_EditorVersion: 6000.0.0f1\n");
write("carreras/Assets/escena.unity", "x");
write("carreras/Library/cache", Buffer.alloc(6 * MB));
write("carreras/Temp/cache", Buffer.alloc(2 * MB));
write("mundo/Mundo.uproject", "{}");
write("mundo/Intermediate/cache", Buffer.alloc(4 * MB));

// Una carpeta marcada siempre, para la limpieza automática que toca al abrir.
write("viejo/package.json", "{}\n");
write("viejo/node_modules/a.js", Buffer.alloc(MB));
write("viejo/dist/a.js", "sin regla\n");

const project = (name, kind) => ({ path: path.join(temp, name), name, kind });
fs.mkdirSync(path.dirname(dataFile), { recursive: true });
fs.writeFileSync(
  dataFile,
  JSON.stringify({
    language: "es",
    projects: [project("carreras", "unity"), project("mundo", "unreal"), project("tienda", "web"), { ...project("viejo", "web"), rules: { node_modules: "always" } }],
    auto_clean: "weekly",
    last_auto_clean: 0,
  }),
);

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
let window;

async function until(label, check) {
  let last;
  const deadline = Date.now() + 20_000;
  while (Date.now() < deadline) {
    try {
      if (await check()) {
        console.log(`ok  ${label}`);
        return;
      }
    } catch (e) {
      last = e;
    }
    await sleep(200);
  }
  const text = await window.script("return document.body.innerText").catch(String);
  throw new Error(`No se cumplió: ${label}\n${last ?? ""}\nPantalla:\n${text}`);
}
const shows = (text) =>
  until(`se ve «${text}»`, () =>
    window.script("return document.body.innerText.includes(arguments[0])", text),
  );
const click = (text, exact = false) =>
  until(`clic en «${text}»`, () =>
    window.script(
      `const b = [...document.querySelectorAll("button")].find((b) => !b.disabled && (arguments[1] ? b.textContent === arguments[0] : b.textContent.includes(arguments[0])));
       b?.click();
       return Boolean(b);`,
      text,
      exact,
    ),
  );
const check = (label) =>
  until(`marcar «${label}»`, () =>
    window.script(
      `const l = [...document.querySelectorAll("label")].find((l) => l.innerText.includes(arguments[0]));
       const input = l?.querySelector("input");
       if (!input || input.disabled) return false;
       if (!input.checked) input.click();
       return true;`,
      label,
    ),
  );
/** Cambia un campo como si el usuario escribiera o eligiera en él. */
const fill = (selector, value) =>
  until(`escribir «${value}»`, () =>
    window.script(
      `const field = document.querySelector(arguments[0]);
       if (!field || field.disabled) return false;
       Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value").set.call(field, arguments[1]);
       field.dispatchEvent(new Event(field.tagName === "SELECT" ? "change" : "input", { bubbles: true }));
       return field.value === arguments[1] || field.tagName === "SELECT";`,
      selector,
      value,
    ),
  );
const gitText = (dir, ...args) => String(git(dir, ...args)).trim();
const exists = (relative) => fs.existsSync(path.join(temp, relative));
function expect(label, value) {
  if (!value) throw new Error(`No se cumplió: ${label}`);
  console.log(`ok  ${label}`);
}
/** Nombres de lo que hay en la papelera del sistema. */
function trashed() {
  if (!windows) return fs.readdirSync(path.join(dataRoot, "Trash", "files"));
  const command =
    "(New-Object -ComObject Shell.Application).Namespace(10).Items() | % { $_.ExtendedProperty('System.Recycle.DeletedFrom') + '\\' + $_.Name }";
  return String(execFileSync("powershell", ["-NoProfile", "-Command", command])).split(/\r?\n/);
}
async function shot(name) {
  fs.mkdirSync(shots, { recursive: true });
  const image = await window.screenshot();
  fs.writeFileSync(path.join(shots, `${name}.png`), Buffer.from(image, "base64"));
}

try {
  window = await (windows ? openWithWebView2 : openWithDriver)(application);
  console.log("ok  la aplicación abre");
  await shows("La limpieza automática envió a la papelera 1 MB");
  expect("la limpieza automática borra lo marcado siempre", !exists("viejo/node_modules"));
  expect("y no toca lo demás", exists("viejo/dist/a.js"));
  await click("Cerrar");
  await shows("4 sin commit · 1 sin subir");
  await shows("sin git");
  await click("tienda");
  await shows("Modificado");
  await click("index.html");
  await shows("+<h1>Tienda</h1>");
  await shot("cambios");
  await click("Consultar servidor");
  await shows("Última consulta:");

  // Un archivo de Unity y su .meta van juntos; al descartarlos queda una copia.
  await shows("+ .meta");
  await click("Enemigo.cs");
  await shot("descartar");
  await click("Descartar cambios…");
  await shows("¿Descartar estos cambios?");
  expect("nada se descarta antes de confirmar", exists("tienda/Enemigo.cs"));
  await click("Descartar", true);
  await shows("2 sin commit · 1 sin subir");
  expect("los dos archivos ya no están", !exists("tienda/Enemigo.cs") && !exists("tienda/Enemigo.cs.meta"));
  expect(
    "los dos están en la papelera",
    trashed().filter((name) => name.includes("Enemigo.cs")).length === 2,
  );

  // Commit de un solo archivo, subirlo y crear una rama.
  await window.script(`document.querySelector('[aria-label="notas.txt"]').click()`);
  await fill('[aria-label="Título del commit"]', "Cambiar portada");
  await shows("Hacer commit (1 archivo)");
  await shot("commit");
  await click("Hacer commit");
  await shows("1 sin commit · 2 sin subir");
  expect(
    "el commit lleva solo el archivo elegido",
    gitText("tienda", "show", "--format=%s", "--name-only").split(/\s*\n\s*/).join() ===
      "Cambiar portada,index.html",
  );
  await click("Subir (2)");
  await shows("Subir (0)");
  expect(
    "el servidor recibió el commit",
    gitText("servidor", "log", "-1", "--format=%s", "main") === "Cambiar portada",
  );
  await fill(".git-bar select", "new:");
  await fill('[aria-label="Nombre de la nueva rama"]', "ofertas");
  await click("Crear");
  await shows("Esta rama no se ha subido al servidor");
  await click("Subir esta rama");
  await shows("Subir (0)");
  await fill(".git-bar select", "local:main");
  await until("vuelve a main", () => gitText("tienda", "branch", "--show-current") === "main");

  // Alguien más sube un commit: se consulta y se baja.
  git(".", "clone", "-q", path.join(temp, "servidor"), "otra-copia");
  write("otra-copia/precios.txt", "10\n");
  git("otra-copia", "add", "-A");
  git("otra-copia", "commit", "-q", "-m", "Agregar precios");
  git("otra-copia", "push", "-q");
  await click("Consultar servidor");
  await shows("Bajar (1)");
  await shot("bajar");
  await click("Bajar (1)");
  await shows("Bajar (0)");
  expect("bajó el archivo nuevo", exists("tienda/precios.txt"));

  // Un commit propio y otro ajeno chocan: se resuelve desde la aplicación.
  write("otra-copia/precios.txt", "20\n");
  git("otra-copia", "commit", "-qam", "Subir precios");
  git("otra-copia", "push", "-q");
  write("tienda/precios.txt", "30\n");
  git("tienda", "commit", "-qam", "Otros precios");
  await click("Consultar servidor");
  await click("Bajar (1)");
  await shows("No se cambió nada.");
  await click("Resolver aquí");
  await shows("combinación de ramas sin terminar");
  await click("precios.txt");
  await shows("<<<<<<<");
  await shot("conflicto");
  await click("Usar la otra");
  await shows("Ya no quedan conflictos");
  await click("Terminar la combinación");
  await until("termina la combinación", () => gitText("tienda", "log", "-1", "--format=%P").includes(" "));
  expect("conserva la versión elegida", fs.readFileSync(path.join(temp, "tienda/precios.txt"), "utf8").trim() === "20");
  await fill('[aria-label="Unir a esta rama"]', "ofertas");
  await shows("Subir (2)");

  await click("Historial");
  await shows("Agregar portada");
  await click("Agregar portada");
  await shows("+<h1>Hola</h1>");
  await shot("historial");
  await click("Limpieza");
  await shows("node_modules");
  await shows("3 MB");
  await click("carreras");
  await click("Limpieza");
  await shows("6 MB");
  await shows("Al abrir Unity");
  await shot("limpieza");
  await click("mundo");
  await click("Limpieza");
  await shows("Intermediate");

  // Un proyecto, a la papelera. `dist` está en git y no se puede marcar.
  await click("tienda");
  await click("Limpieza");
  await shows("git guarda archivos de esta carpeta");
  await click("Revisar y borrar");
  await shows("¿Borrar estas carpetas?");
  await shot("confirmar");
  expect("nada se borra antes de confirmar", exists("tienda/node_modules/lib/index.js"));
  await click("Enviar a la papelera (");
  await shows("3 MB en la papelera");
  await shot("resultado");
  expect("node_modules ya no está", !exists("tienda/node_modules"));
  expect("dist sigue en su sitio", exists("tienda/dist/publicado.js"));
  expect(
    "node_modules está en la papelera",
    trashed().some((name) => name.includes("node_modules")),
  );
  await click("Cerrar");
  await shows("Registro de limpieza (1)");

  // Varios proyectos, de forma definitiva. Sin git, nada viene marcado.
  await click("Limpiar varios");
  await shows("0 B seleccionados");
  await check("Library");
  await check("Intermediate");
  await shot("varios");
  await click("Revisar y borrar");
  await check("Borrar definitivamente");
  await click("Borrar definitivamente (");
  await shows("10 MB liberados");
  expect("Library ya no está", !exists("carreras/Library"));
  expect("Intermediate ya no está", !exists("mundo/Intermediate"));
  expect("los recursos siguen", exists("carreras/Assets/escena.unity"));
  await click("Cerrar");

  // Reglas: una carpeta ignorada no se puede marcar y no suma espacio.
  await click("carreras");
  await click("Limpieza");
  await shows("Temp");
  await fill('[aria-label="Qué hacer siempre con Temp"]', "never");
  await shows("La ignoras siempre");
  await shows("0 B seleccionados");
  await shot("reglas");
  await fill('[aria-label="Qué hacer siempre con Temp"]', "always");
  await shows("2 MB seleccionados");

  // Activar git en un proyecto que no lo usaba y conectarlo.
  await click("mundo");
  await click("Activar git");
  await shows("Este repositorio no tiene remoto");
  expect(".gitignore excluye lo regenerable", fs.readFileSync(path.join(temp, "mundo/.gitignore"), "utf8").includes("/Intermediate/"));
  await fill('[aria-label="Dirección del repositorio en GitHub o GitLab"]', "https://github.com/ejemplo/mundo.git");
  await click("Conectar", true);
  await shows("Subir esta rama");
  await shot("conectar");
  await click("Cachés", true);
  await shows("Cachés del equipo");
  await until("mide las cachés", () => window.script(`return !document.body.innerText.includes("Midiendo")`));
  await shot("caches");
  await click("Clonar", true);
  await shows("Clonar un repositorio");
  await shot("clonar");
  await click("Cancelar", true);

  // Lista: filtrar y ordenar.
  const listed = () =>
    window.script(
      `return [...document.querySelectorAll(".project strong")].map((e) => e.textContent).join()`,
    );
  await fill('[aria-label="Filtrar proyectos"]', "unreal");
  await until("solo queda mundo", async () => (await listed()) === "mundo");
  await fill('[aria-label="Filtrar proyectos"]', "");
  await fill(".list-tools select", "activity");
  await shows("Actividad:");
  await until("todos vuelven", async () => (await listed()).split(",").length === 4);
  await shot("lista");

  // Ajustes: borrado definitivo, tema oscuro e inglés.
  await window.script(`document.querySelector('[aria-label="Ajustes"]').click()`);
  await fill(".settings label:nth-of-type(3) select", "delete");
  await fill(".settings label:nth-of-type(2) select", "dark");
  await fill(".settings label:nth-of-type(1) select", "en");
  await shows("Settings");
  if (process.env.GOOGLE_CLIENT_SECRET) await shows("Sign in with Google");
  await shot("ajustes");
  await click("Close");
  await click("tienda");
  await shows("Changes");
  await shot("oscuro-ingles");
  const saved = JSON.parse(fs.readFileSync(dataFile, "utf8"));
  expect("los ajustes se guardan", saved.theme === "dark" && saved.language === "en" && saved.permanent && saved.sort === "activity");
  expect("las reglas se guardan", saved.projects[0].rules.Temp === "always");
  expect("el proyecto de Unreal sigue", exists("mundo/Mundo.uproject"));
  console.log("Todo correcto");
} catch (e) {
  console.error(e);
  process.exitCode = 1;
} finally {
  await window?.close();
  fs.rmSync(dataFile, { force: true });
  fs.rmSync(temp, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
process.exit();
