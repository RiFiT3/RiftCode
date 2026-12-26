<div align="center">

<img src="assets/logo.png" alt="RiftCode Logo" width="128" height="128" />

# RiftCode

**Blazing-fast, pure-Rust native AI coding agent desktop workbench.**  
*Zero Electron · Zero WebView · Zero Node.js · 24.5 MiB idle RAM · 0.00% idle CPU*

[![CI](https://github.com/RiFiT3/RiftCode/actions/workflows/ci.yml/badge.svg)](https://github.com/RiFiT3/RiftCode/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/RiFiT3/RiftCode?color=F97316&label=release)](https://github.com/RiFiT3/RiftCode/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-7E3AF2)](LICENSE)
[![Built with Rust](https://img.shields.io/badge/Rust-2024%20Edition-EA580C?logo=rust)](https://www.rust-lang.org)
[![GUI: iced 0.14](https://img.shields.io/badge/GUI-iced%200.14-A78BFA)](https://iced.rs)

[Download Releases](https://github.com/RiFiT3/RiftCode/releases) · [Benchmarks](#-performance-benchmarks) · [Screenshots](#-screenshots) · [Build from Source](#-build-from-source) · [Architecture](docs/architecture.md)

</div>

---

## Why RiftCode?

Desktop coding agents shouldn't eat half a gigabyte of disk space and idle at 500+ MB of RAM on a **4 GB laptop**. **RiftCode** is a clean-room, 100% pure-Rust native GUI inspired by modern dark coding agent workflows (such as the public layout of DeepAI Code and the MIT-licensed `t3code` architecture), compiled down to a single stripped native binary with **60 fps zero-idle-cost animations** and **cross-platform builds for Linux, macOS, and Windows**.

---

## 📸 Screenshots

Rendered natively by the compiled `riftcode` release binary on Linux (`iced 0.14` + `tiny-skia`, **no Chromium, no WebView**):

### Dark Mode (Deep Plum-Obsidian)
![RiftCode Dark Mode Workspace](assets/screenshot-dark.png)

<table>
  <tr>
    <td width="50%">
      <strong>Animated Changes / Diff Drawer (25.1 MiB RAM)</strong><br/>
      <img src="assets/screenshot-diff.png" alt="RiftCode Diff Inspector Drawer" />
    </td>
    <td width="50%">
      <strong>Light Mode</strong><br/>
      <img src="assets/screenshot-light.png" alt="RiftCode Light Mode" />
    </td>
  </tr>
</table>

### Providers, OS Keyring & Model Manager
![RiftCode Settings](assets/screenshot-settings.png)

---

## ⚡ Performance Benchmarks

![RiftCode vs Electron Benchmark Chart](assets/benchmark-comparison.svg)

| Metric | DeepAI Code 0.3.61 (Electron) | **RiftCode 0.1.0 (Pure Rust)** | Delta |
| --- | --- | --- | --- |
| **Linux x86_64 Download** | `465.0 MiB` (`487,560,136` B)¹ | **`8.35 MiB`** (`.tar.gz`, `8,760,351` B)² | **55.7× smaller** |
| **Stripped Raw Binary** | `465.0 MiB` AppImage¹ | **`19.46 MiB`** (`20,409,664` B)² | **23.9× smaller** |
| **GUI RAM — Idle (`VmRSS`)** | `~450+ MiB` typical Electron³ | **`24.5 MiB`** (`25,088 kB`)² | **~18× less RAM** |
| **GUI RAM — Diff Drawer Open** | `~500+ MiB` typical Electron³ | **`25.1 MiB`** (`25,724 kB`)² | **0.6% of 4 GB** |
| **Idle CPU (2s sample)** | Browser compositor overhead | **`0.00%` (`0` ticks)**² | **Zero idle drain** |
| **CLI Cold Start (`--version`)** | N/A | **`2.8 ms`** (avg of 5 runs)² | **Instant** |
| **Motion Engine** | CSS / Chromium compositor | **60 fps cubic-eased (stops when idle)** | **Silky & cool** |

> ¹ Directly measured via HTTP `HEAD` `Content-Length` from `downloads.deepai.org`.  
> ² Directly measured on this Linux `x86_64` host against `target/release/riftcode` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `panic = "abort"`) running on `Xvfb` at `1280×800`.  
> ³ DeepAI Code's proprietary Electron binary was **not** extracted, reverse-engineered, or executed, in compliance with DeepAI's Terms of Service; Electron RAM is shown as a conservative ~450 MiB Chromium + Node.js baseline.

---

## ✨ Features

- **Native Plum-Obsidian UI + Instant Light Mode**: velvety `#0F0B16` dark canvas, left `Projects` sidebar with `<` `>` navigation history, centered 800 px reading column, native Markdown subset renderer (headings, semibold text, bullet lists, inline code pills, fenced code blocks), signature **`Edited N files`** card with `Undo ↩` / `View` / emerald `+N` / coral `−M` stats, seamless rounded composer pill (`Plan` toggle, access mode picker, model & reasoning dropdowns, circular send/stop arrow), and workspace branch/folder footer strip.
- **60 fps Zero-Idle-Cost Animations**: cubic ease-out sidebar collapse/expand, slide-in Changes/Diff inspector drawer, search bar reveal, and breathing violet streaming indicators. The 16 ms animation timer shuts off automatically when idle so laptops stay silent and cool.
- **Multi-Provider Streaming Agent Loop**:
  - **OpenAI-Compatible** (`/v1/chat/completions`): OpenAI, DeepSeek, OpenRouter, Ollama (local, zero API key), Groq, LM Studio, vLLM, or any custom URL
  - **Anthropic Messages** (`/v1/messages`)
  - **Google Gemini** (`streamGenerateContent?alt=sse` via `x-goog-api-key`)
  - **Local CLI Harnesses**: spawn installed `claude`, `codex`, or `opencode` CLIs right inside your workspace with live streaming stdout/stderr
- **Sandboxed Workspace Tools & Approval Gates**:
  - `read_file`, `write_file`, `edit_file`, `list_dir`, `search_text`, and cross-platform `run_command` (`sh` on Unix, `cmd` on Windows)
  - Path traversal & symlink-escape protection outside the active workspace root
  - Four access modes: **Plan only**, **Ask first** (inline unified diff preview + Allow once / Allow all / Deny), **Auto edit**, and **Full access**
- **Built-in Diff Inspector, Keep / Undo & Git Worktrees**:
  - Unified diff inspector with live `Refresh git` and one-click **Keep** / **Undo ↩** (safely restores files on disk)
  - Automatic non-destructive `git stash create` checkpoints before the first edit in a turn
  - Create isolated **Git worktree** threads for parallel tasks
- **Multi-Tab & Split View**: run concurrent threads side by side.
- **OS Native Secret Storage**: API keys are stored only in your OS keyring (macOS Keychain, Windows Credential Manager, Linux Secret Service via pure-Rust `zbus`) or read from environment variables — **never plaintext in SQLite or JSON**.

---

## 📦 Download (Linux, macOS & Windows)

Pre-built binaries for all 6 targets are automatically built and published to [**GitHub Releases**](https://github.com/RiFiT3/RiftCode/releases) with `SHA256SUMS.txt`:

| Platform | Architecture | Release Archive |
| --- | --- | --- |
| **Linux** | x86_64 | `riftcode-linux-x86_64.tar.gz` (includes `.desktop` entry) |
| **Linux** | ARM64 | `riftcode-linux-aarch64.tar.gz` (includes `.desktop` entry) |
| **macOS** | Apple Silicon (M1–M4) | `riftcode-macos-arm64.tar.gz` (includes `RiftCode.app`) |
| **macOS** | Intel | `riftcode-macos-x86_64.tar.gz` (includes `RiftCode.app`) |
| **Windows** | x64 | `riftcode-windows-x86_64.zip` |
| **Windows** | ARM64 | `riftcode-windows-aarch64.zip` |

Verify downloaded archives:
```bash
sha256sum -c SHA256SUMS.txt --ignore-missing
```

---

## 🛠 Build from Source

Requires Rust stable (**edition 2024**).

### Linux (Debian / Ubuntu)
```bash
sudo apt-get install -y \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxcb-xkb-dev \
  libxcursor-dev libxrandr-dev libxi-dev libfontconfig1-dev pkg-config

cargo build --release --bin riftcode
```

### macOS & Windows
```bash
cargo build --release --bin riftcode
```

### Optional Hardware GPU Backend (`wgpu`)
RiftCode defaults to `tiny-skia` for minimal RAM overhead and instant startup on 4 GB laptops and VMs. Opt into Vulkan / Metal / DX12 acceleration anytime:
```bash
cargo build --release --bin riftcode --features gpu
```

### Diagnostics
```bash
./target/release/riftcode --version
./target/release/riftcode --check
```

---

## 🔑 Configure API Keys

Click **Connect API key** (bottom left) or open **Settings** to save keys in your OS keyring, or export environment variables:

- `OPENAI_API_KEY`
- `ANTHROPIC_API_KEY`
- `GEMINI_API_KEY`
- `DEEPSEEK_API_KEY`
- `OPENROUTER_API_KEY`
- `RIFTCODE_CUSTOM_API_KEY` (custom OpenAI-compatible servers)
- **Ollama** runs locally with zero key (`http://127.0.0.1:11434/v1`)

---

## ⚖️ Clean-Room & Scope Notice

RiftCode is an **unofficial, independent, MIT-licensed** pure-Rust project. It is **not** affiliated with or endorsed by Deep AI, Inc. or T3 Tools, Inc. It contains no reverse-engineered proprietary code, no third-party trademarked logos or assets, and does **not** connect to private/undocumented DeepAI Code endpoints or bypass authentication or client-verification checks.

See [docs/architecture.md](docs/architecture.md) for the crate architecture and security model, and [CONTRIBUTING.md](CONTRIBUTING.md) to contribute.

---

## License

[MIT](LICENSE) © 2026 RiFiT3 and RiftCode Contributors
