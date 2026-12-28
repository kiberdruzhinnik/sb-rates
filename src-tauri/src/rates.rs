use std::str::FromStr;

use reqwest::{redirect, Client, Url};
use rust_decimal::Decimal;
use serde_json::Value;
use std::time::Duration;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

use crate::{calculator::normalize_rate, errors::AppError, models::OfficialRates};

const ASSIGNMENT: &[u8] = b"STBANK_RATES_DATA";
const RATES_URL: &str = "https://stbank.by/rates/";
const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

pub fn build_http_client() -> Result<Client, AppError> {
    Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("StatusBankTopUpCalculator/1.0")
        .redirect(redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 3 || !allowed_redirect(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|error| AppError::Http(error.to_string()))
}

fn allowed_redirect(url: &Url) -> bool {
    url.scheme() == "https"
        && matches!(url.host_str(), Some("stbank.by" | "www.stbank.by"))
        && url.port_or_known_default() == Some(443)
}

pub async fn fetch_rates_from_bank(client: &Client) -> Result<OfficialRates, AppError> {
    let response = client.get(RATES_URL).send().await.map_err(|error| {
        if error.is_timeout() {
            AppError::Timeout
        } else {
            AppError::Http(error.to_string())
        }
    })?;
    let status = response.status();
    if !status.is_success() {
        return Err(AppError::HttpStatus(status.as_u16()));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err(AppError::ResponseTooLarge);
    }

    let mut response = response;
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| {
        if error.is_timeout() {
            AppError::Timeout
        } else {
            AppError::Http(error.to_string())
        }
    })? {
        if body.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err(AppError::ResponseTooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    let html =
        String::from_utf8(body).map_err(|_| AppError::InvalidField("response UTF-8".to_owned()))?;
    let retrieved_at = OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|error| AppError::Internal(error.to_string()))?;
    parse_card_rates_from_html(&html, &retrieved_at)
}

fn is_identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

fn assignment_value_start(html: &[u8], token_start: usize, token_end: usize) -> Option<usize> {
    if token_start > 0 && is_identifier_byte(html[token_start - 1]) {
        return None;
    }
    if token_end < html.len() && is_identifier_byte(html[token_end]) {
        return None;
    }

    let mut before = token_start;
    while before > 0 && html[before - 1].is_ascii_whitespace() {
        before -= 1;
    }
    if before < 7 || &html[before - 7..before] != b"window." {
        return None;
    }
    if before > 7 && is_identifier_byte(html[before - 8]) {
        return None;
    }

    let mut cursor = token_end;
    while cursor < html.len() && html[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    if html.get(cursor) != Some(&b'=') {
        return None;
    }
    cursor += 1;
    if matches!(html.get(cursor), Some(b'=') | Some(b'>')) {
        return None;
    }
    while cursor < html.len() && html[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    (html.get(cursor) == Some(&b'{')).then_some(cursor)
}

fn extract_assigned_json(html: &str) -> Result<&str, AppError> {
    let bytes = html.as_bytes();
    let mut search_from = 0;
    while let Some(relative) = html[search_from..].find("STBANK_RATES_DATA") {
        let token_start = search_from + relative;
        let token_end = token_start + ASSIGNMENT.len();
        search_from = token_end;
        let Some(start) = assignment_value_start(bytes, token_start, token_end) else {
            continue;
        };

        let mut object_depth = 0usize;
        let mut array_depth = 0usize;
        let mut in_string = false;
        let mut escaped = false;
        for (offset, byte) in bytes[start..].iter().copied().enumerate() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if byte == b'\\' {
                    escaped = true;
                } else if byte == b'"' {
                    in_string = false;
                }
                continue;
            }
            match byte {
                b'"' => in_string = true,
                b'{' => object_depth += 1,
                b'}' => {
                    object_depth = object_depth.checked_sub(1).ok_or(AppError::MalformedJson)?;
                    if object_depth == 0 && array_depth == 0 {
                        return html
                            .get(start..=start + offset)
                            .ok_or(AppError::MalformedJson);
                    }
                }
                b'[' => array_depth += 1,
                b']' => {
                    array_depth = array_depth.checked_sub(1).ok_or(AppError::MalformedJson)?;
                }
                _ => {}
            }
        }
        return Err(AppError::MalformedJson);
    }
    Err(AppError::MissingAssignment)
}

fn field<'a>(value: &'a Value, path: &[&str]) -> Result<&'a Value, AppError> {
    path.iter().try_fold(value, |current, key| {
        current
            .get(*key)
            .ok_or_else(|| AppError::MissingField(path.join(".")))
    })
}

fn decimal(value: &Value, name: &str) -> Result<Decimal, AppError> {
    let text = match value {
        Value::String(value) => value.clone(),
        Value::Number(value) => value.to_string(),
        _ => return Err(AppError::InvalidField(name.to_owned())),
    };
    Decimal::from_str(text.trim()).map_err(|_| AppError::InvalidField(name.to_owned()))
}

