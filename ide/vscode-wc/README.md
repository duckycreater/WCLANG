# WCLANG VS Code Extension

Professional syntax highlighting and tooling for **WCLANG 2.0**.

## Features

- **Syntax Highlighting**: Full colorization for WCLANG 2.0 syntax including:
    - AI: `tensor`, `@` (matmul)
    - Web: `server`, `route`
    - Core: `|>` (pipe), `func`, `class`
- **Snippets** (Coming soon)
- **Language Server** (Coming soon)

## Installation

1.  Open this folder in VS Code.
2.  Press `F5` to launch a new Extension Development Host window.
3.  Open any `.wc` file (e.g. `examples/demo_v2.wc`) to see highlighting in action.

## Manual Install

1.  Install `vsce`: `npm install -g @vscode/vsce`
2.  Package extension: `vsce package`
3.  Install: `code --install-extension wc-language-0.0.1.vsix`