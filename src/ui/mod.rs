use rune::tok::{self, Theme};
use rune::{Color, Cx, El, TextStyle, col, el, row, spacer, text};

use crate::app::AppState;
use crate::config;

pub fn view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let dark = cx.system_dark();
    let theme = tok::theme(dark);
    let accent = tok::accent(0, dark);

    col()
        .key("root")
        .w_full()
        .h_full()
        .padding(36.0)
        .gap(24.0)
        .fill(theme.bg)
        .child(header(&theme, accent))
        .child(hero(&theme, accent))
        .child(metrics(state, &theme, accent))
        .child(spacer())
        .child(footer(&theme))
}

fn header(theme: &Theme, accent: Color) -> El {
    row()
        .key("header")
        .w_full()
        .items_center()
        .gap(14.0)
        .child(
            el()
                .key("logo")
                .size(40.0, 40.0)
                .radius(12.0)
                .fill(accent)
                .center()
                .child(
                    text("G")
                        .font(TextStyle::new(20.0, 700.0))
                        .color(Color::WHITE),
                ),
        )
        .child(
            col()
                .gap(2.0)
                .child(
                    text(config::APP_NAME)
                        .font(TextStyle::new(30.0, 700.0))
                        .color(theme.text),
                )
                .child(
                    text("Hardware monitoring · Gaming compatibility")
                        .font(TextStyle::new(13.0, 400.0))
                        .color(theme.text_secondary),
                ),
        )
        .child(spacer())
        .child(
            row()
                .key("runtime-badge")
                .items_center()
                .gap(8.0)
                .px(11.0)
                .py(6.0)
                .radius(999.0)
                .fill(theme.card)
                .border(1.0, theme.card_border)
                .child(el().size(6.0, 6.0).radius(3.0).fill(accent))
                .child(
                    text("NATIVE RUNE")
                        .font(TextStyle::new(10.5, 650.0))
                        .color(theme.text_secondary),
                ),
        )
}

fn hero(theme: &Theme, accent: Color) -> El {
    col()
        .key("hero")
        .w_full()
        .padding(28.0)
        .gap(12.0)
        .radius(tok::radius::LG)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .child(
            text("PHASE 01 · FOUNDATION")
                .font(TextStyle::new(11.0, 650.0))
                .color(accent),
        )
        .child(
            text("Native shell online")
                .font(TextStyle::new(25.0, 650.0))
                .color(theme.text),
        )
        .child(
            text(
                "The official Rune renderer is drawing this window. \
                 Logging, configuration and error handling are wired and ready \
                 for the monitoring modules that follow.",
            )
            .font(TextStyle::new(14.0, 400.0))
            .color(theme.text_secondary)
            .max_w(780.0),
        )
}

fn metrics(state: &AppState, theme: &Theme, accent: Color) -> El {
    let (width, height) = state.config.window.size();

    row()
        .key("metrics")
        .w_full()
        .gap(14.0)
        .child(
            metric(
                "metric-runtime",
                "RUNTIME",
                "Rune".to_owned(),
                "Pinned native UI",
                theme,
                accent,
            ),
        )
        .child(
            metric(
                "metric-window",
                "WINDOW",
                format!("{} × {}", width as i32, height as i32),
                "Logical points",
                theme,
                accent,
            ),
        )
        .child(
            metric(
                "metric-logging",
                "LOGGING",
                "tracing".to_owned(),
                "RUST_LOG aware",
                theme,
                accent,
            ),
        )
        .child(
            metric(
                "metric-config",
                "CONFIG",
                config::CONFIG_FILE.to_owned(),
                "Optional local overrides",
                theme,
                accent,
            ),
        )
}

fn metric(
    key: &str,
    title: &str,
    value: String,
    detail: &str,
    theme: &Theme,
    accent: Color,
) -> El {
    col()
        .key(key)
        .grow(1.0)
        .padding(18.0)
        .gap(7.0)
        .radius(tok::radius::MD)
        .fill(theme.card)
        .border(1.0, theme.card_border)
        .child(
            row()
                .items_center()
                .gap(8.0)
                .child(el().size(5.0, 5.0).radius(2.5).fill(accent))
                .child(
                    text(title)
                        .font(TextStyle::new(10.0, 650.0))
                        .color(theme.text_secondary),
                ),
        )
        .child(
            text(value)
                .font(TextStyle::new(18.0, 600.0))
                .color(theme.text),
        )
        .child(
            text(detail)
                .font(TextStyle::new(12.0, 400.0))
                .color(theme.text_secondary),
        )
}

fn footer(theme: &Theme) -> El {
    row()
        .key("footer")
        .w_full()
        .justify_between()
        .items_center()
        .child(
            text(format!("Gologah {} · Phase 01", env!("CARGO_PKG_VERSION")))
                .font(TextStyle::new(11.5, 500.0))
                .color(theme.text_secondary),
        )
        .child(
            text("Windows 10/11 target · cross-platform core")
                .font(TextStyle::new(11.5, 500.0))
                .color(theme.text_secondary),
        )
}
