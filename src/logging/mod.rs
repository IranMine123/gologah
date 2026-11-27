use std::env;

use tracing_subscriber::EnvFilter;

use crate::config::LoggingConfig;
use crate::error::{Error, Result};

pub fn init(config: &LoggingConfig) -> Result<()> {
    let filter = env::var("RUST_LOG")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| config.filter().to_owned());

    let filter = EnvFilter::try_new(&filter)
        .map_err(|error| Error::Logging(format!("invalid log filter '{filter}': {error}")))?;

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_thread_names(true)
        .with_writer(std::io::stderr)
        .try_init()
        .map_err(|error| Error::Logging(error.to_string()))
}
