# AGENTS.es.md

[English](AGENTS.md) | Español

StashMango es un cliente Git de escritorio. El grafo ocupa el centro; el resto responde a la selección actual. Documentación humana: [README.es.md](README.es.md). Reglas vinculantes: [docs/constitution.md](docs/constitution.md).

## Requisitos

Node 22, Rust estable y Git del sistema. La app ejecuta el `git` del sistema. Una build de Windows puede llevar MinGit portable (GPL-2, programa de Git, sin enlazarlo). Ese binario no está en este repositorio.

## Comandos

```sh
npm install
npm run tauri dev
npm test
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build
```

Los instaladores quedan en `src-tauri/target/release/bundle/`. CI ejecuta `npm test` y `cargo test` en Windows, macOS y Linux.

## Mapa

- `src/`: interfaz Svelte. Pinta el estado y llama comandos Tauri vía `src/lib/api.js`.
- `src-tauri/src/`: núcleo Rust (Git, disco, red, secretos).
- `src-tauri/tests/ops.rs`: tests del núcleo.
- `src/lib/*.test.js`: tests de helpers.

## Constitución (resumen)

1. Stack: Tauri 2, Svelte 5, Rust estable y Git del sistema. Sin framework, base de datos ni runtime extra.
2. Primero la spec. Si spec y código discrepan, se corrige el código.
3. Git, disco, red y secretos viven en Rust. Svelte no ejecuta Git ni persiste datos.
4. Cada regla de negocio tiene un test automático. Un arreglo de bug entra con un test que fallaba antes del arreglo.
5. El estado Git vive en el repositorio. Preferencias y metadatos de la app van en JSON en el directorio de datos de la app. Los tokens viven solo en el llavero del sistema.
6. Identificadores, archivos y commits en inglés. Mensajes al usuario en español.
