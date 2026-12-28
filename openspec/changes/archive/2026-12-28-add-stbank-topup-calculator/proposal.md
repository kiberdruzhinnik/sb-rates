# Proposal

## Why

Users topping up a StatusBank BYN card from Russian rubles must convert a USD-denominated purchase price into BYN using StatusBank's card selling rate, account for an existing card balance, and then convert the remaining BYN shortfall into RUB using StatusBank's card buying rate and denomination scale. Doing this by hand risks rounding errors that leave the card short of funds or overpaying, and requires manually looking up and interpreting card-specific rates and multipliers.

## What Changes

- Create a greenfield cross-platform desktop application built with Tauri v2, Rust, Tokio, Reqwest, Serde/serde_json, Rust Decimal, Tauri Store, and vanilla HTML5/CSS3/JavaScript (no frontend frameworks).
- Retrieve card exchange rates and the bank rate publication timestamp directly from `https://stbank.by/rates/` in native Rust by extracting and deserializing the JSON assigned to `window.STBANK_RATES_DATA` (never executing bank JavaScript), normalizing RUB and USD values by their `scale` multipliers, and fetching on startup plus on manual refresh without blocking the UI.
- Compute purchase cost in BYN, additional BYN required, minimum RUB top-up, and whole-RUB top-up using exact decimal arithmetic with conservative upward rounding and zero top-up when the existing BYN balance suffices.
- Support manual override of both exchange rates (clearly labeled as manual), automatic restoration of official rates on a successful refresh, retention of last-known-good rates on failed refreshes, and clear source status (official, cached, or manual) with last-retrieval and bank publication timestamps.
- Provide a compact, responsive, accessible desktop UI with system light/dark theme support, point/comma decimal input support, keyboard navigation, prominent RUB top-up display, copy-to-clipboard, calculation breakdown, editable rates, refresh control, and a link to `https://stbank.by/rates/`.
- Persist user inputs and last successfully retrieved rates and timestamps locally via Tauri Store (never transmitting amounts or balances externally), grant only minimal Tauri capabilities, enforce a restrictive Content Security Policy, and restrict outbound rate requests to the official StatusBank HTTPS endpoint with TLS verification enabled.
- Provide deterministic Rust unit tests with local HTML fixtures, pass `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`, and document development and test commands plus production builds for native Apple Silicon macOS (`aarch64-apple-darwin`), Windows, and Linux (AppImage only) in `README.md`.

## Capabilities

### New Capabilities

- `topup-calculation`: Exact decimal conversion and conservative rounding of a USD purchase and BYN card balance into required BYN and RUB top-up amounts, plus validation of monetary inputs and exchange rates.
- `exchange-rate-retrieval`: Retrieval of StatusBank card rates from the official HTTPS endpoint, safe extraction of `window.STBANK_RATES_DATA`, scale normalization, automatic and manual refresh, manual rate override, and fallback to last-known-good rates with clear source status.
- `calculator-interface`: Compact, accessible, theme-aware desktop interface for entering amounts, viewing top-up results and breakdown, overriding and refreshing rates, copying results, inspecting timestamps and rate source status, and opening the official rate page.
- `local-persistence`: Local persistence and restoration of purchase amount, BYN balance, last successfully retrieved rates, bank publication timestamp, and last retrieval timestamp without transmitting private financial inputs.

### Modified Capabilities

None (greenfield project; no existing specs).

## Impact

- **New codebase**: Tauri v2 Rust backend under `src-tauri/` (`src-tauri/src/{lib,main,commands,calculator,rates,models,errors}.rs`), static frontend under `src/` (`src/index.html`, `src/styles.css`, `src/app.js`), Tauri capabilities/configuration, local HTML test fixtures, and `README.md`.
- **Dependencies**: `tauri` (v2) with store plugin, `tauri-plugin-store`, `tokio`, `reqwest` (HTTPS with default TLS verification, no disabled verification), `serde`, `serde_json`, `rust_decimal`, and dev/build tooling for Tauri packaging on Apple Silicon macOS (primary, `aarch64-apple-darwin`), Windows, and Linux via AppImage only.
- **External system**: Read-only HTTPS requests to `https://stbank.by/rates/` from the Rust layer. Bank HTML structure changes may cause rate parsing to fail; the app mitigates this by retaining last-known-good rates and surfacing errors and source status rather than substituting hardcoded rates.
- **Privacy/security**: Purchase amounts and balances stay on device; CSP and Tauri capability scopes restrict network and WebView privileges.
