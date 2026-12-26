# AGENTS.md

English | [Español](AGENTS.es.md)

StashMango is a desktop Git client. The graph is the center; the rest follows the current selection. Human docs: [README.md](README.md). Binding rules: [docs/constitution.md](docs/constitution.md).

## Requirements

Node 22, stable Rust, and system Git. The app runs the system `git`. A Windows build may ship portable MinGit (GPL-2, Git's program, not linked). That binary is not in this repo.

## Commands

```sh
npm install
npm run tauri dev
npm test
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build
```

Installers land in `src-tauri/target/release/bundle/`. CI runs `npm test` and `cargo test` on Windows, macOS, and Linux.

## Layout

- `src/`: Svelte UI. It paints state and calls Tauri commands via `src/lib/api.js`.
- `src-tauri/src/`: Rust core (Git, disk, network, secrets).
- `src-tauri/tests/ops.rs`: core tests.
- `src/lib/*.test.js`: helper tests.

## Constitution (summary)

1. Stack: Tauri 2, Svelte 5, stable Rust, system Git. No extra framework, database, or runtime.
2. Spec first. If spec and code disagree, fix the code.
3. Git, disk, network, and secrets stay in Rust. Svelte does not run Git or persist data.
4. Every business rule has an automated test. A bug fix lands with a test that failed before the fix.
5. Git state lives in the repo. App prefs and metadata are JSON in the app data dir. Tokens live only in the OS keychain.
6. Identifiers, files, and commits in English. User-facing messages in Spanish.
