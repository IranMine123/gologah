//! گلوگاه — desktop app built on Rune.
//!
//! Two background threads feed the UI: one runs the (slow-ish) hardware scan
//! and game discovery once, the other samples live load every second. Both
//! hand results over a channel and wake the window; `poll` drains them.

mod demo;
mod pages;
mod steam_ui;
mod style;

use gologah::analyze::{self, Analysis};
use gologah::games::{self, Evaluation, Game, installed::InstalledGame};
use gologah::hw::{self, SystemInfo};
use gologah::i18n::{self, Lang, t};
use gologah::monitor::{self, Diagnosis, Sample, Sampler};
use rune::{AppSpec, Cx, Direction, El, TextEdit, Tx, Waker, col, row, spacer, text};
use rune_kit::{Kit, Select, SelectAppearance};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;
use style::{BODY, H1, SMALL, SMALL_STRONG, pal};

const FONTS: &[&[u8]] = &[
    include_bytes!("../../assets/fonts/Vazirmatn-Regular.ttf"),
    include_bytes!("../../assets/fonts/Vazirmatn-Medium.ttf"),
    include_bytes!("../../assets/fonts/Vazirmatn-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/Vazirmatn-Bold.ttf"),
];

/// Samples kept for the charts (one per second).
pub const HISTORY: usize = 90;
/// Samples the live diagnosis looks at.
pub const DIAG_WINDOW: usize = 30;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    System,
    Monitor,
    Games,
    Steam,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GameFilter {
    Installed,
    All,
}

pub struct GameRow {
    pub eval: Evaluation,
    pub installed: Option<InstalledGame>,
}

pub struct Scan {
    sys: SystemInfo,
    db: Vec<Game>,
    installed: Vec<InstalledGame>,
}

pub struct State {
    pub english: bool,
    pub tab: Tab,
    pub filter: GameFilter,
    pub expanded: Option<String>,
    pub sys: Option<SystemInfo>,
    pub analysis: Option<Analysis>,
    pub db: Vec<Game>,
    pub installed: Vec<InstalledGame>,
    pub games: Vec<GameRow>,
    pub unknown_installed: Vec<InstalledGame>,
    pub history: VecDeque<Sample>,
    pub diagnoses: Vec<Diagnosis>,
    /// Snapshot scenes fill fixed data and keep the worker threads off.
    pub demo: bool,
    pub lang_open: bool,
    pub search: TextEdit,
    pub steam: steam_ui::SteamUi,
    pub waker: Option<Waker>,
    scan_rx: Option<Receiver<Scan>>,
    sample_rx: Option<Receiver<Sample>>,
}

fn init() -> State {
    let english = std::env::args().any(|a| a == "--en");
    i18n::set_lang(if english { Lang::En } else { Lang::Fa });
    State {
        english,
        tab: Tab::System,
        filter: GameFilter::Installed,
        expanded: None,
        sys: None,
        analysis: None,
        db: Vec::new(),
        installed: Vec::new(),
        games: Vec::new(),
        unknown_installed: Vec::new(),
        history: VecDeque::with_capacity(HISTORY),
        diagnoses: Vec::new(),
        demo: false,
        lang_open: false,
        search: TextEdit::new(""),
        steam: steam_ui::SteamUi::default(),
        waker: None,
        scan_rx: None,
        sample_rx: None,
    }
}

fn setup(s: &mut State, wake: Waker) {
    if s.demo {
        return;
    }
    s.waker = Some(wake.clone());
    let (scan_tx, scan_rx) = channel();
    let w = wake.clone();
    std::thread::spawn(move || {
        let sys = hw::detect(&hw::Overrides::default());
        let db = games::load(None).unwrap_or_default();
        let installed = games::installed::discover();
        if scan_tx.send(Scan { sys, db, installed }).is_ok() {
            w();
        }
    });
    let (sample_tx, sample_rx) = channel();
    std::thread::spawn(move || {
        let mut sampler = Sampler::new();
        std::thread::sleep(Duration::from_millis(400));
        sampler.sample(); // baseline for CPU deltas
        loop {
            std::thread::sleep(Duration::from_secs(1));
            if sample_tx.send(sampler.sample()).is_err() {
                break; // window closed
            }
            wake();
        }
    });
    s.scan_rx = Some(scan_rx);
    s.sample_rx = Some(sample_rx);
}

fn poll(s: &mut State, _t: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    if let Some(scan) = s.scan_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
        s.sys = Some(scan.sys);
        s.db = scan.db;
        s.installed = scan.installed;
        if s.installed.is_empty() {
            s.filter = GameFilter::All;
        }
        s.scan_rx = None;
        recompute(s);
        tx.instant();
        changed = true;
    }
    let (steam_changed, steam_loaded) = s.steam.drain();
    if steam_loaded {
        evaluate_steam(s);
    }
    changed |= steam_changed;
    if let Some(rx) = &s.sample_rx {
        let mut got = false;
        while let Ok(sample) = rx.try_recv() {
            if s.history.len() == HISTORY {
                s.history.pop_front();
            }
            s.history.push_back(sample);
            got = true;
        }
        if got {
            refresh_diagnoses(s);
            tx.instant();
            changed = true;
        }
    }
    changed
}

