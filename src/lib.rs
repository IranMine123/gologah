//! گلوگاه (gologah) core library: hardware detection, static and live
//! bottleneck analysis, and game requirement evaluation. Used by the CLI
//! (`src/main.rs`) and the Rune desktop app (`gui/`).

pub mod analyze;
pub mod db;
pub mod games;
pub mod hw;
pub mod i18n;
pub mod monitor;
pub mod report;
pub mod steam;
pub mod ui;
