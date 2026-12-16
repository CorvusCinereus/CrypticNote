# AGENTS.md

Tauri v2 desktop app: Rust backend (`src-tauri/`) + Vue 3 / Vite frontend (`src/`). Package manager is Bun (`bun.lock`; `tauri.conf.json` calls `bun run ...`).

## Commands

- Full app dev: `bun run tauri dev` (runs Vite on fixed port 1420 + Rust). `bun run dev` only starts the browser frontend without Tauri APIs.
- Build: `bun run tauri build` (runs `bun run build` into `dist/` first). Frontend-only build: `bun run build`.
- Rust tests: `cargo test` from `src-tauri/` (single test: `cargo test <name>`). Tests live inline in `src-tauri/src/vault.rs`.
- No linter, formatter, typecheck, or frontend test tooling is configured; don't invent scripts.

## Architecture

- Frontend entry: `src/main.js` -> `src/App.vue`. `App.vue` switches pages via a hardcoded `page` ref: `0` Login, `1` Note, `2` Forget, `3` New. Login/Note/Forget are empty stubs; only New is implemented.
- Rust entry: `src-tauri/src/main.rs` -> `crypticnote_lib::run()` in `src-tauri/src/lib.rs`, which registers Tauri commands. New commands must be added to `invoke_handler!` in `lib.rs`.
- Frontend invokes Rust with `invoke('create_vault', { request: { ..., camelCase } })`; request/response structs use `#[serde(rename_all = "camelCase")]`.
- Window is frameless and transparent (`tauri.conf.json`: `decorations: false`, `transparent: true`). The custom titlebar is `src/Title.vue`; it relies on `data-tauri-drag-region="deep"` and window permissions in `src-tauri/capabilities/default.json`. Any new Tauri window/store/plugin API needs an added permission there.
- `src/useWindowState.js` keeps single-window state at module scope and guards with `isTauri()` so plain browser dev doesn't crash.
- UI copy, validation errors, and Rust error strings are Chinese; keep new user-facing strings consistent.

## Vault / crypto conventions (`src-tauri/src/vault.rs`)

- Vault file: `vault.json` in Tauri's `app_data_dir`. Writes go through `write_atomic_private` (temp file, `0600` on Unix, fsync, rename).
- Master password -> Argon2id KEK wraps a random AES-256-GCM data key (`AAD_DATA_KEY`); the master password is never stored. Security questions are stored as plaintext `prompt` (shown before unlock on the Forget screen); answers are normalized (`split_whitespace`, join, lowercase) then Argon2id-hashed per question with its own salt. `verify_security_answers` checks all 3 answers in constant time.
- Vault v2 also wraps the same data key with a recovery key derived from the 3 normalized answers joined by `\n` (own salt, `AAD_RECOVERY_KEY`, `recoveryKdf`/`recoveryWrapper`). `reset_vault` re-verifies the answers, unwraps the data key and re-wraps it with the new master password and new security questions, preserving encrypted notes. v1 files remain readable/unlockable; resetting a legacy v1 vault (no recovery wrapper) rebuilds a fresh empty vault from the new credentials. Frontend: `Forget.vue` emits `new_passwd(answers)` -> `App.vue` passes `:reset-answers` to `New.vue` (prop must be camelCase `resetAnswers`) -> `New.vue` calls `reset_vault` instead of `create_vault`.
- Validation is enforced in both `New.vue` and Rust: master password non-empty, exactly 3 non-empty security questions/answers <= 200 chars. Keep both sides in sync. Sensitive buffers use `zeroize`/`Zeroizing`.
