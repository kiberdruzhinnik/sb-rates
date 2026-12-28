use std::{
    str::FromStr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};

use rust_decimal::Decimal;
use serde_json::{json, Value};
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_store::{Store, StoreExt};

use crate::{
    calculator,
    errors::{AppError, AppErrorPayload},
    models::{CalculateTopUpRequest, OfficialRates, SaveInputsRequest, SavedState, TopUpResult},
    rates,
};

const STORE_FILE: &str = "calculator-state.json";
const INPUTS_KEY: &str = "inputs";
const OFFICIAL_RATES_KEY: &str = "last_official_rates";
const OFFICIAL_RATES_URL: &str = "https://stbank.by/rates/";

pub struct AppState {
    pub http_client: reqwest::Client,
    pub last_good_official_rates: Mutex<Option<OfficialRates>>,
    pub refresh_in_flight: AtomicBool,
}

impl AppState {
    pub fn new(http_client: reqwest::Client) -> Self {
        Self {
            http_client,
            last_good_official_rates: Mutex::new(None),
            refresh_in_flight: AtomicBool::new(false),
        }
    }
}

struct RefreshGuard<'a>(&'a AtomicBool);

impl Drop for RefreshGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn parse_nonnegative_decimal(value: &Value) -> Option<String> {
    let text = value.as_str()?;
    let normalized = text.trim().replace(',', ".");
    let parsed = Decimal::from_str(&normalized).ok()?;
    (parsed >= Decimal::ZERO).then_some(text.to_owned())
}

fn valid_official_rates(rates: &OfficialRates) -> bool {
    let positive = |value: &str| {
        Decimal::from_str(value)
            .map(|decimal| decimal > Decimal::ZERO)
            .unwrap_or(false)
    };
    positive(&rates.usd_sell_per_unit)
        && positive(&rates.rub_buy_per_unit)
        && positive(&rates.usd_sell)
        && positive(&rates.usd_scale)
        && positive(&rates.rub_buy)
        && positive(&rates.rub_scale)
        && !rates.published_at.trim().is_empty()
        && !rates.retrieved_at.trim().is_empty()
}

fn merge_saved_inputs(existing: Value, request: &SaveInputsRequest) -> Value {
    let mut object = existing.as_object().cloned().unwrap_or_default();
    object.insert(
        "amount_usd".to_owned(),
        Value::String(request.amount_usd.clone()),
    );
    object.insert(
        "balance_byn".to_owned(),
        Value::String(request.balance_byn.clone()),
    );
    Value::Object(object)
}

fn state_from_values(inputs: Option<Value>, rates: Option<Value>) -> SavedState {
    let inputs = inputs.unwrap_or(Value::Null);
    let amount_usd = inputs.get("amount_usd").and_then(parse_nonnegative_decimal);
    let balance_byn = inputs
        .get("balance_byn")
        .and_then(parse_nonnegative_decimal);
    let last_official_rates = rates
        .and_then(|value| serde_json::from_value::<OfficialRates>(value).ok())
        .filter(valid_official_rates);
    SavedState {
        amount_usd,
        balance_byn,
        last_official_rates,
    }
}

fn save_official_rates<R: Runtime>(
    store: &Store<R>,
    rates: &OfficialRates,
) -> Result<(), AppError> {
    let serialized =
        serde_json::to_value(rates).map_err(|error| AppError::Persistence(error.to_string()))?;
    let old = store.get(OFFICIAL_RATES_KEY);
    store.set(OFFICIAL_RATES_KEY, serialized);
    if let Err(error) = store.save() {
        if let Some(old) = old {
            store.set(OFFICIAL_RATES_KEY, old);
        } else {
            store.delete(OFFICIAL_RATES_KEY);
        }
        let _ = store.save();
        return Err(AppError::Persistence(error.to_string()));
    }
    Ok(())
}

fn update_last_good_rates(
    current: &mut Option<OfficialRates>,
    fetched: Result<OfficialRates, AppError>,
) -> Result<OfficialRates, AppError> {
    let updated = fetched?;
    *current = Some(updated.clone());
    Ok(updated)
}

