# Contributing to RiftCode

Thank you for helping keep RiftCode fast, minimal, and pure Rust!

## Guidelines

1. **No Electron, no WebView, no Node.js runtime.** All UI and tooling stays in native Rust.
2. **Respect 4 GB laptops.** Never add idle polling timers or unbounded memory buffers; animation ticks must shut off automatically when `state.is_animating()` is `false`.
3. **Keep credentials out of disk configs.** API keys must go through `riftcode_core::secrets` (OS keyring) or environment variables.
4. **Stay clean-room and lawful.** Do not add reverse-engineered proprietary code, trademarked third-party assets, or access-control/DRM bypasses.

## Running checks locally

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
