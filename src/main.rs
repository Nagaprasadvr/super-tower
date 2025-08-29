use super_quinn::config::SuperQuinnConfig;

mod checker;

#[tokio::main]
async fn main() {
    dotenv::dotenv().ok();

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .init();

    let config = SuperQuinnConfig::parse();
}
