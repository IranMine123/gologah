//! "Games" page: installed (and database) games against this system.

use super::{page, scroller};
use crate::style::{BODY, BODY_STRONG, H2, Pal, SMALL, SMALL_STRONG, card, pill};
use crate::{GameFilter, GameRow, State, empty_note};
use gologah::analyze::Component;
use gologah::games::Status;
use gologah::hw::SystemInfo;
use gologah::i18n::t;
use gologah::tf;
use gologah::ui::gib;
use rune::{Direction, El, col, el, row, text};

pub fn view(s: &State, sys: &SystemInfo, p: &Pal) -> El {
    let installed_count = s.games.iter().filter(|g| g.installed.is_some()).count();
    let rows: Vec<&GameRow> = s
        .games
        .iter()
        .filter(|g| s.filter == GameFilter::All || g.installed.is_some())
        .collect();

    let chip = |key: &'static str, label: String, which: GameFilter| {
        let on = s.filter == which;
        el().key(key)
            .role("tab")
            .label(label.clone())
            .focusable(true)
            .px(12.0)
            .py(5.0)
            .radius(14.0)
            .fill(if on { p.accent_soft } else { p.card })
            .border(1.0, if on { p.accent } else { p.border })
            .child(text(label).font(SMALL_STRONG).color(if on { p.accent } else { p.text }))
            .on_press(move |s: &mut State| s.filter = which)
    };

    let count = |st: &[Status]| rows.iter().filter(|r| st.contains(&r.eval.verdict)).count();
    let summary = row().gap(8.0).center_y()
        .child(pill(&tf!("{} اجرا می‌شود", "{} run well", count(&[Status::Recommended, Status::Exceeds])), p.ok))
        .child(pill(&tf!("{} با تنظیمات پایین", "{} on low settings", count(&[Status::Minimum])), p.warn))
        .child(pill(&tf!("{} زیر حداقل", "{} below minimum", count(&[Status::BelowMinimum])), p.crit));

    let toolbar = row().w_full().gap(8.0).center_y()
        .child(chip("filter-installed", tf!("نصب‌شده ({})", "Installed ({})", installed_count), GameFilter::Installed))
        .child(chip("filter-all", tf!("همه ({})", "All ({})", s.games.len()), GameFilter::All))
        .child(rune::spacer())
        .child(summary);

    let gpu = sys.primary_gpu().map(|g| g.name.as_str()).unwrap_or("?");
    let sys_line = text(format!("{} · {} · {:.0} GB RAM", sys.cpu.brand, gpu, sys.ram_gb()))
        .font(SMALL)
        .color(p.muted)
        .dir(Direction::Ltr);

    let list: El = if rows.is_empty() {
        empty_note(
            p,
            t(
                "هیچ بازی نصب‌شده‌ای از پایگاه‌داده در Steam یا Epic پیدا نشد. «همه» را بزنید تا وضعیت سیستم برای همه‌ی بازی‌ها را ببینید.",
                "No installed Steam/Epic games from the database were found. Choose “All” to see every game.",
            ),
        )
    } else {
        col().w_full().gap(10.0).children(rows.iter().map(|r| game_card(s, r, p)))
    };

    let mut content = page("games-page").child(toolbar).child(sys_line).child(list);
    if !s.unknown_installed.is_empty() {
        content = content
            .child(text(t("بازی‌های نصب‌شده بدون اطلاعات سیستم مورد نیاز", "Installed games without requirement data")).font(H2).color(p.text))
            .child(
                card(p).w_full().children(s.unknown_installed.iter().map(|g| {
                    row().gap(8.0)
                        .child(text(&g.name).font(BODY).color(p.text).dir(Direction::Auto))
                        .child(text(g.source).font(SMALL).color(p.muted))
                })),
            );
    }
    scroller("games-scroll", content)
}

fn game_card(s: &State, r: &GameRow, p: &Pal) -> El {
    let e = &r.eval;
    let open = s.expanded.as_deref() == Some(e.game.as_str());
    let name = e.game.clone();

    let mut title = row().w_full().gap(10.0).center_y()
        .child(text(&e.game).font(BODY_STRONG).color(p.text).dir(Direction::Auto));
    if let Some(i) = &r.installed {
        title = title.child(text(format!("✓ {} · {:.0} GB", i.source, gib(i.size_bytes))).font(SMALL).color(p.muted).dir(Direction::Ltr));
    }
    title = title.child(rune::spacer()).child(pill(e.verdict.label(), p.status(e.verdict)));

    let meta = row().w_full().gap(16.0)
        .child(kv(p, t("کیفیت قابل انتظار:", "Expected:"), &e.preset))
        .child(kv(p, t("محدودکننده:", "Limited by:"), e.limiting.map(Component::label).unwrap_or("—")));

    let chips = row().gap(6.0).flex_wrap().children(e.checks.iter().map(|c| {
        let col_ = p.status(c.status);
        el().px(8.0)
            .py(2.0)
            .radius(6.0)
            .fill(rune::Color { a: 0.12, ..col_ })
            .child(text(format!("{} · {}", c.component.label(), c.status.label())).font(SMALL).color(col_))
    }));

    let mut body = card(p)
        .w_full()
        .key(format!("game-{name}"))
        .role("button")
        .label(e.game.clone())
        .focusable(true)
        .hover_fill(p.accent_soft)
        .child(title)
        .child(meta)
        .child(chips)
        .on_press(move |s: &mut State| {
            s.expanded = if s.expanded.as_deref() == Some(name.as_str()) { None } else { Some(name.clone()) };
        });

    if open {
        let header = detail_row(p, t("بخش", "Part"), t("سیستم شما", "Yours"), t("حداقل", "Minimum"), t("پیشنهادی", "Recommended"), true);
        body = body
            .child(el().h(1.0).w_full().fill(p.border))
            .child(header)
            .children(e.checks.iter().map(|c| detail_row(p, c.component.label(), &c.have, &c.need_min, &c.need_rec, false)));
        for n in &e.notes {
            body = body.child(text(format!("• {n}")).font(SMALL).color(p.muted).wrap());
        }
    }
    body
}

fn kv(p: &Pal, k: &str, v: &str) -> El {
    row().gap(6.0)
        .child(text(k).font(SMALL).color(p.muted))
        .child(text(v).font(SMALL_STRONG).color(p.text))
}

fn detail_row(p: &Pal, a: &str, b: &str, c: &str, d: &str, head: bool) -> El {
    let font = if head { SMALL_STRONG } else { SMALL };
    let color = if head { p.muted } else { p.text };
    let cell = |s: &str, w: f32| text(s).font(font).color(color).w_frac(w).wrap();
    row().w_full().gap(8.0)
        .child(cell(a, 0.16))
        .child(cell(b, 0.24))
        .child(cell(c, 0.28))
        .child(cell(d, 0.28))
}
