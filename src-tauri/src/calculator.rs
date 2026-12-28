use std::str::FromStr;

use rust_decimal::Decimal;

use crate::{
    errors::AppError,
    models::{CalculateTopUpRequest, TopUpResult},
};

fn parse_amount(value: &str, name: &str) -> Result<Decimal, AppError> {
    let amount = Decimal::from_str(value.trim())
        .map_err(|_| AppError::InvalidAmount(format!("{name} must be a decimal number")))?;
    if amount < Decimal::ZERO {
        return Err(AppError::InvalidAmount(format!(
            "{name} cannot be negative"
        )));
    }
    Ok(amount)
}

fn parse_rate(value: &str, name: &str) -> Result<Decimal, AppError> {
    let rate = Decimal::from_str(value.trim())
        .map_err(|_| AppError::InvalidRate(format!("{name} must be a decimal number")))?;
    if rate <= Decimal::ZERO {
        return Err(AppError::InvalidRate(format!("{name} must be positive")));
    }
    Ok(rate)
}

pub fn ceil_2(value: Decimal) -> Result<Decimal, AppError> {
    let scaled = value
        .checked_mul(Decimal::from(100))
        .ok_or(AppError::Overflow)?;
    Ok(scaled.ceil() / Decimal::from(100))
}

pub fn normalize_rate(quote: &str, scale: &str, name: &str) -> Result<Decimal, AppError> {
    let quote = parse_rate(quote, name)?;
    let scale = Decimal::from_str(scale.trim())
        .map_err(|_| AppError::InvalidScale(format!("{name} scale must be a decimal number")))?;
    if scale <= Decimal::ZERO {
        return Err(AppError::InvalidScale(format!(
            "{name} scale must be positive"
        )));
    }
    Ok(quote
        .checked_div(scale)
        .ok_or(AppError::Overflow)?
        .normalize())
}

