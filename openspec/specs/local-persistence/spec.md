# local-persistence Specification

## Purpose

Defines local persistence and restoration of user inputs and last-known-good exchange rates and timestamps so the calculator reopens with prior context while keeping financial inputs private.

## Requirements

### Requirement: Persist last entered inputs and last good rates locally
The system SHALL persist locally: the last entered USD purchase amount, the last entered BYN balance, the last successfully retrieved official exchange rates (raw or normalized with their scale), the bank rate publication timestamp, and the last successful retrieval timestamp. Manual rate overrides SHALL NOT overwrite the stored last-successful official rates, and failed refreshes SHALL NOT overwrite stored rates or their timestamps.

#### Scenario: Inputs saved and official rates saved on success
- **GIVEN** the user enters 19 USD and 7.03 BYN and a refresh succeeds with official rates and timestamps
- **WHEN** state is persisted
- **THEN** both input amounts, the fetched official rates, the bank publication timestamp, and the last retrieval timestamp are stored locally

#### Scenario: Failed refresh does not clobber stored rates
- **GIVEN** last-good official rates and timestamps are already persisted
- **WHEN** a subsequent refresh fails
- **THEN** the previously persisted official rates, publication timestamp, and last successful retrieval timestamp remain unchanged

#### Scenario: Manual override does not overwrite persisted official rates
- **GIVEN** official rates are persisted
- **WHEN** the user edits rates manually and closes the app
- **THEN** stored rates for the next session remain the last successfully retrieved official rates (while input amounts are preserved)

### Requirement: Restore persisted state on application start
On startup, the system SHALL restore the persisted USD amount, BYN balance, official rates, publication timestamp, and last retrieval timestamp and immediately compute results from them while labeling restored rates as cached until a fresh fetch succeeds. If no persisted rates exist, inputs SHALL still be restored and the app SHALL await a successful fetch or manual rate entry without inventing rates.

#### Scenario: Full state restored on restart
- **GIVEN** previously persisted inputs of 19 USD and 7.03 BYN and official rates S = 3.0610 and R = 0.03444 with stored timestamps
- **WHEN** the application restarts and before network refresh finishes
- **THEN** inputs are pre-filled with 19 and 7.03, results are computed from restored rates, and those rates are labeled cached with the stored timestamps

#### Scenario: First launch with empty storage
- **GIVEN** no previously saved state exists
- **WHEN** the application starts
- **THEN** input fields use safe defaults (such as empty or zero amounts) and no fake or hardcoded exchange rates are presented as real rates

### Requirement: Privacy of financial inputs and resilient local storage
Purchase amounts and card balances SHALL be stored only on the local device and SHALL NEVER be included in outbound HTTP requests, URLs, headers, or logs sent to external services. Missing, unreadable, or corrupted local state SHALL be handled gracefully by falling back to defaults and allowing a fresh rate fetch, without crashing or blocking startup.

#### Scenario: Outbound rate request contains no user amounts
- **GIVEN** user amounts 19 USD and 7.03 BYN are stored and displayed
- **WHEN** exchange rates are fetched
- **THEN** the HTTP request to StatusBank contains no purchase amount or balance in its URL, query parameters, or body

#### Scenario: Corrupted persisted state ignored safely
- **GIVEN** persisted state contains invalid types or unparseable numbers
- **WHEN** saved state is loaded at startup
- **THEN** corrupted fields fall back to safe defaults, the app remains functional, and startup rate retrieval still runs
