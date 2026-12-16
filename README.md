# StashMango

English | [Español](README.es.md)

Desktop git client. The graph takes center stage; everything else responds to your selection.

Licensed under [MIT](LICENSE). Copyright (c) 2026 eduartedev.

StashMango uses the system `git`. If none is found, the Windows build can ship a portable MinGit. That program belongs to Git and is distributed under GPL-2; StashMango does not link it. The binary is not in this repository.

## Features

- Commit graph with branch, tag and worktree overlays
- Stage/unstage files and apply partial patches
- Diffs with syntax highlighting (CodeMirror) and image previews
- Commit templates and co-authors
- Branches, tags, merge and rebase with conflict detection
- Stash list, apply, pop and drop
- Worktrees
- GitFlow support (built-in or via git-flow CLI)
- Pull requests on GitHub, GitLab and Bitbucket; tokens stored in the OS keychain
- Working tree file watcher
- Multiple git identity profiles

## Development

Requires Node 22, stable Rust and Git.

```sh
npm install
npm run tauri dev
```

Core tests:

```sh
cargo test --manifest-path src-tauri/Cargo.toml
```

## Build

```sh
npm run tauri build
```

Produces MSI and NSIS installers under `src-tauri/target/release/bundle/`.
