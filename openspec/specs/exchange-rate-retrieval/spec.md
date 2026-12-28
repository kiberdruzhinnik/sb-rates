# exchange-rate-retrieval Specification

## Purpose

Defines how the application securely retrieves, validates, and normalizes StatusBank card exchange rates, refreshes them automatically and manually, handles failures using last-known-good rates, and supports manual rate overrides.

## Requirements

### Requirement: Official card rates retrieved directly from StatusBank
The system SHALL fetch rates directly over HTTPS from `https://stbank.by/rates/` in the native backend (without browser CORS, third-party proxies, or disabled TLS certificate verification) and extract and deserialize the JSON object assigned to `window.STBANK_RATES_DATA` strictly as data, without executing scripts obtained from the bank.

#### Scenario: Direct HTTPS fetch without script execution
- **GIVEN** the bank endpoint is reachable and returns HTML containing an assignment to `window.STBANK_RATES_DATA` followed by executable script code
- **WHEN** the native layer retrieves and parses the page
- **THEN** the HTTP request goes directly to `https://stbank.by/rates/` over verified HTTPS, the assigned JSON is deserialized as data, and no script code from the response is executed

### Requirement: Card channel fields and denomination normalization
The system SHALL read `channels.cards.rates.RUB.buy`, `channels.cards.rates.RUB.scale`, `channels.cards.rates.USD.sell`, `channels.cards.rates.USD.scale`, and `channels.cards.updatedAt` ("По картам" card rates, never cash, online, or National Bank rates) and normalize per-unit rates S = USD.sell / USD.scale and R = RUB.buy / RUB.scale.

#### Scenario: Valid StatusBank page response
- **GIVEN** an HTML response containing `window.STBANK_RATES_DATA` with card rates RUB.buy = 3.4440, RUB.scale = 100, USD.sell = 3.0610, USD.scale = 1, and updatedAt = "2026-12-27T10:00:00"
- **WHEN** rates are retrieved and parsed
- **THEN** the result contains S = 3.0610, R = 0.03444, raw scale information or equivalent normalized values, and publication timestamp "2026-12-27T10:00:00"

#### Scenario: Card rates preferred over other channels
- **GIVEN** bank data containing different rates under card, cash, and online channels
- **WHEN** rates are extracted
- **THEN** only `channels.cards` rates and `channels.cards.updatedAt` are used

#### Scenario: Decimal values encoded as strings or numbers
- **GIVEN** bank JSON where numeric rate fields are JSON strings or JSON numbers
- **WHEN** rates are parsed
- **THEN** both representations are deserialized into exact decimal values without binary floating-point rounding

### Requirement: Automatic startup and manual asynchronous refresh
The system SHALL automatically retrieve rates from StatusBank when the application starts and SHALL provide a manual refresh action that triggers a new retrieval asynchronously without blocking user input or the interface.

#### Scenario: Application startup fetch
- **GIVEN** the application is launched with network access to StatusBank
- **WHEN** startup completes and the initial fetch finishes
- **THEN** official card rates and the retrieval timestamp are updated and source status is official

#### Scenario: Manual refresh while editing amounts
- **GIVEN** the calculator is open
- **WHEN** the user triggers manual refresh and continues typing amounts before the network responds
- **THEN** input remains responsive and the latest rates and recalculated results are applied when the fetch succeeds

### Requirement: Timestamps are reported with retrieved rates
Every successful rate retrieval SHALL report both the bank rate publication timestamp (`channels.cards.updatedAt`) and the local time of last successful retrieval, and both timestamps SHALL be exposed to the interface.

#### Scenario: Successful fetch updates both timestamps
- **GIVEN** a successful bank response with `updatedAt` set
- **WHEN** the retrieval completes
- **THEN** the bank publication timestamp equals `updatedAt` and the last successful retrieval time reflects the current local time

### Requirement: Failed refreshes retain last-known-good rates and never use hardcoded defaults
When a refresh fails due to network error, timeout, non-success HTTP status, missing `window.STBANK_RATES_DATA`, malformed JSON, missing or non-decimal fields, or non-positive rates or scales, the system SHALL surface a clear error, keep the current rates unchanged, and never substitute hardcoded fallback rates. If no valid rates exist, it SHALL report rates as unavailable rather than inventing values.

#### Scenario: Network timeout with previously fetched official rates
- **GIVEN** official rates were successfully loaded earlier and displayed
- **WHEN** a manual refresh times out
- **THEN** the displayed rates and last successful retrieval timestamp remain unchanged, an error is shown, and source status indicates the rates are no longer freshly refreshed (cached/stale indicator or retained source state)

#### Scenario: Malformed or restructured bank JSON
- **GIVEN** a response where `window.STBANK_RATES_DATA` is absent or `channels.cards.rates` is missing or malformed
- **WHEN** parsing fails
- **THEN** an extraction/format error is returned and previously held rates are preserved

#### Scenario: Non-positive bank rate or scale rejected
- **GIVEN** extracted RUB.buy or USD.sell is zero or negative, or a scale is zero or negative
- **WHEN** extracted values are validated
- **THEN** the retrieval is treated as failed and existing rates and timestamps are not overwritten

#### Scenario: Cold start with no rates and failed fetch
- **GIVEN** no previously stored rates and no manual rates entered
- **WHEN** the startup rate fetch fails
- **THEN** the app reports rates unavailable with the failure reason, shows no hardcoded rates, and does not display a numeric RUB top-up result

### Requirement: Manual rate override and restoration on refresh
Users SHALL be able to override both exchange rates manually. Manually entered rates SHALL be clearly labeled as manual (distinct from official and cached rates) and used in calculations until a successful refresh or further manual edit; a successful refresh SHALL replace manual rates with official bank card rates and restore official source status.

#### Scenario: User enters manual rates
- **GIVEN** official rates of S = 3.0610 and R = 0.03444 are active
- **WHEN** the user enters manual rates S = 3.10 and R = 0.0350
- **THEN** calculations immediately use the manual rates and the source indicator changes to manual

#### Scenario: Successful refresh overrides manual rates
- **GIVEN** manual rates are active
- **WHEN** a refresh succeeds
- **THEN** manual rates are replaced by the fetched official normalized card rates and source status becomes official

#### Scenario: Failed refresh keeps manual override active
- **GIVEN** manual rates are active
- **WHEN** a refresh fails
- **THEN** the manual rates remain active, the source status remains manual, and the refresh error is displayed

### Requirement: Cached rates are clearly distinguished from fresh official rates
Rates restored from local persistence from a prior session SHALL be labeled as cached until a refresh succeeds in the current session, and cached rates SHALL carry their original bank publication and last retrieval timestamps.

#### Scenario: Startup with persisted rates before fetch completes
- **GIVEN** persisted rates exist from a prior session
- **WHEN** the application starts and before a new fetch succeeds
- **THEN** calculations use the persisted rates, the source indicator shows cached, and both stored timestamps are shown
