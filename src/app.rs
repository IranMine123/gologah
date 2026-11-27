use rune::{App, AppSpec, Cx, El};

use crate::config::{self, AppConfig};
use crate::error::{Error, Result};

#[derive(Debug, Clone)]
pub struct AppState {
    pub config: AppConfig,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            config: AppConfig::default(),
        }
    }
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        Self { config }
    }
}

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    crate::ui::view(state, cx)
}

pub fn run(config: AppConfig) -> Result<()> {
    let mut spec = AppSpec::new(
        config::APP_NAME,
        config.window.size(),
        AppState::default,
        view,
    );
    spec.min_size = Some(config.window.min_size());

    rune::set_app_id(config::APP_ID);

    App::new(spec)
        .init(move || AppState::new(config.clone()))
        .try_run()
        .map_err(Error::Runtime)
}
