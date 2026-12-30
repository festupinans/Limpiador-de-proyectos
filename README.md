# Limpiador de proyectos

Aplicación de escritorio para Windows y Linux que reúne tus proyectos de Unity, Unreal y web, muestra su estado de git y libera espacio borrando solo archivos que se pueden regenerar.

## Estado

Las cinco etapas del plan están programadas. La aplicación permite:

- Agregar proyectos, reconocer su tipo y medir cuánto espacio se puede liberar.
- Ver la rama, los cambios sin commit, las diferencias, el historial y los commits sin subir o sin bajar.
- Borrar carpetas regenerables de uno o varios proyectos, a la papelera o de forma definitiva.
- Elegir por proyecto qué carpetas se marcan o se ignoran siempre.
- Filtrar los proyectos y ordenarlos por nombre, espacio o última actividad.
- Elegir idioma (español o inglés) y tema (claro, oscuro o el del sistema).
- Hacer commit de los archivos elegidos, subir, bajar y cambiar o crear ramas.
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

La aplicación usa el git instalado y las credenciales que ya tenga guardadas, así que sirve con GitHub, GitLab o cualquier servidor git. Nunca fuerza una subida. Si bajar cambios produce conflictos, deja el proyecto como estaba para que los resuelvas en tu editor.

## Desarrollo

Necesitas Node 22, Rust estable, git y los [requisitos de Tauri](https://v2.tauri.app/start/prerequisites) para tu sistema.

```sh
npm install
npm run tauri dev      # abre la aplicación
npm test               # pruebas de la interfaz
cd src-tauri && cargo test   # pruebas de Rust
npm run tauri build    # crea los instaladores
```

Para ofrecer el inicio de sesión, define `GOOGLE_CLIENT_SECRET` al compilar, con el secreto del [cliente de escritorio de Google](https://developers.google.com/identity/protocols/oauth2/native-app). GitHub Actions lo toma del secreto del repositorio con ese nombre.

## Organización

| Archivo | Contenido |
| --- | --- |
| `src-tauri/src/detect.rs` | Reconoce el tipo de proyecto y busca proyectos |
| `src-tauri/src/rules.rs` | Carpetas regenerables de cada tipo |
| `src-tauri/src/measure.rs` | Mide carpetas sin seguir enlaces |
| `src-tauri/src/git.rs` | Lee el estado de los repositorios |
| `src-tauri/src/actions.rs` | Commit, descartar, subir, bajar y ramas |
| `src-tauri/src/login.rs` | Inicio de sesión con Google |
| `src-tauri/src/safety.rs` | Decide si una carpeta se puede borrar |
| `src-tauri/src/clean.rs` | Comprueba de nuevo y borra |
| `src-tauri/src/trash.rs` | Papelera de Windows y Linux |
| `src-tauri/src/store.rs` | Guarda la lista, los ajustes y el registro de limpieza |
| `src/` | Interfaz en React |
| `design/icono.svg` | Icono; `npx tauri icon` crea los demás tamaños a partir de un PNG |
| `src/i18n.ts` | Textos en español e inglés |
| `e2e/smoke.mjs` | Prueba la aplicación compilada en Windows y Linux |