pub fn parse_card_rates_from_html(
    html: &str,
    retrieved_at: &str,
) -> Result<OfficialRates, AppError> {
    let json = extract_assigned_json(html)?;
    let root: Value = serde_json::from_str(json).map_err(|_| AppError::MalformedJson)?;
    let rub_buy = decimal(
        field(&root, &["channels", "cards", "rates", "RUB", "buy"])?,
        "RUB.buy",
    )?;
    let rub_scale = decimal(
        field(&root, &["channels", "cards", "rates", "RUB", "scale"])?,
        "RUB.scale",
    )?;
    let usd_sell = decimal(
        field(&root, &["channels", "cards", "rates", "USD", "sell"])?,
        "USD.sell",
    )?;
    let usd_scale = decimal(
        field(&root, &["channels", "cards", "rates", "USD", "scale"])?,
        "USD.scale",
    )?;
    let published_at = field(&root, &["channels", "cards", "updatedAt"])?
        .as_str()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| AppError::InvalidField("channels.cards.updatedAt".to_owned()))?
        .to_owned();
    if rub_buy <= Decimal::ZERO || usd_sell <= Decimal::ZERO {
        return Err(AppError::InvalidRate(
            "bank rates must be positive".to_owned(),
        ));
    }

    let rub_buy_per_unit = normalize_rate(&rub_buy.to_string(), &rub_scale.to_string(), "RUB")?;
    let usd_sell_per_unit = normalize_rate(&usd_sell.to_string(), &usd_scale.to_string(), "USD")?;

    Ok(OfficialRates {
        usd_sell_per_unit: usd_sell_per_unit.to_string(),
        rub_buy_per_unit: rub_buy_per_unit.to_string(),
        usd_sell: usd_sell.to_string(),
        usd_scale: usd_scale.to_string(),
        rub_buy: rub_buy.to_string(),
        rub_scale: rub_scale.to_string(),
        published_at,
        retrieved_at: retrieved_at.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::parse_card_rates_from_html;
    use crate::errors::AppError;

    #[test]
    fn parses_card_rates_from_valid_html_and_ignores_other_channels() {
        let rates = parse_card_rates_from_html(
            include_str!("../tests/fixtures/valid-numeric.html"),
            "2026-12-27T12:00:00Z",
        )
        .unwrap();
        assert_eq!(rates.usd_sell_per_unit, "3.061");
        assert_eq!(rates.rub_buy_per_unit, "0.03444");
        assert_eq!(rates.published_at, "2026-12-27T10:00:00");
        assert_eq!(rates.retrieved_at, "2026-12-27T12:00:00Z");
        assert_eq!(rates.rub_buy, "3.4440");
        assert_eq!(rates.rub_scale, "100");
    }

    #[test]
    fn parses_string_encoded_rates_without_float_conversion() {
        let rates = parse_card_rates_from_html(
            include_str!("../tests/fixtures/valid-strings.html"),
            "retrieved",
        )
        .unwrap();
        assert_eq!(rates.usd_sell_per_unit, "3.061");
        assert_eq!(rates.rub_buy_per_unit, "0.03444");
    }

    #[test]
    fn normalizes_non_default_scales() {
        let rates = parse_card_rates_from_html(
            include_str!("../tests/fixtures/non-default-scales.html"),
            "retrieved",
        )
        .unwrap();
        assert_eq!(rates.usd_sell_per_unit, "3.061");
        assert_eq!(rates.rub_buy_per_unit, "0.03444");
    }

    #[test]
    fn braces_in_strings_and_trailing_script_do_not_end_json_scan() {
        let rates = parse_card_rates_from_html(
            include_str!("../tests/fixtures/braces-in-strings.html"),
            "retrieved",
        )
        .unwrap();
        assert_eq!(rates.rub_buy_per_unit, "0.03444");
    }

    #[test]
    fn malformed_and_missing_inputs_return_specific_error_codes() {
        let cases = [
            (
                include_str!("../tests/fixtures/missing-assignment.html"),
                "missing_assignment",
            ),
            (
                include_str!("../tests/fixtures/truncated-json.html"),
                "malformed_json",
            ),
            (
                include_str!("../tests/fixtures/missing-cards.html"),
                "missing_field",
            ),
            (
                include_str!("../tests/fixtures/missing-rub-scale.html"),
                "missing_field",
            ),
            (
                include_str!("../tests/fixtures/missing-updated-at.html"),
                "missing_field",
            ),
            (
                include_str!("../tests/fixtures/non-positive-rate.html"),
                "invalid_rate",
            ),
            (
                include_str!("../tests/fixtures/non-positive-scale.html"),
                "invalid_scale",
            ),
        ];
        for (html, expected_code) in cases {
            let error = parse_card_rates_from_html(html, "retrieved").unwrap_err();
            assert_eq!(
                error.payload().code,
                expected_code,
                "unexpected error: {error}"
            );
        }
    }

    #[test]
    fn assignment_like_comparisons_and_identifier_suffixes_are_ignored() {
        let html = "window.STBANK_RATES_DATA_EXTRA = {}; window.STBANK_RATES_DATA == {};";
        assert!(matches!(
            parse_card_rates_from_html(html, "retrieved"),
            Err(AppError::MissingAssignment)
        ));
    }
}
