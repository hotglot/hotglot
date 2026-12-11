# Notes for AI coding agents

Hotglot translates the text selected in any program with a hotkey. Tauri 2: the backend is Rust in
`src-tauri/`, the page is React 19 + TypeScript in `src/` and serves both windows (`main` and `popup`). The
README's "Project layout" lists the files.

## Commands

- `npm run check`: run it before calling a change done; CI runs the same on three systems.
- `npm run fmt`: format TypeScript, CSS, JSON, Markdown and Rust.
- `npm run tauri dev`: the app with hot reload. `npm run dev`: the page alone in a browser, with fake
  translations.
- `cargo test --manifest-path src-tauri/Cargo.toml`: the Rust tests alone.

## Rules

- **Interface text** is never written in components. Add the key to `src/i18n/en.ts` and to every other
  language file (`uk`, `ru`, `de`, `es`, `fr`, `pt`) with a real translation; keep the `{placeholders}`.
  The tray menu's strings are in `src-tauri/src/i18n.rs`.
- **A setting** goes in three places: `Settings` and its `Default` in `src-tauri/src/settings.rs`,
  `src/lib/types.ts`, and `DEFAULT_SETTINGS` in `src/lib/api.ts`.
- **A Tauri command:** write it in `commands.rs` (or its module), register it in `invoke_handler` in
  `lib.rs`, and wrap it in `src/lib/api.ts`. The page never calls `invoke` directly.
- **Network requests** go through the backend (ureq); the page's CSP blocks its own.
- **API keys** stay in the backend and the system keychain: never send them to the page or write them to logs.
- **Tests** never call paid APIs: test the AI services against a local stub server.
- A change users will notice gets a line under "Unreleased" in `CHANGELOG.md`.
- Comments say why, not what.
