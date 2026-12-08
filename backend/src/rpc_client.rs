use anyhow::{anyhow, bail, Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcEventResponse {
    pub id: String,
    pub paging_token: Option<String>,
    pub topic: Vec<String>,
    pub value: Value,
    pub ledger: u64,
}

#[derive(Clone, Debug)]
pub struct EventsPage {
    pub events: Vec<RpcEventResponse>,
    pub latest_ledger: u32,
}

#[derive(Clone, Debug)]
pub struct SorobanRpcClient {
    client: Client,
    rpc_url: String,
}

impl SorobanRpcClient {
    pub fn new(rpc_url: String) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { client, rpc_url }
    }

    async fn call(&self, method: &str, params: Option<Value>) -> Result<Value> {
        let payload = match params {
            Some(params) => json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": method,
                "params": params,
            }),
            None => json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": method,
            }),
        };

        let response = self
            .client
            .post(&self.rpc_url)
            .json(&payload)
            .send()
            .await
            .with_context(|| format!("Soroban RPC {method} request failed"))?
            .error_for_status()
            .with_context(|| format!("Soroban RPC {method} returned an HTTP error"))?;

        let body: Value = response
            .json()
            .await
            .with_context(|| format!("Soroban RPC {method} returned invalid JSON"))?;

        extract_result(body)
    }

    pub async fn get_health(&self) -> Result<bool> {
        let result = self.call("getHealth", None).await?;
        Ok(result["status"].as_str() == Some("healthy"))
    }

    pub async fn get_latest_ledger(&self) -> Result<u32> {
        let result = self.call("getLatestLedger", None).await?;
        result["sequence"]
            .as_u64()
            .map(|sequence| sequence as u32)
            .ok_or_else(|| anyhow!("getLatestLedger response missing sequence"))
    }

    pub async fn get_events(
        &self,
        start_ledger: u32,
        contract_ids: &[String],
    ) -> Result<EventsPage> {
        let result = self
            .call(
                "getEvents",
                Some(json!({
                    "startLedger": start_ledger,
                    "filters": [{ "type": "contract", "contractIds": contract_ids }],
                    "limit": 100,
                })),
            )
            .await?;
        parse_events(result)
    }
}

/// Unwraps a JSON-RPC result, converting protocol errors into `anyhow` errors.
fn extract_result(body: Value) -> Result<Value> {
    if let Some(error) = body.get("error") {
        let code = error["code"].as_i64().unwrap_or_default();
        let message = error["message"].as_str().unwrap_or("unknown RPC error");
        bail!("Soroban RPC error {code}: {message}");
    }
    body.get("result")
        .cloned()
        .ok_or_else(|| anyhow!("Soroban RPC response missing result"))
}

fn parse_events(result: Value) -> Result<EventsPage> {
    let latest_ledger = result["latestLedger"]
        .as_u64()
        .map(|ledger| ledger as u32)
        .ok_or_else(|| anyhow!("getEvents response missing latestLedger"))?;

    let events_value = result["events"]
        .as_array()
        .ok_or_else(|| anyhow!("getEvents response missing events array"))?;

    let events = events_value
        .iter()
        .map(|event| {
            serde_json::from_value::<RpcEventResponse>(event.clone())
                .map_err(|error| anyhow!("malformed Soroban event: {error}"))
        })
        .collect::<Result<Vec<_>>>()?;

    Ok(EventsPage {
        events,
        latest_ledger,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_rpc_errors() {
        let error = extract_result(json!({
            "jsonrpc": "2.0",
            "error": { "code": -32602, "message": "invalid startLedger" },
        }))
        .unwrap_err();
        assert!(error.to_string().contains("invalid startLedger"));
    }

    #[test]
    fn parses_event_pages() {
        let page = parse_events(json!({
            "latestLedger": 42,
            "events": [{
                "id": "0001",
                "pagingToken": "token-1",
                "topic": ["AAA", "BBB"],
                "value": { "xdr": "..." },
                "ledger": 41,
            }],
        }))
        .unwrap();

        assert_eq!(page.latest_ledger, 42);
        assert_eq!(page.events.len(), 1);
        assert_eq!(page.events[0].paging_token.as_deref(), Some("token-1"));
        assert_eq!(page.events[0].ledger, 41);
    }

    #[test]
    fn rejects_malformed_event_pages() {
        assert!(parse_events(json!({ "latestLedger": 1 })).is_err());
        assert!(parse_events(json!({ "events": [] })).is_err());
        assert!(parse_events(json!({
            "latestLedger": 1,
            "events": [{ "ledger": 1 }],
        }))
        .is_err());
    }
}
