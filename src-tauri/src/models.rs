use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct OfficialRates {
    pub usd_sell_per_unit: String,
    pub rub_buy_per_unit: String,
    pub usd_sell: String,
    pub usd_scale: String,
    pub rub_buy: String,
    pub rub_scale: String,
    pub published_at: String,
    pub retrieved_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CalculateTopUpRequest {
    pub amount_usd: String,
    pub balance_byn: String,
    pub rate_usd_byn: String,
    pub rate_rub_byn: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct TopUpResult {
    pub purchase_cost_byn: String,
    pub required_byn: String,
    pub required_rub: String,
    pub required_whole_rub: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SaveInputsRequest {
    pub amount_usd: String,
    pub balance_byn: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct SavedState {
    pub amount_usd: Option<String>,
    pub balance_byn: Option<String>,
    pub last_official_rates: Option<OfficialRates>,
}
