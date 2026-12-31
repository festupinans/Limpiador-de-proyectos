# Limpiador de proyectos

Aplicación de escritorio para Windows y Linux que reúne tus proyectos de Unity, Unreal y web, muestra su estado de git y libera espacio borrando solo archivos que se pueden regenerar.

## Estado

Las cinco etapas del plan están programadas. La aplicación permite:

- Agregar proyectos, buscarlos en una carpeta o clonarlos, reconocer su tipo y medir cuánto espacio se puede liberar.
- Ver la rama, los cambios sin commit, las diferencias, el historial y los commits sin subir o sin bajar.
- Borrar carpetas regenerables de uno o varios proyectos, a la papelera o de forma definitiva.
- Elegir por proyecto qué carpetas se marcan o se ignoran siempre.
- Limpiar las cachés que comparten todos los proyectos: npm, Yarn, pnpm, pip, Unity y Unreal.
- Limpiar cada semana o cada mes, solo las carpetas marcadas siempre y solo a la papelera.
- Avisar de los proyectos sin cambios en tres meses que ocupan más de 1 GB.
- Filtrar los proyectos y ordenarlos por nombre, espacio o última actividad.
- Avisar cuando hay una versión nueva. Para saberlo, consulta GitHub al abrir, sin enviar datos tuyos.
- Elegir idioma (español o inglés) y tema (claro, oscuro o el del sistema).
- Hacer commit de los archivos elegidos, subir, bajar y cambiar o crear ramas.
- Activar git en un proyecto, conectarlo con un servidor y abrir la página para crear un pull request.
- Unir ramas y resolver los conflictos archivo por archivo.
- Descartar los cambios de un archivo, con una copia en la papelera.
- Iniciar sesión con Google, de forma opcional. Solo se guardan el nombre y el correo.

El inicio de sesión solo aparece en los instaladores compilados con el secreto de cliente de Google.

Es una versión de prueba: úsala primero con copias de tus proyectos. Antes de publicarla falta:

- probarla con proyectos reales, con GitHub y GitLab, y con una cuenta de Google;
- firmar el instalador de Windows, que por ahora puede mostrar un aviso.

## Qué impide borrar una carpeta

La aplicación comprueba cada carpeta al medirla y otra vez justo antes de borrarla. La bloquea si:

- git guarda archivos de esa carpeta, o git no pudo comprobarla;
- contiene otro repositorio;
- es resultado de una compilación y contiene claves, bases de datos o archivos `.env`;
- no se pudo leer todo su contenido;
- Unity o Unreal están abiertos.

Si el proyecto no usa git, o la carpeta falta en `.gitignore`, aparece sin marcar para que la revises.

## Acciones de git

La aplicación usa el git instalado y las credenciales que ya tenga guardadas, así que sirve con GitHub, GitLab o cualquier servidor git. Nunca fuerza una subida. Si bajar cambios produce conflictos, deja el proyecto como estaba y ofrece resolverlos en la aplicación o en tu editor.

## Desarrollo

Necesitas Node 22, Rust estable, git y los [requisitos de Tauri](https://v2.tauri.app/start/prerequisites) para tu sistema.

```sh
npm install
npm run tauri dev      # abre la aplicación
npm test               # pruebas de la interfaz
cd src-tauri && cargo test   # pruebas de Rust
npm run tauri build    # crea los instaladores
```

En Arch y CachyOS, `makepkg -si` dentro de `packaging/arch` compila e instala la aplicación.

Para ofrecer el inicio de sesión, define `GOOGLE_CLIENT_SECRET` al compilar, con el secreto del [cliente de escritorio de Google](https://developers.google.com/identity/protocols/oauth2/native-app). GitHub Actions lo toma del secreto del repositorio con ese nombre.

## Publicar una versión

1. Cambia el número en `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` y `packaging/arch/PKGBUILD`.
2. Crea y sube la etiqueta: `git tag v0.2.0 && git push origin v0.2.0`.

GitHub Actions prueba la aplicación, crea los instaladores y los publica en la página de versiones.

## Organización

| Archivo | Contenido |
| --- | --- |
| `src-tauri/src/detect.rs` | Reconoce el tipo de proyecto y busca proyectos |
| `src-tauri/src/rules.rs` | Carpetas regenerables de cada tipo |
| `src-tauri/src/measure.rs` | Mide carpetas sin seguir enlaces |
| `src-tauri/src/git.rs` | Lee el estado de los repositorios |
| `src-tauri/src/actions.rs` | Commit, descartar, subir, bajar y ramas |
| `src-tauri/src/merge.rs` | Unir ramas y resolver conflictos |
| `src-tauri/src/remote.rs` | Activar git, clonar, conectar y pull requests |
| `src-tauri/src/login.rs` | Inicio de sesión con Google |
| `src-tauri/src/safety.rs` | Decide si una carpeta se puede borrar |
| `src-tauri/src/clean.rs` | Comprueba de nuevo y borra |
| `src-tauri/src/caches.rs` | Cachés compartidas por todos los proyectos |
| `src-tauri/src/schedule.rs` | Cuándo toca la limpieza automática y qué incluye |
| `src-tauri/src/update.rs` | Avisa de versiones nuevas |
| `src-tauri/src/trash.rs` | Papelera de Windows y Linux |
| `src-tauri/src/store.rs` | Guarda la lista, los ajustes y el registro de limpieza |
| `packaging/arch/` | Paquete para Arch y CachyOS |
| `src/` | Interfaz en React |
| `design/icono.svg` | Icono; `npx tauri icon` crea los demás tamaños a partir de un PNG |
| `src/i18n.ts` | Textos en español e inglés |
| `e2e/smoke.mjs` | Prueba la aplicación compilada en Windows y Linux |