/// Rebuild everything derived from the scan (also after a language switch,
/// since findings and verdicts carry translated text).
pub fn recompute(s: &mut State) {
    let Some(sys) = &s.sys else { return };
    s.analysis = Some(analyze::analyze(sys));
    s.games.clear();
    s.unknown_installed.clear();
    let mut seen = std::collections::HashSet::new();
    for ig in &s.installed {
        match games::find(&s.db, ig.steam_appid, &ig.name) {
            Some(g) if seen.insert(g.name.clone()) => {
                s.games.push(GameRow { eval: games::evaluate(g, sys), installed: Some(ig.clone()) })
            }
            Some(_) => {}
            None => s.unknown_installed.push(ig.clone()),
        }
    }
    for g in s.db.iter().filter(|g| !seen.contains(&g.name)) {
        s.games.push(GameRow { eval: games::evaluate(g, sys), installed: None });
    }
    refresh_diagnoses(s);
    evaluate_steam(s);
}

/// (Re)evaluate the loaded Steam game against this system.
pub fn evaluate_steam(s: &mut State) {
    s.steam.eval = match (&s.sys, &s.steam.game) {
        (Some(sys), Some(g)) => Some(games::evaluate(&g.game, sys)),
        _ => None,
    };
}

pub fn refresh_diagnoses(s: &mut State) {
    let n = s.history.len();
    if n < 3 {
        s.diagnoses.clear();
        return;
    }
    let window: Vec<Sample> = s.history.iter().skip(n.saturating_sub(DIAG_WINDOW)).copied().collect();
    s.diagnoses = monitor::summarize(&window).diagnoses;
}

fn set_english(s: &mut State, english: bool) {
    s.english = english;
    i18n::set_lang(if english { Lang::En } else { Lang::Fa });
    recompute(s);
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let p = pal(dark);
    let kit = Kit::neutral(dark);
    let mut layer: Vec<El> = Vec::new();
    let body = match (&s.sys, &s.analysis) {
        (Some(sys), Some(a)) => match s.tab {
            Tab::System => pages::system::view(s, sys, a, &p),
            Tab::Monitor => pages::monitor::view(s, &p),
            Tab::Games => pages::games::view(s, sys, &p),
            Tab::Steam => pages::steam::view(s, &p, &kit),
        },
        _ => col().w_full().grow(1.0).center().gap(8.0)
            .child(text(t("در حال شناسایی سخت‌افزار…", "Detecting hardware…")).font(style::H2).color(p.text))
            .child(text(t("چند لحظه صبر کنید", "One moment")).font(SMALL).color(p.muted)),
    };

    let base = col().key("root")
        .dir(if s.english { Direction::Ltr } else { Direction::Rtl })
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(header(s, &p, &kit, &mut layer))
        .child(body.shrink().min_h(0.0));
    rune_kit::root(base, layer)
}

/// Languages offered in the dropdown, each shown in its own script.
const LANGUAGES: [&str; 2] = ["فارسی", "English"];

fn header(s: &State, p: &style::Pal, kit: &Kit, layer: &mut Vec<El>) -> El {
    let tab = |key: &'static str, label: &str, which: Tab| {
        let on = s.tab == which;
        rune::el().key(key)
            .role("tab")
            .label(label.to_string())
            .focusable(true)
            .px(14.0)
            .py(6.0)
            .radius(8.0)
            .fill(if on { p.accent_soft } else { rune::Color { a: 0.0, ..p.bg } })
            .hover_fill(p.accent_soft)
            .child(text(label).font(if on { SMALL_STRONG } else { style::SMALL }).color(if on { p.accent } else { p.text }))
            .on_press(move |s: &mut State| s.tab = which)
    };
    let lang = Select::new("lang", &LANGUAGES)
        .label(t("زبان", "Language"))
        .appearance(SelectAppearance::Field)
        .width(130.0)
        .current(Some(LANGUAGES[usize::from(s.english)]))
        .open(s.lang_open)
        .on_toggle(|s: &mut State| s.lang_open = !s.lang_open)
        .on_close(|s: &mut State| s.lang_open = false)
        .on_choose(|s: &mut State, v: &str, _tx: &mut Tx| {
            s.lang_open = false;
            set_english(s, v == "English");
        })
        .build(kit, layer);

    row().key("header")
        .w_full()
        .px(20.0)
        .py(12.0)
        .gap(16.0)
        .center_y()
        .fill(p.card)
        .border(1.0, p.border)
        .child(
            col().gap(0.0)
                .child(text(t("گلوگاه", "Gologah")).font(H1).color(p.text))
                .child(text(t("شناسایی گلوگاه سیستم و محدودیت بازی‌ها", "System bottlenecks & game limits")).font(SMALL).color(p.muted)),
        )
        .child(spacer())
        .child(
            row().role("tablist").gap(4.0)
                .child(tab("tab-system", t("سیستم", "System"), Tab::System))
                .child(tab("tab-monitor", t("پایش زنده", "Live monitor"), Tab::Monitor))
                .child(tab("tab-games", t("بازی‌ها", "Games"), Tab::Games))
                .child(tab("tab-steam", t("جستجو در استیم", "Steam search"), Tab::Steam)),
        )
        .child(lang)
}

/// Text shown when there is nothing to list.
pub fn empty_note(p: &style::Pal, msg: &str) -> El {
    style::card(p).w_full().child(text(msg).font(BODY).color(p.muted).wrap())
}

fn main() {
    rune::run(AppSpec::<State> {
        min_size: Some((820.0, 560.0)),
        scenes: demo::SCENES,
        fonts: FONTS,
        families: ("Vazirmatn", "ui-monospace"),
        setup: Some(setup),
        poll: Some(poll),
        ..AppSpec::new("گلوگاه — Gologah", (1120.0, 760.0), init, view)
    });
}
