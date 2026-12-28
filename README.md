# StatusBank Top-Up Calculator

A small desktop calculator for estimating the Russian ruble top-up needed for a USD purchase on a StatusBank BYN card. Rates are requested from the official StatusBank rates page by the native Rust application.

## Prerequisites

- Rust stable toolchain.
- Tauri v2 system dependencies for your operating system. On Linux, install the WebKitGTK 4.1, GTK 3, AppIndicator, librsvg, and build tools listed in the [Tauri prerequisites guide](https://v2.tauri.app/start/prerequisites/).
- The Tauri CLI, installed with `cargo install tauri-cli --version '^2.0.0' --locked`.

The frontend is static HTML, CSS, and JavaScript. Node.js and a frontend bundler are not required.

## Development

Run the desktop application from the repository root:

```bash
cargo tauri dev
```

## Formatting, linting, and tests

Run these commands from the repository root:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Production builds

Build an installer for the current host:

```bash
cargo tauri build
```

Build a native Apple Silicon macOS arm64 package on an Apple Silicon Mac:

```bash
rustup target add aarch64-apple-darwin
cargo tauri build --target aarch64-apple-darwin
```

Build the Windows installer on Windows with `cargo tauri build`. Build Linux on Linux with:

```bash
cargo tauri build --bundles appimage
```

The Linux-specific `src-tauri/tauri.linux.conf.json` also selects AppImage as the only Linux bundle target, excluding Debian, RPM, and Pacman packages.

## GitHub release builds

The `.github/workflows/release.yml` workflow builds Linux x86_64 AppImage and macOS arm64 DMG assets when a `v*` tag is pushed. It also supports manual dispatch and uploads assets to a draft GitHub release. The macOS job uses an Apple Silicon GitHub-hosted runner. The manually dispatched `.github/workflows/debug-macos.yml` workflow builds an ad-hoc signed macOS arm64 debug app and uploads it as a 14-day workflow artifact.

## Smoke check

A Linux startup under Xvfb fetched the live card rates and wrote their publication and retrieval timestamps to the local store. A frontend invoke harness exercised saved-state restore, the 19 USD acceptance result, comma input, input saving, manual rate changes, failed and successful refreshes, sufficient-balance zero top-up, clipboard copy, and the external-link command. On this Linux host, `cargo tauri build --debug --bundles appimage` produced only `target/debug/bundle/appimage/StatusBank Top-Up Calculator_0.1.0_amd64.AppImage`; no Debian, RPM, or Pacman bundle was emitted. A native Apple Silicon macOS arm64 package has not been verified from this Linux host. The Linux release AppImage built here is `target/release/bundle/appimage/StatusBank Top-Up Calculator_0.1.0_amd64.AppImage`.

The host's Xvfb run did not map a visible WebView window, so visual resize and system-theme behavior still need a desktop session check.