pub fn calculate_topup(request: &CalculateTopUpRequest) -> Result<TopUpResult, AppError> {
    let amount_usd = parse_amount(&request.amount_usd, "USD amount")?;
    let balance_byn = parse_amount(&request.balance_byn, "BYN balance")?;
    let rate_usd_byn = parse_rate(&request.rate_usd_byn, "USD rate")?;
    let rate_rub_byn = parse_rate(&request.rate_rub_byn, "RUB rate")?;

    let purchase_cost_byn = ceil_2(
        amount_usd
            .checked_mul(rate_usd_byn)
            .ok_or(AppError::Overflow)?,
    )?;
    let required_byn = (purchase_cost_byn - balance_byn).max(Decimal::ZERO);
    let required_rub = if required_byn.is_zero() {
        Decimal::ZERO
    } else {
        ceil_2(
            required_byn
                .checked_div(rate_rub_byn)
                .ok_or(AppError::Overflow)?,
        )?
    };
    let required_whole_rub = required_rub.ceil();

    Ok(TopUpResult {
        purchase_cost_byn: format!("{purchase_cost_byn:.2}"),
        required_byn: format!("{required_byn:.2}"),
        required_rub: format!("{required_rub:.2}"),
        required_whole_rub: required_whole_rub.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::{calculate_topup, normalize_rate};
    use crate::{errors::AppError, models::CalculateTopUpRequest};

    fn request(
        amount: &str,
        balance: &str,
        usd_rate: &str,
        rub_rate: &str,
    ) -> CalculateTopUpRequest {
        CalculateTopUpRequest {
            amount_usd: amount.to_owned(),
            balance_byn: balance.to_owned(),
            rate_usd_byn: usd_rate.to_owned(),
            rate_rub_byn: rub_rate.to_owned(),
        }
    }

    #[test]
    fn acceptance_example() {
        let result = calculate_topup(&request("19", "7.03", "3.0610", "0.03444")).unwrap();
        assert_eq!(result.purchase_cost_byn, "58.16");
        assert_eq!(result.required_byn, "51.13");
        assert_eq!(result.required_rub, "1484.62");
        assert_eq!(result.required_whole_rub, "1485");
    }

    #[test]
    fn zero_balance_requires_full_purchase() {
        let result = calculate_topup(&request("10", "0", "3", "0.03")).unwrap();
        assert_eq!(result.purchase_cost_byn, "30.00");
        assert_eq!(result.required_byn, "30.00");
        assert_eq!(result.required_rub, "1000.00");
        assert_eq!(result.required_whole_rub, "1000");
    }

    #[test]
    fn sufficient_or_equal_balance_requires_no_top_up() {
        for balance in ["31.00", "30.61"] {
            let result = calculate_topup(&request("10", balance, "3.0610", "0.03444")).unwrap();
            assert_eq!(result.required_byn, "0.00");
            assert_eq!(result.required_rub, "0.00");
            assert_eq!(result.required_whole_rub, "0");
        }
    }

    #[test]
    fn zero_purchase_has_zero_cost_and_top_up() {
        let result = calculate_topup(&request("0", "7.03", "3.0610", "0.03444")).unwrap();
        assert_eq!(result.purchase_cost_byn, "0.00");
        assert_eq!(result.required_byn, "0.00");
        assert_eq!(result.required_rub, "0.00");
        assert_eq!(result.required_whole_rub, "0");
    }

    #[test]
    fn invalid_amounts_are_rejected() {
        assert!(matches!(
            calculate_topup(&request("-1", "0", "3", "0.03")),
            Err(AppError::InvalidAmount(_))
        ));
        assert!(matches!(
            calculate_topup(&request("10", "-0.01", "3", "0.03")),
            Err(AppError::InvalidAmount(_))
        ));
        assert!(matches!(
            calculate_topup(&request("not-a-number", "0", "3", "0.03")),
            Err(AppError::InvalidAmount(_))
        ));
        assert!(matches!(
            calculate_topup(&request("10", "abc", "3", "0.03")),
            Err(AppError::InvalidAmount(_))
        ));
    }

    #[test]
    fn invalid_rates_are_rejected() {
        for (usd, rub) in [("0", "0.03"), ("-3", "0.03"), ("3", "0"), ("3", "-0.03")] {
            assert!(matches!(
                calculate_topup(&request("10", "0", usd, rub)),
                Err(AppError::InvalidRate(_))
            ));
        }
    }

    #[test]
    fn monetary_rounding_is_conservative() {
        let purchase = calculate_topup(&request("1", "0", "3.0001", "1")).unwrap();
        assert_eq!(purchase.purchase_cost_byn, "3.01");

        let division = calculate_topup(&request("1", "2.00", "3", "0.03")).unwrap();
        assert_eq!(division.required_rub, "33.34");
        assert_eq!(division.required_whole_rub, "34");

        let exact = calculate_topup(&request("10", "0", "3", "0.03")).unwrap();
        assert_eq!(exact.required_rub, "1000.00");
        assert_eq!(exact.required_whole_rub, "1000");
    }

    #[test]
    fn denomination_scales_normalize_to_per_unit_rates() {
        let usd_rate = normalize_rate("306.10", "100", "USD").unwrap();
        let rub_rate = normalize_rate("0.3444", "10", "RUB").unwrap();
        assert_eq!(usd_rate.to_string(), "3.061");
        assert_eq!(rub_rate.to_string(), "0.03444");
        let result = calculate_topup(&request(
            "10",
            "0",
            &usd_rate.to_string(),
            &rub_rate.to_string(),
        ))
        .unwrap();
        assert_eq!(result.purchase_cost_byn, "30.61");
        assert_eq!(result.required_rub, "888.80");
        assert_eq!(result.required_whole_rub, "889");
    }

    #[test]
    fn invalid_scales_are_rejected() {
        assert!(matches!(
            normalize_rate("1", "0", "RUB"),
            Err(AppError::InvalidScale(_))
        ));
        assert!(matches!(
            normalize_rate("1", "-1", "RUB"),
            Err(AppError::InvalidScale(_))
        ));
        assert!(matches!(
            normalize_rate("1", "bad", "RUB"),
            Err(AppError::InvalidScale(_))
        ));
    }
}
