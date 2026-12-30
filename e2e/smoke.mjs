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
// Proyectos de Unity y Unreal sin git.
write("carreras/ProjectSettings/ProjectVersion.txt", "m_EditorVersion: 6000.0.0f1\n");
write("carreras/Assets/escena.unity", "x");
write("carreras/Library/cache", Buffer.alloc(6 * MB));
write("mundo/Mundo.uproject", "{}");
write("mundo/Intermediate/cache", Buffer.alloc(4 * MB));

const project = (name, kind) => ({ path: path.join(temp, name), name, kind });
fs.mkdirSync(path.dirname(dataFile), { recursive: true });
fs.writeFileSync(
  dataFile,
  JSON.stringify({
    language: "es",
    projects: [project("carreras", "unity"), project("mundo", "unreal"), project("tienda", "web")],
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
const click = (text) =>
  until(`clic en «${text}»`, () =>
    window.script(
      `const b = [...document.querySelectorAll("button")].find((b) => b.innerText.includes(arguments[0]));
       b?.click();
       return Boolean(b);`,
      text,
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
  await shows("2 sin commit · 1 sin subir");
  await shows("sin git");
  await click("tienda");
  await shows("Modificado");
  await click("index.html");
  await shows("+<h1>Tienda</h1>");
  await shot("cambios");
  await click("Consultar servidor");
  await shows("Última consulta:");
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
