# StashMango

[English](README.md) | Español

Cliente git de escritorio. El grafo ocupa el centro; el resto responde a lo que seleccionas.

Licencia [MIT](LICENSE). Copyright (c) 2026 eduartedev.

StashMango ejecuta el `git` del sistema. Si no hay ninguno, la build de Windows puede llevar un MinGit portable. Ese programa es de Git y se distribuye bajo GPL-2; StashMango no lo enlaza. El binario no está en este repositorio.

## Funcionalidades

- Grafo de commits con ramas, tags y worktrees
- Stage/unstage de archivos y aplicación de parches parciales
- Diffs con resaltado de sintaxis (CodeMirror) y vista previa de imágenes
- Plantillas de commit y co-autores
- Ramas, tags, merge y rebase con detección de conflictos
- Lista de stash, apply, pop y drop
- Worktrees
- Soporte GitFlow (propio o vía git-flow CLI)
- Pull requests en GitHub, GitLab y Bitbucket; tokens en el llavero del sistema
- Vigilancia del árbol de trabajo
- Perfiles de identidad git

## Desarrollo

Hace falta Node 22, Rust estable y Git.

```sh
npm install
npm run tauri dev
```

Las pruebas del núcleo:

```sh
cargo test --manifest-path src-tauri/Cargo.toml
```

## Build

```sh
npm run tauri build
```

Genera instaladores MSI y NSIS en `src-tauri/target/release/bundle/`.
