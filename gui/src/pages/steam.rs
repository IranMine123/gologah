//! "Steam search" page: find any game on the Steam store and see how this
//! system stacks up against its published requirements.

use super::games::evaluation_card;
use super::{page, scroller};
use crate::State;
use crate::steam_ui::Phase;
use crate::style::{BODY, BODY_STRONG, H2, Pal, SMALL, SMALL_STRONG, card};
use gologah::i18n::t;
use gologah::steam::RawLevel;
use gologah::tf;
use rune::{Direction, El, Tx, col, el, row, text};
use rune_kit::{Kit, TextField};

pub fn view(s: &State, p: &Pal, kit: &Kit) -> El {
    let field = TextField::new(t("نام بازی", "Game name"), &s.search)
        .hide_label()
        .placeholder(t("نام بازی را بنویسید (ترجیحاً انگلیسی)، مثلاً Elden Ring", "Type a game name, e.g. Elden Ring"))
        .on_edit(|s: &mut State| &mut s.search)
        .on_submit(|s: &mut State, _tx: &mut Tx| run_search(s))
        .build(kit)
        .grow(1.0)
        .min_w(0.0);

    let search_bar = card(p)
        .w_full()
        .child(text(t("جستجو در فروشگاه استیم", "Search the Steam store")).font(H2).color(p.text))
        .child(
            text(t(
                "سیستم مورد نیاز رسمی هر بازی از استیم گرفته می‌شود و با سخت‌افزار شما مقایسه می‌شود.",
                "Each game's official requirements are fetched from Steam and compared with your hardware.",
            ))
            .font(SMALL)
            .color(p.muted)
            .wrap(),
        )
        .child(row().w_full().gap(10.0).center_y().child(field).child(button(p, "steam-go", t("جستجو", "Search"), true, run_search)));

    let body: El = match &s.steam.phase {
        Phase::Idle => hint(p, t("نام یک بازی را جستجو کنید.", "Search for a game to begin.")),
        Phase::Searching => hint(p, t("در حال جستجو در استیم…", "Searching Steam…")),
        Phase::Failed(msg) => error(p, msg),
        Phase::Results => results(s, p),
        Phase::Loading { name, .. } => hint(p, &tf!("در حال دریافت سیستم مورد نیاز «{}»…", "Fetching requirements for “{}”…", name)),
        Phase::Loaded => loaded(s, p),
    };

    scroller("steam-scroll", page("steam-page").child(search_bar).child(body))
}

fn run_search(s: &mut State) {
    let q = s.search.text.clone();
    let w = s.waker.clone();
    s.steam.search(&q, w);
}

fn button(p: &Pal, key: &'static str, label: &str, primary: bool, on: fn(&mut State)) -> El {
    el().key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .px(16.0)
        .py(7.0)
        .radius(8.0)
        .fill(if primary { p.accent } else { p.card })
        .border(1.0, if primary { p.accent } else { p.border })
        .hover_fill(if primary { rune::Color { a: 0.85, ..p.accent } } else { p.accent_soft })
        .child(text(label).font(SMALL_STRONG).color(if primary { p.bg } else { p.text }))
        .on_press(move |s: &mut State| on(s))
}

fn hint(p: &Pal, msg: &str) -> El {
    card(p).w_full().child(text(msg).font(BODY).color(p.muted).wrap())
}

fn error(p: &Pal, msg: &str) -> El {
    row().w_full()
        .radius(10.0)
        .fill(p.card)
        .border(1.0, p.border)
        .child(el().w(4.0).self_stretch().radius(2.0).fill(p.crit))
        .child(col().padding(12.0).gap(4.0).grow(1.0).min_w(0.0)
            .child(text(t("خطا", "Error")).font(SMALL_STRONG).color(p.crit))
            .child(text(msg).font(BODY).color(p.text).wrap()))
}

fn results(s: &State, p: &Pal) -> El {
    col().w_full().gap(6.0)
        .child(text(tf!("{} نتیجه — روی یک بازی بزنید", "{} results — choose a game", s.steam.hits.len())).font(SMALL).color(p.muted))
        .children(s.steam.hits.iter().map(|h| {
            let (id, name) = (h.id, h.name.clone());
            row().key(format!("hit-{id}"))
                .role("button")
                .label(h.name.clone())
                .focusable(true)
                .w_full()
                .px(14.0)
                .py(10.0)
                .gap(10.0)
                .center_y()
                .radius(10.0)
                .fill(p.card)
                .border(1.0, p.border)
                .hover_fill(p.accent_soft)
                .child(text(&h.name).font(BODY_STRONG).color(p.text).dir(Direction::Auto))
                .child(rune::spacer())
                .child(text(format!("appid {id}")).font(SMALL).color(p.muted).dir(Direction::Ltr))
                .on_press(move |s: &mut State| {
                    let w = s.waker.clone();
                    s.steam.open(id, name.clone(), w);
                })
        }))
}

fn loaded(s: &State, p: &Pal) -> El {
    let (Some(g), Some(e)) = (&s.steam.game, &s.steam.eval) else {
        return hint(p, t("در انتظار شناسایی سخت‌افزار…", "Waiting for hardware detection…"));
    };
    let mut out = col().w_full().gap(12.0)
        .child(row().w_full().center_y()
            .child(text(tf!("نتیجه برای {} (appid {})", "Result for {} (appid {})", g.name, g.appid)).font(SMALL).color(p.muted).dir(Direction::Auto))
            .child(rune::spacer())
            .child(button(p, "steam-back", t("بازگشت به نتایج", "Back to results"), false, |s| s.steam.back())))
        .child(evaluation_card(e, None, true, p));

    if !g.unmatched.is_empty() {
        out = out.child(
            card(p).w_full()
                .child(text(t("این قطعه‌ها در پایگاه‌داده نیستند؛ آن بخش «نامشخص» نشان داده می‌شود:", "These parts aren't in the database; that part shows as Unknown:")).font(SMALL_STRONG).color(p.warn).wrap())
                .children(g.unmatched.iter().map(|u| text(format!("• {u}")).font(SMALL).color(p.text).dir(Direction::Ltr).wrap())),
        );
    }
    out.child(text(t("سیستم مورد نیاز اعلام‌شده در استیم", "Requirements as listed on Steam")).font(H2).color(p.text))
        .child(row().w_full().gap(14.0).items_start()
            .child(raw_level(p, t("حداقل", "Minimum"), &g.minimum))
            .child(match &g.recommended {
                Some(r) => raw_level(p, t("پیشنهادی", "Recommended"), r),
                None => card(p).grow(1.0).min_w(0.0).child(text(t("ناشر سیستم پیشنهادی اعلام نکرده است.", "No recommended specs listed.")).font(SMALL).color(p.muted)),
            }))
}

/// The publisher's own lines, shown verbatim (English, left-to-right).
fn raw_level(p: &Pal, title: &str, l: &RawLevel) -> El {
    card(p).grow(1.0).min_w(0.0)
        .child(text(title).font(SMALL_STRONG).color(p.muted))
        .children(l.lines.iter().map(|(k, v)| {
            col().w_full().gap(0.0).dir(Direction::Ltr)
                .child(text(k).font(SMALL).color(p.muted))
                .child(text(v).font(SMALL).color(p.text).wrap())
        }))
}
