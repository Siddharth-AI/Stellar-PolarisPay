use axum::{
    http::{header, HeaderValue, Method},
    routing::get,
    Router,
};
use polaris_backend::{
    config::AppConfig,
    indexer::EventIndexer,
    routes,
    rpc_client::SorobanRpcClient,
    state::AppState,
};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tower_http::cors::CorsLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("polaris_backend=debug,tower_http=info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config = AppConfig::from_env()?;
    info!("Initializing Stellar PolarisPay backend");
    info!(
        rpc_url = %config.rpc_url,
        contract_id = %config.contract_id,
        indexer_enabled = config.indexer_enabled,
        "Configuration loaded"
    );

    let state = AppState::new(config.clone());
    let rpc_client = SorobanRpcClient::new(config.rpc_url.clone());

    if config.indexer_enabled {
        let indexer = Arc::new(EventIndexer::new(
            rpc_client,
            state.store.clone(),
            config.contract_id.clone(),
            config.indexer_start_ledger,
            config.indexer_poll_interval_secs,
        ));
        indexer.start();
    } else {
        warn!("Soroban event indexer disabled; API will serve empty state");
    }

    let origins = config
        .cors_allowed_origins
        .iter()
        .map(|origin| {
            origin
                .parse::<HeaderValue>()
                .map_err(|_| anyhow::anyhow!("invalid CORS origin: {origin}"))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;

    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([Method::GET])
        .allow_headers([header::CONTENT_TYPE]);

    let app = Router::new()
        .route("/health", get(routes::health::health_check))
        .route("/metrics", get(routes::health::metrics))
        .route("/api/v1/escrows", get(routes::escrows::list_escrows))
        .route("/api/v1/escrows/:id", get(routes::escrows::get_escrow))
        .route(
            "/api/v1/escrows/:id/milestones",
            get(routes::milestones::list_milestones),
        )
        .route(
            "/api/v1/anchors/quote",
            get(routes::anchors::get_offramp_quote),
        )
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .layer(TimeoutLayer::new(Duration::from_secs(15)))
        .with_state(state);

    let addr: SocketAddr = format!("{}:{}", config.host, config.port).parse()?;
    info!("PolarisPay backend listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    info!("PolarisPay backend stopped");

    Ok(())
}

/// Resolves on Ctrl-C or SIGTERM so in-flight requests can drain.
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            warn!(%error, "Failed to install Ctrl-C handler");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                warn!(%error, "Failed to install SIGTERM handler");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    info!("Shutdown signal received, draining connections");
}
