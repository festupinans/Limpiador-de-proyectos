// Abre la aplicación compilada y comprueba que mide proyectos y lee git.
// Uso: node e2e/smoke.mjs <ejecutable> [carpeta para las capturas]
// Necesita tauri-driver y, en Windows, EDGEWEBDRIVER con la carpeta de un
// msedgedriver de la misma versión que WebView2: si no coinciden, la sesión no abre.
import { execFileSync, spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const windows = process.platform === "win32";
const application = path.resolve(process.argv[2]);
const shots = path.resolve(process.argv[3] ?? "e2e-capturas");
const DRIVER = "http://127.0.0.1:4444";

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

const driverArgs = windows
  ? ["--native-driver", path.join(process.env.EDGEWEBDRIVER, "msedgedriver.exe")]
  : [];
const driver = spawn("tauri-driver", driverArgs, { stdio: "inherit" });
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

let session;
async function call(method, route, body, timeout = 20_000) {
  const response = await fetch(DRIVER + route, {
    method,
    body: body && JSON.stringify(body),
    // Sin límite, un controlador que no responde dejaría la prueba colgada.
    signal: AbortSignal.timeout(timeout),
  });
  const { value } = await response.json();
  if (value?.error) throw new Error(`${value.error}: ${value.message}`);
  return value;
}
const script = (code, ...args) =>
  call("POST", `/session/${session}/execute/sync`, { script: code, args });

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
  const text = session && (await script("return document.body.innerText").catch(String));
  throw new Error(`No se cumplió: ${label}\n${last ?? ""}\nPantalla:\n${text}`);
}
const shows = (text) =>
  until(`se ve «${text}»`, () =>
    script("return document.body.innerText.includes(arguments[0])", text),
  );
const click = (text) =>
  until(`clic en «${text}»`, () =>
    script(
      `const b = [...document.querySelectorAll("button")].find((b) => b.innerText.includes(arguments[0]));
       b?.click();
       return Boolean(b);`,
      text,
    ),
  );
async function shot(name) {
  fs.mkdirSync(shots, { recursive: true });
  const image = await call("GET", `/session/${session}/screenshot`);
  fs.writeFileSync(path.join(shots, `${name}.png`), Buffer.from(image, "base64"));
}

try {
  await until("tauri-driver responde", async () => (await call("GET", "/status")) !== undefined);
  const opened = await call(
    "POST",
    "/session",
    { capabilities: { alwaysMatch: { "tauri:options": { application } } } },
    60_000,
  );
  session = opened.sessionId;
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
  console.log("Todo correcto");
} catch (e) {
  console.error(e);
  process.exitCode = 1;
} finally {
  if (session) await call("DELETE", `/session/${session}`).catch(() => {});
  if (windows) {
    // Cierra también msedgedriver y la aplicación, que dependen de tauri-driver.
    spawnSync("taskkill", ["/PID", String(driver.pid), "/T", "/F"]);
  } else {
    driver.kill();
  }
  fs.rmSync(dataFile, { force: true });
  fs.rmSync(temp, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
process.exit();
