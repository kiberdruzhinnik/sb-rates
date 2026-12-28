# topup-calculation Specification

## Purpose

Defines exact, conservative monetary calculations that convert a USD purchase and existing BYN card balance into the minimum RUB top-up required using bank card exchange rates.

## Requirements

### Requirement: Exact decimal top-up calculation
The system SHALL compute top-up amounts using base-10 decimal arithmetic (never binary floating-point) on normalized per-unit rates S (BYN per 1 USD) and R (BYN per 1 RUB). For USD amount U and BYN balance B: purchase_cost_byn = ceil_2(U × S), required_byn = max(0, purchase_cost_byn − B), required_rub = ceil_2(required_byn / R), and required_whole_rub = ceil(required_rub), where ceil_2 rounds up to 2 decimal places.

#### Scenario: Bank reference acceptance example
- **GIVEN** purchase amount U = 19 USD, balance B = 7.03 BYN, RUB buy 3.4440 BYN per 100 RUB (R = 0.03444), and USD sell 3.0610 BYN per 1 USD (S = 3.0610)
- **WHEN** the top-up is calculated
- **THEN** purchase cost is 58.16 BYN, additional BYN required is 51.13 BYN, minimum RUB top-up is 1484.62 RUB, and whole RUB top-up is 1485 RUB

### Requirement: Sufficient balance and zero purchase produce zero top-up
The system SHALL return zero additional BYN, zero minimum RUB, and zero whole RUB whenever the existing BYN balance covers the rounded purchase cost or the purchase amount is zero, provided inputs are valid.

#### Scenario: Existing BYN balance covers the purchase
- **GIVEN** U = 10 USD, S = 3.0610 BYN per USD, and B = 31.00 BYN
- **WHEN** the top-up is calculated
- **THEN** purchase cost is 30.61 BYN and additional BYN, minimum RUB, and whole RUB are all 0

#### Scenario: Existing BYN balance exactly equals rounded purchase cost
- **GIVEN** U = 19 USD, S = 3.0610 BYN per USD, and B = 58.16 BYN
- **WHEN** the top-up is calculated
- **THEN** required BYN and both RUB top-up values are 0

#### Scenario: Zero purchase amount
- **GIVEN** U = 0 USD and B = 7.03 BYN with positive exchange rates
- **WHEN** the top-up is calculated
- **THEN** purchase cost, additional BYN, minimum RUB, and whole RUB are all 0

#### Scenario: Zero balance requires funding the full purchase
- **GIVEN** U = 10 USD, B = 0 BYN, S = 3.00 BYN per USD, and R = 0.03 BYN per RUB
- **WHEN** the top-up is calculated
- **THEN** purchase cost and additional BYN are 30.00 BYN, minimum RUB is 1000.00 RUB, and whole RUB is 1000 RUB

### Requirement: Conservative upward rounding
The system SHALL round monetary conversions up (ceiling) to 2 decimal places for BYN cost and RUB minimum so that rounding never leaves the card with insufficient funds, and SHALL round the minimum RUB amount up to the next whole integer.

#### Scenario: Purchase cost rounds up rather than half-up or down
- **GIVEN** U = 1 USD and S = 3.0001 BYN per USD
- **WHEN** purchase cost is computed
- **THEN** purchase cost is 3.01 BYN

#### Scenario: Non-terminating RUB division rounds up conservatively
- **GIVEN** required BYN of 1.00 and R = 0.03 BYN per RUB
- **WHEN** minimum and whole RUB amounts are computed
- **THEN** minimum RUB is 33.34 RUB and whole RUB is 34 RUB

#### Scenario: Exact whole RUB is not increased by whole-unit ceiling
- **GIVEN** required BYN of 30.00 and R = 0.03 BYN per RUB
- **WHEN** minimum and whole RUB amounts are computed
- **THEN** minimum RUB is 1000.00 and whole RUB is 1000

### Requirement: Denomination multipliers are normalized
The system SHALL normalize bank card quotes into per-unit rates by dividing each quoted rate by its own positive scale multiplier (S = USD.sell / USD.scale and R = RUB.buy / RUB.scale) and SHALL reject zero or negative scale multipliers.

#### Scenario: Non-default denomination scales
- **GIVEN** USD sell of 306.10 BYN per 100 USD and RUB buy of 0.3444 BYN per 10 RUB
- **WHEN** rates are normalized and applied to U = 10 USD and B = 0 BYN
- **THEN** S is 3.0610 and R is 0.03444, yielding purchase cost 30.61 BYN, minimum RUB 888.80 RUB, and whole RUB 889 RUB

### Requirement: Invalid or negative monetary inputs are rejected
The system SHALL reject negative, non-finite, unparseable, or out-of-range purchase amounts and balances with a validation error instead of computing a top-up result.

#### Scenario: Negative purchase amount
- **GIVEN** U = -1 USD, B = 0 BYN, and positive rates
- **WHEN** calculation is requested
- **THEN** the system returns an input validation error and no top-up figures

#### Scenario: Negative card balance
- **GIVEN** U = 10 USD, B = -0.01 BYN, and positive rates
- **WHEN** calculation is requested
- **THEN** the system returns an input validation error and no top-up figures

### Requirement: Invalid exchange rates are rejected
The system SHALL reject zero or negative normalized exchange rates S or R (and zero or negative denomination multipliers) with a rate validation error and SHALL NOT substitute fallback or hardcoded rates.

#### Scenario: Zero or negative RUB rate prevents division
- **GIVEN** U = 10 USD, B = 0 BYN, S = 3.00, and R = 0 or negative
- **WHEN** calculation is requested
- **THEN** the system returns an exchange-rate validation error and no RUB figures

#### Scenario: Non-positive USD rate
- **GIVEN** U = 10 USD and S = 0 or negative
- **WHEN** calculation is requested
- **THEN** the system returns an exchange-rate validation error
