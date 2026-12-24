use amine_backend::{build_app, config::AppConfig, state::AppState};
use sqlx::postgres::PgPoolOptions;
use std::time::Duration;
use tokio::net::TcpListener;
use tracing_subscriber::{EnvFilter, fmt};

#[tokio::main]
async fn main() {
    fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("amine_backend=info,tower_http=info")),
        )
        .init();

    let config = AppConfig::from_env();

    let pool = PgPoolOptions::new()
        .max_connections(16)
        .acquire_timeout(Duration::from_secs(5))
        .connect(&config.database_url)
        .await
        .expect("failed to connect to PostgreSQL");

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("failed to run SQLx migrations");

    let redis_conn = match &config.redis_url {
        Some(url) => {
            let client = redis::Client::open(url.as_str()).expect("invalid REDIS_URL");
            let conn = redis::aio::ConnectionManager::new(client)
                .await
                .expect("failed to connect to Redis");
            tracing::info!("connected to Redis session store");
            Some(conn)
        }
        None => {
            if config.is_production() {
                panic!("REDIS_URL is required in production");
            }
            tracing::warn!("REDIS_URL not set; using in-memory session store (dev only)");
            None
        }
    };

    let bind_addr = config.bind_addr.clone();
    let app = build_app(AppState::new(config, Some(pool), redis_conn));

    let listener = TcpListener::bind(&bind_addr)
        .await
        .expect("failed to bind TCP listener");
    tracing::info!("amine-backend v2 listening on http://{bind_addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server exited with error");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received, draining connections...");
}
