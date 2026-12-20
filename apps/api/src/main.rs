use gta6rp_api::{Config, release_verification_key_hex_from_env, serve};
use tracing_subscriber::EnvFilter;

/// Print the public release verification key and exit.
const PRINT_VERIFICATION_KEY_FLAG: &str = "--print-release-verification-key";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if std::env::args().any(|argument| argument == PRINT_VERIFICATION_KEY_FLAG) {
        // The flag is an operator utility: it only reads the signing key from
        // the environment and prints the public half that clients need.
        println!("{}", release_verification_key_hex_from_env()?);
        return Ok(());
    }

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config = Config::from_env()?;
    serve(config).await
}
