# Design

## Context

Greenfield repository with only OpenSpec configuration and change artifacts (see `proposal.md` for motivation and `specs/` for behavior contracts). No Node bundler, frontend framework, or external backend is wanted. The app must build and package with Tauri v2 on Apple Silicon macOS (primary), Windows, and Linux. Build macOS arm64 natively on an Apple Silicon host with the `aarch64-apple-darwin` Rust target, using `rustup target add aarch64-apple-darwin` and `cargo tauri build --target aarch64-apple-darwin`. Linux packaging is AppImage-only, invoked with `cargo tauri build --bundles appimage`; Debian, RPM, and Pacman bundles are excluded. This does not require Linux-to-macOS cross-compilation, signing/notarization, or a universal binary. The app must satisfy exact quality commands from the repository root: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test`.

## Goals / Non-Goals

**Goals:**

- Exact base-10 financial math in Rust (`rust_decimal`), never binary `f64` arithmetic for money.
- Deterministic, script-free extraction of `window.STBANK_RATES_DATA` card rates from StatusBank HTML.
- Clean separation between pure domain logic (`calculator.rs`, parser portion of `rates.rs`) and Tauri/IO glue (`commands.rs`, HTTP client, Store).
- Minimal attack surface: strict CSP, minimal capabilities, hardcoded HTTPS bank URL, TLS verification always enabled, amounts/balances never sent over the network.
- Zero-build-step vanilla frontend served statically by Tauri.

**Non-Goals:**

- Banking login, payments/transfers, account history, cloud sync, mobile targets, telemetry, or third-party proxies.
- Scraping fallback channels (cash, online, NBRB) if card rates are absent — absence is an error, never a substitution.
- Persisting manual rate overrides as if they were official rates.

## Decisions

### 1. Project layout and Cargo workspace at repo root

Use Tauri's standard two-directory layout plus a root virtual Cargo workspace so bare `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` run from the repo root:

```text
Cargo.toml                     # [workspace] members = ["src-tauri"], resolver = "2"
README.md
src/
├── index.html
├── styles.css
└── app.js
src-tauri/
├── Cargo.toml
├── build.rs
├── tauri.conf.json
├── capabilities/default.json
├── icons/                     # Tauri bundle icons (generated via tauri icon or default icon set)
├── tests/fixtures/*.html      # local deterministic HTML fixtures
└── src/
    ├── main.rs                # thin entrypoint calling library run()
    ├── lib.rs                 # Tauri Builder setup, plugins, managed state, invoke_handler
    ├── commands.rs            # IPC commands
    ├── calculator.rs          # pure decimal top-up math and validation
    ├── rates.rs               # HTTP fetch + HTML/JSON extraction + normalization
    ├── models.rs              # domain types and strongly typed IPC DTOs
    └── errors.rs              # AppError and serializable error payloads
```

`frontendDist` in `tauri.conf.json` points directly to `../src`, and `withGlobalTauri` is enabled so `src/app.js` (loaded with `<script defer src="app.js">`, no inline scripts or modules) calls `window.__TAURI__.core.invoke` without npm or a bundler. Build/run tooling uses Cargo plus `tauri-cli` (`cargo tauri dev`, `cargo tauri build`); no Node toolchain is required.

- **Alternative considered:** npm + `@tauri-apps/cli` + `tauri-plugin-store` JS API. Rejected because it adds Node dependency and bundler/config surface for no benefit; vanilla static files and Rust-side Store access cover everything.

### 2. Decimal representation and IPC contracts

`rust_decimal::Decimal` is used inside the domain. Over Tauri IPC, decimal values travel as **strings** (`serde` string fields on DTOs) so JavaScript never converts money to IEEE-754 floats. Formatting with thousands separators (e.g. `1,484.62`) happens only in display helpers on string digits.

`models.rs` types (all derive `Serialize`/`Deserialize` as appropriate):

- `OfficialRates`: `usd_sell_per_unit` (S, BYN per 1 USD), `rub_buy_per_unit` (R, BYN per 1 RUB), raw `usd_sell`, `usd_scale`, `rub_buy`, `rub_scale` (Decimals, serialized as strings), `published_at` (String from `channels.cards.updatedAt`), `retrieved_at` (RFC3339 timestamp string of local retrieval time).
- `CalculateTopUpRequest`: `amount_usd: String`, `balance_byn: String`, `rate_usd_byn: String` (S per 1 USD), `rate_rub_byn: String` (R per 1 RUB).
- `TopUpResult`: `purchase_cost_byn: String`, `required_byn: String`, `required_rub: String`, `required_whole_rub: String` (all exact decimal strings; whole RUB has scale 0).
- `SaveInputsRequest`: `amount_usd: String`, `balance_byn: String`.
- `SavedState`: `amount_usd: Option<String>`, `balance_byn: Option<String>`, `last_official_rates: Option<OfficialRates>`.
- `AppErrorPayload`: `{ code: String, message: String }` implementing `serde::Serialize` from `AppError` so Tauri IPC rejects with structured errors the UI can display cleanly.

Commands registered in `lib.rs` and implemented in `commands.rs`:

- `fetch_exchange_rates(state: tauri::State<'_, AppState>, app: tauri::AppHandle) -> Result<OfficialRates, AppErrorPayload>`: async Tokio command. Performs HTTP GET + parse, updates in-memory last-good official rates and Tauri Store entry only on success, and returns fresh `OfficialRates`. Failed fetches return `AppErrorPayload` without mutating stored/in-memory last-good rates. An atomic/mutex `refresh_in_flight` guard prevents overlapping concurrent refreshes (a second click while in-flight is rejected with a benign `refresh_in_progress` code that the UI ignores quietly).
- `calculate_topup(request: CalculateTopUpRequest) -> Result<TopUpResult, AppErrorPayload>`: parses strings into `Decimal`, validates, and runs pure `calculator::calculate_topup`. Cheap and non-blocking; frontend ignores stale responses via a monotonic sequence counter.
- `load_saved_state(app: tauri::AppHandle) -> Result<SavedState, AppErrorPayload>`: reads store file `calculator-state.json` through `tauri_plugin_store::StoreExt`, validating each field independently; invalid/missing fields become `None` rather than failing the whole load.
- `save_state(app: tauri::AppHandle, request: SaveInputsRequest) -> Result<(), AppErrorPayload>`: persists only user input strings. Stored official rates and timestamps are written exclusively by `fetch_exchange_rates` on successful fetch — this structurally guarantees manual overrides and failed refreshes cannot overwrite last-good official rates.
- `open_official_rates_page(app: tauri::AppHandle) -> Result<(), AppErrorPayload>`: opens hardcoded `https://stbank.by/rates/` in the system browser via `tauri_plugin_opener::OpenerExt`, avoiding any user-supplied URL.

Managed `AppState` holds `reqwest::Client` (shared connection pool), last fetched `OfficialRates` in memory, and an `AtomicBool` in-flight refresh flag.

- **Alternative considered:** Store access directly from JS. Rejected because doing Store I/O in Rust avoids granting store permissions to the WebView and makes the "never overwrite official rates with manual ones" invariant enforceable server-side.

### 3. Calculation module (`calculator.rs`)

Pure functions, no Tauri or HTTP dependencies:

```text
ceil_2(d) = (d * 100).ceil() / 100

S, R, U, B parsed from validated Decimal strings:
validate: U >= 0, B >= 0, S > 0, R > 0, all finite (Decimal::is_finite)
purchase_cost_byn = ceil_2(U * S)              // checked_mul -> InvalidAmount on overflow
required_byn      = max(0, purchase_cost_byn - B)
required_rub      = if required_byn == 0 { 0 } else { ceil_2(required_byn / R) }  // checked_div
required_whole_rub = required_rub.ceil()
```

`Decimal::ceil()` from `rust_decimal` rounds toward positive infinity, which for non-negative monetary values is ceiling rounding. `Decimal` division has 28 significant digits of precision, making spurious boundary round-ups from binary float error impossible; scale preservation is handled via `.round_dp(2)` after ceiling if trailing representation formatting is desired (e.g. `58.16`, `1484.62`, whole RUB normalized to 0 decimal places).

### 4. Rate extraction and normalization (`rates.rs`)

Two cleanly separated layers so parser tests never touch the network:

1. Pure `parse_card_rates_from_html(html: &str, retrieved_at: &str) -> Result<OfficialRates, AppError>`:
   - Locate assignment target `window.STBANK_RATES_DATA` (also tolerating whitespace variations like `window . STBANK_RATES_DATA` is unnecessary; exact identifier match with word-boundary check so `window.STBANK_RATES_DATA_EXTRA` or a later reference like `JSON.parse(...)` cannot confuse it). Specifically search for token `STBANK_RATES_DATA` preceded by `window.` and followed by optional whitespace + `=` (not `==` or `=>`).
   - Skip whitespace after `=`, require opening `{`.
   - Scan bytes tracking object/array nesting depth and string state (inside `"..."`, handling `\` escapes so braces inside string values do not affect depth; reject unterminated strings). Stop when root `{` depth returns to `0`. Slice `&html[start..=end]`.
   - Deserialize slice with `serde_json` into an internal `RawRatesRoot` struct with `channels.cards.rates.RUB.{buy,scale}`, `USD.{sell,scale}`, and `channels.cards.updatedAt: String` (or stringifiable value). A custom serde visitor for `buy`/`scale` accepts JSON string or JSON number (`visit_str`, `visit_u64`, `visit_i64`, `visit_f64` converting via `v.to_string()` into `Decimal::from_str`) so numeric or string-encoded rates both work without `f64` math.
   - Validate `buy > 0`, `sell > 0`, `rub_scale > 0`, `usd_scale > 0` and non-empty `updatedAt`. Compute normalized `R = rub_buy / rub_scale` and `S = usd_sell / usd_scale` with checked arithmetic; verify normalized rates are also positive. Never evaluate any script text.

2. Async `fetch_rates_from_bank(client: &reqwest::Client) -> Result<OfficialRates, AppError>`:
   - GET hardcoded `const RATES_URL: &str = "https://stbank.by/rates/"` only — URL is never configurable from IPC or UI.
   - Shared `reqwest::Client` configured with `timeout(Duration::from_secs(15))`, a clear desktop User-Agent (`StatusBankTopUpCalculator/1.0`), `redirect::Policy::custom` allowing at most 3 redirects and only to `https` URLs on `stbank.by` or `www.stbank.by` (blocks redirect to third-party hosts), default TLS verification (`danger_accept_invalid_certs` never called).
   - Require 2xx status (`error_for_status`), read bytes with a response size cap (e.g. 8 MiB), decode UTF-8, and pass to `parse_card_rates_from_html` with `retrieved_at` set from system clock formatted as RFC3339 (`time` crate with `formatting`/`parsing` features, or `chrono` with default-features disabled).

Unit tests test `parse_card_rates_from_html` directly with `include_str!` fixtures; optional offline HTTP-mock test is unnecessary for the spec and avoided to keep tests deterministic.

### 5. Startup, refresh, manual override, and source-state flow

Frontend state in `app.js`:

- `savedInputs` restored via `load_saved_state` on startup; restored `last_official_rates` pre-fill rate fields and set `rateSource = "cached"` until startup fetch succeeds.
- On startup, UI immediately renders restored state (and computes results if cached rates exist), then automatically invokes `fetch_exchange_rates`.
- While refreshing: refresh button shows spinner/`aria-busy="true"` and is disabled to prevent duplicate clicks; inputs remain editable.
- On refresh success: rate inputs are updated to normalized S and R (to their natural precision, e.g. `0.03444`), `rateSource = "official"`, `bankUpdatedAt` and `lastRetrievedAt` update, error banner clears, and recalculation runs.
- On refresh failure: error banner displays the backend error message; current rates, results, and timestamps remain unchanged. If current rates were `official` from an earlier fetch this session, badge stays `official` with a visible "stale / last refresh failed" warning and shows last successful retrieval time (per spec, cached/stale indication is clear); if `cached`, stays `cached`; if `manual`, stays `manual`. If no rates exist at all, results show an unavailable placeholder and copy is disabled.
- Manual rate edits: rate fields display normalized per-unit rates labeled explicitly **"BYN per 1 USD"** and **"BYN per 1 RUB"** (matching IPC `rate_usd_byn` and `rate_rub_byn` directly, avoiding hidden scale math in the UI). Editing either field sets `rateSource = "manual"` and recalculates. A subsequent successful refresh overwrites them with official values and restores `official`.
- Numeric inputs accept `,` or `.`: normalize by trimming and replacing `,` with `.`, validate against `^\d+(\.\d*)?$` (and non-empty integer part via `^\d+(\.\d+)?$` or accepting trailing dot while typing without error spam — while typing intermediate invalid strings like `""` or `"."`, show neutral empty state rather than a harsh error; negatives `-` trigger validation message). Out-of-order `calculate_topup` responses are dropped using an incrementing request counter.
- `save_state` is debounced (~300 ms) on input changes and flushed on window `beforeunload` / Tauri close request best-effort.
- Copy button uses `navigator.clipboard.writeText(wholeRubString)` (user-gesture clipboard in WebView) with fallback to a temporary textarea + `document.execCommand("copy")`, then shows brief "Copied" feedback.

### 6. Security, CSP, and capabilities

In `src-tauri/tauri.conf.json`:

- `app.security.csp`: `default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self' ipc: http://ipc.localhost; font-src 'self'; object-src 'none'; base-uri 'none'; form-action 'none'` (set in config rather than only a meta tag so Tauri can automatically inject nonces/hashes for its own initialization bootstrap while keeping app `script-src 'self'`). `withGlobalTauri: true` uses Tauri's built-in IPC bridge script, permitted by Tauri's CSP hash handling.
- `bundle.active: true`, icon set generated for macOS (`.icns`), Windows (`.ico`), Linux (`.png`). Linux release builds use `cargo tauri build --bundles appimage` so only an AppImage is produced; Debian, RPM, and Pacman packages are excluded. macOS and Windows builds keep their platform-appropriate bundles.
- Window defaults: title "StatusBank Top-Up Calculator", `width: 440, height: 700`, `minWidth: 340, minHeight: 560`, `resizable: true`.

In `src-tauri/capabilities/default.json`:

- Only `"core:default"` (and minimal event/window permissions if needed for close handling) — no shell execute, no fs, no http plugin, no store permissions in the WebView, no unrestricted opener.
- External URL opening happens only inside the Rust command `open_official_rates_page`, which hardcodes the URL; no opener permission needs to be exposed to frontend JS at all.
- Bank requests originate only from Rust Reqwest, which is outside CSP `connect-src` by design and restricted in code to the hardcoded `https://stbank.by/rates/` URL and HTTPS same-domain redirects.

### 7. UI structure and accessibility

Semantic HTML in `src/index.html`: `<main>` with header (title, source badge, refresh button), main inputs section (USD amount, BYN balance), prominent result card (whole RUB large, copy button), calculation breakdown definition list (purchase cost BYN, additional BYN, minimum RUB with 2 decimals), exchange rates section (two labeled rate inputs + unit labels, official/bank timestamps, last retrieval timestamp, error/status live region `role="status"` / `aria-live="polite"`), and footer link/button to official StatusBank rates.

`src/styles.css` uses CSS custom properties with `@media (prefers-color-scheme: dark)` and light defaults, flexible grid/flex layout that stacks cleanly down to `minWidth`, `:focus-visible` outlines, sufficient contrast, and responsive type sizes.

## Risks / Trade-offs

- [StatusBank changes HTML or `window.STBANK_RATES_DATA` shape] → Parser returns specific structured errors; UI keeps last-good/cached/manual rates, shows error banner and cached/stale indicator, and allows manual rate entry. Never falls back to hardcoded rates.
- [Rate quote `updatedAt` format varies or lacks timezone] → Treat `published_at` as an opaque string for display (store/restore verbatim), and use local system retrieval timestamp separately for exact last-successful-fetch time. Avoid parsing bank timezone incorrectly.
- [`window.STBANK_RATES_DATA` is assigned non-JSON JS (single quotes, functions, trailing commas)] → Strict JSON slice deserialization fails cleanly and triggers the error path; do not loosen into a JS evaluator. If StatusBank emits JS object literals instead of strict JSON in practice, a follow-up non-evaluating normalizer can be considered.
- [No live network test coverage in CI] → Deterministic local HTML fixtures cover parser contract; manual smoke test with `cargo tauri dev` verifies live endpoint integration.
- [macOS packaging cross-compilation from Linux is not possible with native bundling] → Build the Apple Silicon arm64 package on a native Apple Silicon macOS host with `cargo tauri build --target aarch64-apple-darwin`; document the target and prerequisites in `README.md`. Verify Linux packaging separately as AppImage only.
- [Root workspace Cargo.lock and target directory size] → Root virtual workspace keeps cargo commands simple at the cost of one shared workspace target directory; document that commands run from repo root.

## Open Questions

None. All spec-level choices (per-unit editable rate basis, session-only manual overrides, source status transitions) are resolved above and reflected in the delta specs.
