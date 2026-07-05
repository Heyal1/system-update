# WinOps Agent

One-click Windows updates in a modern desktop dashboard — no more juggling the
Microsoft Store, PowerShell and Settings. WinOps Agent runs everything locally
and shows live progress in a liquid-glass dark UI.

## Features

- **Microsoft Store** — forces an update scan for all installed Store apps via
  the MDM WMI bridge (`MDM_EnterpriseModernAppManagement_AppManagement01 → UpdateScanMethod`)
- **Winget packages** — upgrades every outdated package
  (`winget upgrade --all --include-unknown --accept-package-agreements --accept-source-agreements`)
- **Windows Update** — lists recommended pending updates via the Windows Update
  COM API and kicks off an update scan
- **Update Everything** — runs all three sequentially with one click
- **Live activity view** — discovered apps, version changes, download percentages
  and phase animations, parsed in real time from the tool output
- **Raw terminal panel** — collapsible console with the full, colour-tagged
  output of every task

## Install

Grab the latest `.msi` or setup `.exe` from
[Releases](https://github.com/heyal1/system-update/releases) and run it.

> **Notes**
>
> - The app requests **administrator rights** on launch (UAC prompt) — the
>   Store scan and Windows Update require elevation.
> - Binaries are not code-signed, so Windows SmartScreen may warn on first
>   launch. Choose *More info → Run anyway*.

## Development

Prerequisites: [Bun](https://bun.sh), [Rust](https://rustup.rs) and the
[Tauri Windows toolchain](https://tauri.app/start/prerequisites/).

```sh
bun install
bun tauri dev     # run the desktop app
bun tauri build   # build .msi / .exe bundles
```

The frontend also runs standalone in a browser with a mocked event stream —
handy for UI work on any OS:

```sh
bun run dev       # http://localhost:1420
```

Rust unit tests (output parsers):

```sh
cd src-tauri && cargo test
```

## Tech stack

- [Tauri 2](https://tauri.app) — Rust backend, tiny native shell
- [React 19](https://react.dev) + TypeScript + [Vite](https://vitejs.dev)
- [Bun](https://bun.sh) — package manager & frontend runtime
- Rust spawns `powershell.exe` / `winget` and streams parsed, structured
  events to the UI over Tauri IPC channels

## Releasing

Bump `version` in `package.json`, `src-tauri/tauri.conf.json` and
`src-tauri/Cargo.toml`, then push a tag:

```sh
git tag v0.1.0 && git push origin v0.1.0
```

The `release` GitHub Action builds the Windows bundles and publishes them to
GitHub Releases automatically.

## License

MIT
