use anyhow::{bail, Context, Result};
use std::env;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub port: u16,
    pub host: String,
    pub rpc_url: String,
    pub contract_id: String,
    pub network_passphrase: String,
    /// Exact origins allowed to call the API. Never a wildcard.
    pub cors_allowed_origins: Vec<String>,
    pub indexer_enabled: bool,
    pub indexer_start_ledger: u32,
    pub indexer_poll_interval_secs: u64,
}

impl AppConfig {
    /// Reads configuration from the environment and validates it.
    ///
    /// Invalid values fail startup instead of falling back to defaults, since
    /// a backend pointed at the wrong contract would serve misleading data.
    pub fn from_env() -> Result<Self> {
        let port: u16 = env::var("PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse()
            .context("PORT must be a valid u16")?;

        let host = env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let rpc_url =
            env::var("STELLAR_RPC_URL").unwrap_or_else(|_| "https://soroban-testnet.stellar.org".to_string());
        let parsed_rpc = reqwest::Url::parse(&rpc_url)
            .with_context(|| format!("STELLAR_RPC_URL is not a valid URL: {rpc_url}"))?;
        if !matches!(parsed_rpc.scheme(), "http" | "https") {
            bail!("STELLAR_RPC_URL must use http or https");
        }

        let contract_id = env::var("POLARIS_CONTRACT_ID").unwrap_or_default();
        let indexer_enabled = parse_bool(env::var("INDEXER_ENABLED").ok().as_deref(), true)?;

        if indexer_enabled {
            validate_contract_id(&contract_id)?;
        } else if !contract_id.is_empty() {
            validate_contract_id(&contract_id)?;
        }

        // 0 means "start near the chain tip"; the indexer resolves it via RPC.
        let indexer_start_ledger = env::var("INDEXER_START_LEDGER")
            .unwrap_or_else(|_| "0".to_string())
            .parse()
            .context("INDEXER_START_LEDGER must be a ledger sequence number")?;

        let indexer_poll_interval_secs = env::var("INDEXER_POLL_INTERVAL_SECS")
            .unwrap_or_else(|_| "5".to_string())
            .parse::<u64>()
            .context("INDEXER_POLL_INTERVAL_SECS must be a positive integer")?
            .max(1);

        let cors_allowed_origins = env::var("CORS_ALLOWED_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:3000".to_string())
            .split(',')
            .map(str::trim)
            .filter(|origin| !origin.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>();

        Ok(Self {
            port,
            host,
            rpc_url,
            contract_id,
            network_passphrase: env::var("STELLAR_NETWORK_PASSPHRASE")
                .unwrap_or_else(|_| "Test SDF Network ; September 2015".to_string()),
            cors_allowed_origins,
            indexer_enabled,
            indexer_start_ledger,
            indexer_poll_interval_secs,
        })
    }
}

fn parse_bool(value: Option<&str>, default: bool) -> Result<bool> {
    match value {
        None => Ok(default),
        Some("true" | "1" | "yes") => Ok(true),
        Some("false" | "0" | "no") => Ok(false),
        Some(other) => bail!("expected a boolean value, got {other:?}"),
    }
}

/// Soroban contract IDs are 56-character StrKey strings starting with `C`.
fn validate_contract_id(contract_id: &str) -> Result<()> {
    if contract_id.is_empty() {
        bail!("POLARIS_CONTRACT_ID is required when the indexer is enabled");
    }
    if contract_id.len() != 56 || !contract_id.starts_with('C') {
        bail!("POLARIS_CONTRACT_ID must be a 56-character contract StrKey starting with C");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_contract_id;

    #[test]
    fn contract_id_validation_rejects_bad_values() {
        assert!(validate_contract_id("").is_err());
        assert!(validate_contract_id("GABC").is_err());
        assert!(validate_contract_id(&format!("G{}", "A".repeat(55))).is_err());
        assert!(validate_contract_id(&format!("C{}", "A".repeat(55))).is_ok());
    }
}
