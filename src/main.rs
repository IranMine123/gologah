#![forbid(unsafe_code)]

mod app;
mod config;
mod error;
mod logging;
mod ui;

use crate::error::Result;

fn main() {
    rune::prewarm_gpu();

    if let Err(error) = run() {
        eprintln!("gologah: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let config = config::AppConfig::load()?;
    logging::init(&config.logging)?;

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        config = %config::config_path().display(),
        "starting Gologah"
    );

    app::run(config)?;

    tracing::info!("Gologah stopped");
    Ok(())
}