#[tauri::command]
pub fn load_saved_state(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SavedState, AppErrorPayload> {
    let store = app
        .store(STORE_FILE)
        .map_err(|error| AppError::Persistence(error.to_string()).payload())?;
    let saved = state_from_values(store.get(INPUTS_KEY), store.get(OFFICIAL_RATES_KEY));
    if let Some(rates) = &saved.last_official_rates {
        let mut current = state
            .last_good_official_rates
            .lock()
            .map_err(|_| AppError::Internal("rate state lock was poisoned".to_owned()).payload())?;
        *current = Some(rates.clone());
    }
    Ok(saved)
}

#[tauri::command]
pub fn save_state(app: AppHandle, request: SaveInputsRequest) -> Result<(), AppErrorPayload> {
    let store = app
        .store(STORE_FILE)
        .map_err(|error| AppError::Persistence(error.to_string()).payload())?;
    let current_inputs = store.get(INPUTS_KEY).unwrap_or_else(|| json!({}));
    let merged = merge_saved_inputs(current_inputs, &request);
    store.set(INPUTS_KEY, merged);
    store
        .save()
        .map_err(|error| AppError::Persistence(error.to_string()).payload())
}

#[tauri::command]
pub fn calculate_topup(request: CalculateTopUpRequest) -> Result<TopUpResult, AppErrorPayload> {
    calculator::calculate_topup(&request).map_err(|error| error.payload())
}

#[tauri::command]
pub async fn fetch_exchange_rates(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<OfficialRates, AppErrorPayload> {
    if state
        .refresh_in_flight
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err(AppError::RefreshInProgress.payload());
    }
    let _guard = RefreshGuard(&state.refresh_in_flight);
    let refreshed = rates::fetch_rates_from_bank(&state.http_client)
        .await
        .map_err(|error| error.payload())?;
    let store = app
        .store(STORE_FILE)
        .map_err(|error| AppError::Persistence(error.to_string()).payload())?;
    save_official_rates(&store, &refreshed).map_err(|error| error.payload())?;
    let mut current = state
        .last_good_official_rates
        .lock()
        .map_err(|_| AppError::Internal("rate state lock was poisoned".to_owned()).payload())?;
    update_last_good_rates(&mut current, Ok(refreshed)).map_err(|error| error.payload())
}

#[tauri::command]
pub fn open_official_rates_page(app: AppHandle) -> Result<(), AppErrorPayload> {
    app.opener()
        .open_url(OFFICIAL_RATES_URL, None::<String>)
        .map_err(|error| AppError::ExternalOpen(error.to_string()).payload())
}

#[cfg(test)]
mod tests {
    use super::{
        merge_saved_inputs, state_from_values, update_last_good_rates, valid_official_rates,
        OfficialRates, SaveInputsRequest,
    };
    use crate::errors::AppError;
    use serde_json::json;

    fn official_rates() -> OfficialRates {
        OfficialRates {
            usd_sell_per_unit: "3.061".to_owned(),
            rub_buy_per_unit: "0.03444".to_owned(),
            usd_sell: "3.0610".to_owned(),
            usd_scale: "1".to_owned(),
            rub_buy: "3.4440".to_owned(),
            rub_scale: "100".to_owned(),
            published_at: "bank-time".to_owned(),
            retrieved_at: "retrieved-time".to_owned(),
        }
    }

    #[test]
    fn saving_inputs_preserves_last_official_rates() {
        let request = SaveInputsRequest {
            amount_usd: "19".to_owned(),
            balance_byn: "7.03".to_owned(),
        };
        let original_rates = json!({ "usd_sell_per_unit": "3.061", "retrieved_at": "old" });
        let merged = merge_saved_inputs(
            json!({ "amount_usd": "1", "balance_byn": "2", "last_official_rates": original_rates }),
            &request,
        );
        assert_eq!(merged["amount_usd"], "19");
        assert_eq!(merged["balance_byn"], "7.03");
        assert_eq!(merged["last_official_rates"]["retrieved_at"], "old");
    }

    #[test]
    fn corrupted_state_fields_are_dropped_independently() {
        let saved = state_from_values(
            Some(json!({ "amount_usd": "19", "balance_byn": "not-money" })),
            Some(json!({ "usd_sell_per_unit": "0", "rub_buy_per_unit": "bad" })),
        );
        assert_eq!(saved.amount_usd.as_deref(), Some("19"));
        assert_eq!(saved.balance_byn, None);
        assert_eq!(saved.last_official_rates, None);
    }

    #[test]
    fn valid_rates_require_positive_values_and_timestamps() {
        let rates = official_rates();
        assert!(valid_official_rates(&rates));
        let mut invalid = rates;
        invalid.rub_scale = "0".to_owned();
        assert!(!valid_official_rates(&invalid));
    }

    #[test]
    fn failed_refresh_preserves_last_good_rates_and_timestamps() {
        let last_good = official_rates();
        let mut current = Some(last_good.clone());
        let result = update_last_good_rates(&mut current, Err(AppError::Timeout));
        assert!(matches!(result, Err(AppError::Timeout)));
        assert_eq!(current, Some(last_good));
    }
}
