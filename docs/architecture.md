# RiftCode Architecture

RiftCode is a clean-room, pure-Rust desktop AI coding agent workbench organized into three crates.

## Crate Layout

```text
riftcode-core   -> Domain types, config, WAL SQLite store, OS keyring secrets,
                   unified diff engine, Git worktrees/checkpoints, sandboxed workspace tools
riftcode-agent  -> Incremental SSE parser, async streaming clients (OpenAI-compat,
                   Anthropic Messages, Google Gemini), multi-step tool loop, CLI harness runner
riftcode-app    -> Native iced 0.14 GUI (deep plum-obsidian dark & light themes),
                   60fps zero-idle-cost animation engine, Markdown subset renderer,
                   split view, animated diff inspector drawer, settings view, --check CLI
```

## Memory & CPU Strategy for 4 GB Laptops

- **No Chromium / Electron / WebView**: single native binary linked statically with bundled SQLite and pure-Rust `rustls` TLS.
- **Zero-idle animation loop**: `iced::time::every(16ms)` is only subscribed while `UiMotion` has an active width/opacity transition or an agent turn is streaming. When idle, CPU usage drops to `0.00%`.
- **Low-RAM SQLite tuning**: `PRAGMA cache_size = -512;` (512 KiB cap) and `PRAGMA mmap_size = 0;` keep database memory minimal on 4 GB laptops.
- **Software-first rendering with optional GPU**: `tiny-skia` avoids spawning a separate heavy GPU process on low-RAM machines and VMs; power users can opt into WebGPU/Vulkan/Metal/DX12 with `--features gpu`.
- **Release optimization**: `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = "symbols"`, `panic = "abort"`.

## Security & Approval Model

- **Path traversal protection**: `resolve_safe_path` rejects absolute paths, `..` escapes, and symlinks resolving outside the active workspace root.
- **Access modes**:
  - `Plan only`: blocks all mutating tools and shell commands outright.
  - `Ask first`: prompts with a live unified diff preview or formatted JSON args before edits and shell commands.
  - `Auto edit`: applies file edits automatically, asks before running shell commands.
  - `Full access`: executes edits and commands directly.
- **Automatic Git checkpoints**: creates a non-destructive `git stash create` ref before the first edit in a turn when inside a Git repository.
- **Credential safety**: API keys are stored only in the OS native credential store (`keyring` via pure-Rust Secret Service / `zbus` on Linux, Keychain on macOS, Credential Manager on Windows) or read from environment variables.

## Clean-Room Scope

RiftCode is an independent, unofficial open-source project inspired by public AI coding agent workflows. It does **not** contain proprietary code or assets from DeepAI Code or T3 Code, and does **not** interact with private/undocumented endpoints or bypass authentication or proof-of-client checks. Users connect their own API keys, local Ollama servers, custom OpenAI-compatible endpoints, or local CLI agents (`claude`, `codex`, `opencode`).
