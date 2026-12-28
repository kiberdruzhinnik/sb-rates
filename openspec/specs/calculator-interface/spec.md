# calculator-interface Specification

## Purpose

Defines the compact, accessible, cross-platform desktop user interface for entering amounts and rates, viewing and copying top-up results, and understanding rate freshness and source status.

## Requirements

### Requirement: Primary inputs and calculated result display
The interface SHALL provide inputs for USD purchase amount and existing BYN balance, and SHALL display purchase cost in BYN, additional BYN required, minimum RUB top-up (2 decimals), and a visually prominent whole-RUB top-up. Zero top-up states SHALL show 0 values clearly.

#### Scenario: Standard calculation rendered
- **GIVEN** official rates S = 3.0610 and R = 0.03444
- **WHEN** the user enters 19 USD and 7.03 BYN
- **THEN** the interface displays 58.16 BYN purchase cost, 51.13 BYN additional required, 1,484.62 RUB minimum top-up, and a prominent 1,485 RUB whole top-up

#### Scenario: Sufficient balance displayed
- **GIVEN** existing balance covers the rounded purchase cost
- **WHEN** results are displayed
- **THEN** required RUB and whole-RUB values are shown as 0 with additional BYN shown as 0

### Requirement: Immediate recalculation on input or rate changes
The interface SHALL recalculate results immediately whenever the purchase amount, balance, or any exchange rate changes, routing monetary calculations through the native backend and ensuring displayed results correspond to the latest entered values.

#### Scenario: Rapid consecutive input edits
- **GIVEN** the user types several characters quickly into the USD amount field
- **WHEN** asynchronous calculation responses arrive out of order
- **THEN** only the result matching the latest inputs remains displayed

#### Scenario: Rate edit updates results without refresh
- **GIVEN** valid purchase amount and balance are present
- **WHEN** the user edits an exchange rate field
- **THEN** results update immediately and the rate source status switches to manual

### Requirement: Decimal comma and decimal point input support
Numeric input fields SHALL accept both `.` and `,` as the decimal separator (for example `7,03` and `7.03`), normalizing them for calculation without corrupting the user's typing, and SHALL show inline validation feedback for negative or non-numeric entries without displaying misleading top-up figures.

#### Scenario: Comma decimal entry
- **GIVEN** the balance field accepts user input
- **WHEN** the user types `7,03`
- **THEN** the value is interpreted as 7.03 BYN in calculations and the same result is produced as by typing `7.03`

#### Scenario: Invalid or negative input feedback
- **GIVEN** the user enters a negative number or non-numeric text
- **WHEN** input is validated
- **THEN** an accessible error indication is shown for the field and stale numeric top-up outputs are suppressed or clearly marked invalid

### Requirement: Editable exchange rates with clear unit basis
The interface SHALL allow editing both exchange rates and SHALL clearly label their denomination basis (BYN per 1 USD and BYN per stated RUB scale such as 100 RUB, or normalized BYN per 1 RUB with explicit unit label) so manual entries are unambiguous.

#### Scenario: Manual rate unit clarity
- **GIVEN** the user views the exchange rate fields
- **WHEN** rates are official or being edited manually
- **THEN** each rate field's label states the currency pair and denomination unit or scale (for example BYN per 1 USD and BYN per 100 RUB), matching the values used in calculation

### Requirement: Rate source status, timestamps, refresh control, and official link
The interface SHALL display rate source status (official, cached, or manual), the bank rate publication timestamp, the last successful retrieval timestamp, a manual refresh button with an in-progress state, and a visible link to `https://stbank.by/rates/` that opens externally. Refresh failures SHALL show a non-blocking visible error message while keeping current rates and results visible when valid rates exist.

#### Scenario: Cached-to-official transition after refresh
- **GIVEN** cached rates from a previous session are displayed with cached status
- **WHEN** manual refresh succeeds
- **THEN** source status changes to official and the last successful retrieval and publication timestamps update

#### Scenario: Link opens official rate page externally
- **GIVEN** the user activates the StatusBank rates link
- **WHEN** the link is opened
- **THEN** `https://stbank.by/rates/` opens in the user's external browser and no remote script is loaded into the app WebView

### Requirement: Copy whole-RUB result to clipboard
The interface SHALL provide a copy-to-clipboard button for the top-up result that copies the required whole-RUB top-up amount and gives confirmation feedback; the button SHALL be disabled or non-actionable when no valid top-up result is currently available.

#### Scenario: Copy valid result
- **GIVEN** whole RUB top-up is 1485 RUB
- **WHEN** the user clicks copy
- **THEN** `1485` is placed on the clipboard and confirmation feedback is shown

#### Scenario: Copy unavailable when rates missing
- **GIVEN** no valid exchange rates are available
- **WHEN** the interface renders results area
- **THEN** copy action is disabled or shows that there is no result to copy

### Requirement: Compact responsive theme-aware accessible layout
The interface SHALL be compact, modern, and usable in a compact desktop window and when resized, SHALL support system light and dark themes, and SHALL support logical keyboard navigation, visible focus states, and accessible labels for all interactive controls.

#### Scenario: Compact window resizing
- **GIVEN** the application window is resized to a small desktop size
- **WHEN** the layout reflows
- **THEN** primary inputs, prominent RUB result, copy button, refresh button, and editable rates remain reachable and usable without overlapping text

#### Scenario: System theme change
- **GIVEN** the operating system switches between light and dark appearance
- **WHEN** the theme preference changes
- **THEN** the interface switches to match with readable contrast

#### Scenario: Keyboard-only operation
- **GIVEN** a user navigates without a mouse
- **WHEN** pressing Tab and Shift+Tab
- **THEN** focus moves in a logical order through inputs, refresh, copy, and link controls with visible focus indicators and programmatic labels announced by assistive technology
