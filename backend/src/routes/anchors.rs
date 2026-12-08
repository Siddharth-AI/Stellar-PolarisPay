use crate::error::{ApiError, ApiResult};
use axum::{extract::Query, Json};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Deserialize)]
pub struct OffRampQuoteQuery {
    pub source_asset: String,
    pub dest_currency: String,
    pub amount: f64,
}

#[derive(Serialize)]
pub struct AnchorQuote {
    pub anchor_domain: String,
    pub source_asset: String,
    pub dest_currency: String,
    pub source_amount: f64,
    pub dest_amount: f64,
    pub exchange_rate: f64,
    pub estimated_fee_usd: f64,
    pub eta_seconds: u32,
    pub sep24_interactive_url: String,
    /// Always true in this build: rates are hardcoded development fixtures.
    pub indicative: bool,
    pub disclaimer: String,
}

/// Returns an indicative fiat off-ramp quote.
///
/// The rates below are static development fixtures, not live anchor quotes.
/// A production deployment must fetch a real SEP-38 quote from the anchor
/// before presenting a price to a user.
pub async fn get_offramp_quote(
    Query(query): Query<OffRampQuoteQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    if !query.amount.is_finite() || query.amount <= 0.0 {
        return Err(ApiError::bad_request(
            "amount must be a finite positive number",
        ));
    }
    if query.source_asset.trim().is_empty() {
        return Err(ApiError::bad_request("source_asset is required"));
    }

    let (rate, domain) = match query.dest_currency.to_uppercase().as_str() {
        "NGN" => (1650.0, "cowrie.exchange"),
        "BRL" => (5.85, "anclap.com"),
        "KES" => (130.0, "clickpesa.com"),
        "EUR" => (0.92, "tempo.eu.com"),
        _ => {
            return Err(ApiError::bad_request(
                "unsupported destination currency; expected one of NGN, BRL, KES, EUR",
            ))
        }
    };

    let fee = 0.50;
    let net_amount = (query.amount - fee).max(0.0);
    let quote = AnchorQuote {
        anchor_domain: domain.to_string(),
        source_asset: query.source_asset.to_uppercase(),
        dest_currency: query.dest_currency.to_uppercase(),
        source_amount: query.amount,
        dest_amount: net_amount * rate,
        exchange_rate: rate,
        estimated_fee_usd: fee,
        eta_seconds: 15,
        sep24_interactive_url: format!(
            "https://{}/sep24/interactive?asset=USDC&amount={}",
            domain, query.amount
        ),
        indicative: true,
        disclaimer: "Indicative development rate. Confirm the final quote with the anchor."
            .to_string(),
    };

    Ok(Json(json!({ "status": "success", "quote": quote })))
}
