use tiny_runner::{build, retention_loop, Config};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;
#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();
    let config = Config::from_env().unwrap_or_else(|e| panic!("configuration: {e}"));
    let bind = config.bind;
    let (app, state) = build(config).await.expect("initialize service");
    tokio::spawn(retention_loop(state));
    let listener = TcpListener::bind(bind).await.expect("bind");
    tracing::info!(%bind,"listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await
    .expect("serve");
}
