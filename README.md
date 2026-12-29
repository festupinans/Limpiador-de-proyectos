# Limpiador de proyectos

Aplicación de escritorio para Windows y Linux que reúne tus proyectos de Unity, Unreal y web, muestra su estado de git y libera espacio borrando solo archivos que se pueden regenerar.

## Estado

Etapa 2 de 5. La aplicación ya permite:

- Agregar proyectos, reconocer su tipo y medir cuánto espacio se podría liberar.
- Ver la rama, los cambios sin commit, las diferencias, el historial y los commits sin subir o sin bajar.

**Esta versión no borra ningún archivo ni hace commits.** Lo único que cambia en un repositorio es lo que git sabe del servidor, al pulsar «Consultar servidor».

El tamaño que se muestra es una estimación. Todavía no se comprueba si git rastrea archivos dentro de una carpeta regenerable; esa comprobación llega antes que el borrado.

## Desarrollo

Necesitas Node 22, Rust estable, git y los [requisitos de Tauri](https://v2.tauri.app/start/prerequisites) para tu sistema.

```sh
npm install
npm run tauri dev      # abre la aplicación
npm test               # pruebas de la interfaz
cd src-tauri && cargo test   # pruebas de Rust
npm run tauri build    # crea los instaladores
```

## Organización

| Archivo | Contenido |
| --- | --- |
| `src-tauri/src/detect.rs` | Reconoce el tipo de proyecto y busca proyectos |
| `src-tauri/src/rules.rs` | Carpetas regenerables de cada tipo |
| `src-tauri/src/measure.rs` | Mide carpetas sin seguir enlaces |
| `src-tauri/src/git.rs` | Lee el estado de los repositorios |
| `src-tauri/src/store.rs` | Guarda la lista y los ajustes |
| `src/` | Interfaz en React |
| `src/i18n.ts` | Textos en español e inglés |
| `e2e/smoke.mjs` | Prueba la aplicación compilada en Windows y Linux |
