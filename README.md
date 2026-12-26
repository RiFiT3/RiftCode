<div align="center">

<img src="assets/logo.png" alt="RiftCode Logo" width="120" height="120" />

# RiftCode

**Blazing-fast, 100% pure-Rust native AI coding agent desktop workbench.**  
*Zero Electron · Zero WebView2 · Zero Node.js · `22.7 MiB` total idle RAM · `0` child processes · `0.00%` idle CPU*

[![CI](https://github.com/RiFiT3/RiftCode/actions/workflows/ci.yml/badge.svg)](https://github.com/RiFiT3/RiftCode/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/RiFiT3/RiftCode?color=F97316&label=release)](https://github.com/RiFiT3/RiftCode/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-7E3AF2)](LICENSE)
[![Built with Rust](https://img.shields.io/badge/Rust-2024%20Edition-EA580C?logo=rust)](https://www.rust-lang.org)
[![GUI: iced 0.14](https://img.shields.io/badge/GUI-iced%200.14-A78BFA)](https://iced.rs)

[Download Releases](https://github.com/RiFiT3/RiftCode/releases) · [UI Comparison](#-ui-comparison) · [Benchmarks](#-performance-benchmarks) · [Free Models](#-free-models-no-card-required) · [Build from Source](#-build-from-source)

</div>

---

## Side-by-Side UI Comparison

<table>
  <tr>
    <th width="50%">Electron Reference (DeepAI Code public page)¹</th>
    <th width="50%"><strong>RiftCode v0.2.0 (100% Pure Rust, iced 0.14)</strong></th>
  </tr>
  <tr>
    <td>
      <img src="https://deepai.org/static/images/deepai-code/app-dark.png" alt="DeepAI Code Electron reference UI" />
    </td>
    <td>
      <img src="assets/screenshot-dark.png" alt="RiftCode Pure-Rust Native UI" />
    </td>
  </tr>
  <tr>
    <td><sub>Electron + Chromium + Node.js · <code>465.0 MiB</code> AppImage download</sub></td>
    <td><sub>Pure Rust + <code>tiny-skia</code> · <code>8.24 MiB</code> <code>.tar.gz</code> · <code>22.7 MiB</code> total RAM · <code>0</code> child processes</sub></td>
  </tr>
</table>

> ¹ Linked directly to DeepAI's public image URL for visual comparison only — no copyrighted DeepAI images, logos, or proprietary code are stored in this repository.

### More Views (Rendered Natively on Linux, 1280×800)

<table>
  <tr>
    <td width="50%">
      <strong>Animated Changes / Diff Drawer (<code>23.4 MiB</code> RAM)</strong><br/>
      <img src="assets/screenshot-diff.png" alt="RiftCode Diff Inspector Drawer" />
    </td>
    <td width="50%">
      <strong>Light Mode</strong><br/>
      <img src="assets/screenshot-light.png" alt="RiftCode Light Mode" />
    </td>
  </tr>
</table>

### Providers, OS Keyring & Free-Tier Models
![RiftCode Settings](assets/screenshot-settings.png)

---

## ⚡ Performance Benchmarks

![RiftCode vs Electron Benchmark Chart](assets/benchmark-comparison.svg)

### Honest 3-Way Comparison (Electron vs. WebView2 Wrappers vs. Pure Rust)

| Metric | DeepAI Code 0.3.61 (Electron) | Rust + WebView2 Wrapper² | **RiftCode v0.2.0 (Pure Rust)** |
| --- | --- | --- | --- |
| **Renderer** | Chromium (Electron) | Edge WebView2 (Chromium) | **Native Rust (`iced` + `tiny-skia` / optional `wgpu`)** |
| **Backend Runtime** | Node.js (`server.asar`) | Node.js (`server.asar`) | **Native Rust (`tokio` + `reqwest` + `rustls`)** |
| **Hidden Child Processes** | Multiple Chromium/Node | Multiple `msedgewebview2` + `node` | **`0` child processes** (`pgrep -P`)³ |
| **Linux x86_64 Download** | `465.0 MiB` (`487,560,136` B)¹ | Windows-only | **`8.24 MiB`** (`.tar.gz`, `8,640,356` B — **56.4× smaller**)³ |
| **Stripped Raw Binary** | `465.0 MiB` AppImage¹ | Launcher + runtime bundle | **`18.23 MiB`** (`19,116,320` B, fat LTO — **25.5× smaller**)³ |
| **RAM — Outer Process Only** | N/A | `~3.3 MB` (stub only)² | **`22.67 MiB`** (`23,212 kB`, **entire app**)³ |
| **RAM — Real Total App** | `~450+ MiB` typical baseline⁴ | `~250–500 MiB` (incl. WebView2 + Node) | **`22.67 MiB` idle / `23.40 MiB` diff drawer**³ |
| **Idle CPU (2s sample)** | Browser compositor | WebView2 + Node background | **`0.00%` (`0` ticks)**³ |
| **CLI Cold Start / `--check`** | N/A | N/A | **`2.6 ms` / `9.25 MiB` peak RSS**³ |
| **Platforms** | macOS, Windows, Linux | Windows only | **Linux, macOS & Windows (x64 + ARM64)** |

> ¹ Directly measured via HTTP `HEAD` `Content-Length` from `downloads.deepai.org`.  
> ² Thin Rust WebView2 hosts report ~3.3 MB for the collapsed launcher process only; the underlying Edge WebView2 Chromium engine and Node.js backend still consume hundreds of MBs separately.  
> ³ Directly measured on this Linux `x86_64` host against `target/release/riftcode` (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `strip = "symbols"`, `panic = "abort"`) running under `Xvfb` at `1280×800`.  
> ⁴ Proprietary DeepAI Code binaries were **not** extracted, reverse-engineered, or executed, in compliance with DeepAI's Terms of Service.

---

## ✨ Highlights

- **Crisp Native Plum-Obsidian UI + Instant Light Mode**: deep `#0F0B16` canvas, solid Rust-orange curved whale vector emblem (`assets/logo.svg`), Lucide-style embedded vector SVG icons (zero blurry Unicode glyphs), left `Projects` sidebar with `<` `>` navigation history, centered 780 px reading column, native Markdown renderer with **distinct lavender file links (`app.py`, `style.css`) vs. dark inline code pills**, folder-grouped **`Edited N files`** card with `Undo` / `View` / emerald `+N` / coral `−M`, seamless `18 px` rounded composer pill (`Plan` toggle, shield access dropdown, model & reasoning pickers, circular violet `↑` send button), and clean `⎇ main  📁 project` footer strip.
- **60 fps Zero-Idle-Cost Animations**: cubic ease-out sidebar collapse/expand, animated slide-in Changes/Diff inspector drawer, animated search bar reveal, breathing violet streaming pulse, and one-shot auto-dismissing copy toast. The 16 ms animation timer shuts off automatically when idle (`0.00%` CPU on 4 GB laptops).
- **4 GB Laptop Tuning**: embedded SQLite uses `cache_size = -512` (512 KiB cap) and `mmap_size = 0`; binary compiled with `lto = "fat"`, `codegen-units = 1`, `strip = "symbols"`, and `panic = "abort"`; zero Chromium/WebView/Node background processes.
- **Multi-Provider Streaming Agent Loop**:
  - **OpenAI-Compatible** (`/v1/chat/completions`): OpenAI, DeepSeek, OpenRouter, Groq, Ollama (local), LM Studio, vLLM, or any custom endpoint
  - **Anthropic Messages** (`/v1/messages`)
  - **Google Gemini** (`streamGenerateContent?alt=sse` via `x-goog-api-key`)
  - **Local CLI Harnesses**: spawn installed `claude`, `codex`, or `opencode` CLIs inside your workspace with live streaming output
- **Sandboxed Workspace Tools & Approval Gates**:
  - `read_file`, `write_file`, `edit_file`, `list_dir`, `search_text`, and cross-platform `run_command` (`sh` on Unix, `cmd` on Windows)
  - Path traversal & symlink-escape protection outside the workspace root
  - Four access modes: **Plan only**, **Ask first** (inline unified diff preview + Allow once / Allow all / Deny), **Auto edit**, and **Full access**
- **Diff Inspector, Keep / Undo & Git Worktrees**:
  - Live `Refresh git`, unborn-branch detection (`symbolic-ref` fallback), one-click **Keep** / **Undo**, automatic non-destructive `git stash create` checkpoints, and **`+ Worktree`** isolated branch threads
- **OS Keyring Security**: API keys are stored only in your OS credential store (macOS Keychain, Windows Credential Manager, Linux Secret Service via pure-Rust `zbus`) or read from environment variables — never plaintext in SQLite or JSON.

---

## 🆓 Free Models (No Card Required)

RiftCode includes official, legitimate free-tier & local presets out of the box:

- **Ollama (Local — unlimited, zero API key, zero tracking)**: `http://127.0.0.1:11434/v1` with `qwen2.5-coder:7b`, `deepseek-coder-v2:16b`, `llama3.2:latest`
- **OpenRouter (`:free` models)**: `deepseek/deepseek-chat-v3-0324:free`, `qwen/qwen3-coder:free`, `meta-llama/llama-3.3-70b-instruct:free` (set `OPENROUTER_API_KEY` or save in Settings)
- **Groq (Free tier)**: `llama-3.3-70b-versatile`, `qwen-qwq-32b` (set `GROQ_API_KEY` or save in Settings)
- **Google Gemini (Free tier)**: `gemini-2.5-pro`, `gemini-2.5-flash` via Google AI Studio (`GEMINI_API_KEY`)

> **Why no DeepAI Code free Theos integration?** DeepAI's Terms of Service prohibit reverse engineering and bypassing access controls, and their public API docs explicitly exclude DeepAI Code. RiftCode does **not** connect to private/undocumented DeepAI Code endpoints or spoof client-proof headers.

---

## 📦 Download (Linux, macOS & Windows)

Pre-built binaries for all 6 targets are built automatically by GitHub Actions and published to [**GitHub Releases**](https://github.com/RiFiT3/RiftCode/releases) with `SHA256SUMS.txt`:

| Platform | Architecture | Release Archive |
| --- | --- | --- |
| **Linux** | x86_64 | `riftcode-linux-x86_64.tar.gz` (includes `.desktop` + `logo.png`) |
| **Linux** | ARM64 | `riftcode-linux-aarch64.tar.gz` (includes `.desktop` + `logo.png`) |
| **macOS** | Apple Silicon (M1–M4) | `riftcode-macos-arm64.tar.gz` (includes `RiftCode.app`) |
| **macOS** | Intel | `riftcode-macos-x86_64.tar.gz` (includes `RiftCode.app`) |
| **Windows** | x64 | `riftcode-windows-x86_64.zip` |
| **Windows** | ARM64 | `riftcode-windows-aarch64.zip` |

Verify checksums:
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
```bash
cargo build --release --bin riftcode --features gpu
```

### Diagnostics
```bash
./target/release/riftcode --version
./target/release/riftcode --check
```

---

## ⚖️ Clean-Room & Trademark Notice

RiftCode is an **unofficial, independent, MIT-licensed** pure-Rust project. It is **not** affiliated with or endorsed by Deep AI, Inc. or T3 Tools, Inc., contains no reverse-engineered proprietary code or third-party trademarked logos, and includes no private endpoint/auth bypasses.

See [docs/architecture.md](docs/architecture.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE) © 2026 RiFiT3 and RiftCode Contributors
