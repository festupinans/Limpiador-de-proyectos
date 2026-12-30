// Dos formas de controlar la ventana, con las mismas funciones:
// `script` ejecuta código en la página, `screenshot` devuelve un PNG en base64.
import { spawn, spawnSync } from "node:child_process";

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** Repite hasta que `attempt` devuelva algo o se acabe el tiempo. */
async function retry(attempt, ms) {
  const deadline = Date.now() + ms;
  let last;
  while (Date.now() < deadline) {
    try {
      const value = await attempt();
      if (value !== undefined) return value;
    } catch (e) {
      last = e;
    }
    await sleep(200);
  }
  throw new Error(`Sin respuesta en ${ms} ms`, { cause: last });
}

export async function openWithDriver(application) {
  const driver = spawn("tauri-driver", [], { stdio: "inherit" });
  const call = async (method, route, body, timeout = 20_000) => {
    const response = await fetch(`http://127.0.0.1:4444${route}`, {
      method,
      body: body && JSON.stringify(body),
      signal: AbortSignal.timeout(timeout),
    });
    const { value } = await response.json();
    if (value?.error) throw new Error(`${value.error}: ${value.message}`);
    return value;
  };
  try {
    await retry(() => call("GET", "/status"), 20_000);
    const { sessionId } = await call(
      "POST",
      "/session",
      { capabilities: { alwaysMatch: { "tauri:options": { application } } } },
      60_000,
    );
    const session = `/session/${sessionId}`;
    return {
      script: (code, ...args) => call("POST", `${session}/execute/sync`, { script: code, args }),
      screenshot: () => call("GET", `${session}/screenshot`),
      close: async () => {
        await call("DELETE", session).catch(() => {});
        driver.kill();
      },
    };
  } catch (e) {
    driver.kill();
    throw e;
  }
}

export async function openWithWebView2(application) {
  const port = 9222;
  const app = spawn(application, [], {
    stdio: "inherit",
    env: {
      ...process.env,
      // WebView2 ignora esta variable si se ejecuta como administrador (ver ci.yml).
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
    },
  });
  app.on("exit", (code) => console.log(`La aplicación terminó con código ${code}`));
  const kill = () => spawnSync("taskkill", ["/PID", String(app.pid), "/T", "/F"]);
  try {
    return { ...(await connect(port)), close: async () => kill() };
  } catch (e) {
    // Muestra si la aplicación sigue viva y qué título tiene su ventana.
    const list = spawnSync("tasklist", ["/V", "/FO", "LIST", "/FI", `PID eq ${app.pid}`]);
    console.log(String(list.stdout));
    kill();
    throw e;
  }
}

/** Se conecta a un Chromium o WebView2 que ya tiene abierto el puerto. */
export async function connect(port) {
  const url = await retry(async () => {
    const response = await fetch(`http://127.0.0.1:${port}/json/list`, {
      signal: AbortSignal.timeout(5000),
    });
    const pages = await response.json();
    return pages.find((p) => p.type === "page")?.webSocketDebuggerUrl;
  }, 40_000);

  const socket = new WebSocket(url);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = () => reject(new Error("No se pudo abrir la conexión con WebView2"));
  });
  const pending = new Map();
  socket.onmessage = ({ data }) => {
    const { id, result, error } = JSON.parse(data);
    const request = pending.get(id);
    if (!request) return;
    pending.delete(id);
    clearTimeout(request.timer);
    if (error) request.reject(new Error(error.message));
    else request.resolve(result);
  };
  let last = 0;
  const send = (method, params) =>
    new Promise((resolve, reject) => {
      const id = ++last;
      const timer = setTimeout(() => {
        pending.delete(id);
        reject(new Error(`${method} no respondió`));
      }, 20_000);
      pending.set(id, { resolve, reject, timer });
      socket.send(JSON.stringify({ id, method, params }));
    });

  return {
    script: async (code, ...args) => {
      const { result, exceptionDetails } = await send("Runtime.evaluate", {
        expression: `(function () { ${code} }).apply(null, ${JSON.stringify(args)})`,
        returnByValue: true,
      });
      if (exceptionDetails) throw new Error(exceptionDetails.exception?.description);
      return result.value;
    },
    screenshot: async () => (await send("Page.captureScreenshot", { format: "png" })).data,
  };
}
