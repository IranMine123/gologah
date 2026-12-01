// "Settings" page: hardware overrides, an extra games file and app info.
// Everything here is saved between runs (see `settings.rs`).

use super::{page, scroller};
use crate::style::{BODY, H2, Pal, SMALL, SMALL_STRONG, banner, button, card};
use crate::{State, apply_settings, settings, start_scan};
use gologah::i18n::{ltr, t};
use gologah::tf;
use rune::{Direction, El, FileDialogOptions, Tx, col, row, text};
use rune_kit::{Kit, TextField};

pub fn view(s: &State, p: &Pal, kit: &Kit) -> El {
    scroller(
        "settings-scroll",
        page("settings-page").child(hardware(s, p, kit)).child(games_file(s, p)).child(monitor_retention(s, p)).child(about(p)),
    )
}

fn monitor_retention(s: &State, p: &Pal) -> El {
    let choices = [
        (30, t("۳۰ روز", "30 days")),
        (90, t("۹۰ روز", "90 days")),
        (365, t("۳۶۵ روز", "365 days")),
        (0, t("همیشه", "Forever")),
    ];
    let controls = row().w_full().gap(8.0).children(choices.into_iter().map(|(days, label)| {
        button(
            p,
            match days { 30 => "retention-30", 90 => "retention-90", 365 => "retention-365", _ => "retention-forever" },
            label,
            s.settings.monitor_retention_days == days,
        ).on_press(move |s: &mut State| crate::set_monitor_retention(s, days))
    }));
    card(p).w_full()
        .child(title(
            p,
            t("نگهداری تاریخچه‌ی پایش", "Monitor history retention"),
            t("نشست‌های قدیمی هنگام اجرای برنامه پاک می‌شوند. نشست فعال حذف نمی‌شود.", "Old sessions are deleted when the app starts. Active sessions are kept."),
        ))
        .child(controls)
}

fn title(p: &Pal, title: &str, hint: &str) -> El {
    col().w_full().gap(4.0)
        .child(text(title).font(H2).color(p.text))
        .child(text(hint).font(SMALL).color(p.muted).wrap())
}

fn hardware(s: &State, p: &Pal, kit: &Kit) -> El {
    let detected_cpu = s.sys.as_ref().map(|x| x.cpu.brand.clone()).unwrap_or_default();
    let detected_gpu = s.sys.as_ref().and_then(|x| x.primary_gpu()).map(|g| g.name.clone()).unwrap_or_default();
    let field = |label: &str, edit: &rune::TextEdit, placeholder: String, which: fn(&mut State) -> &mut rune::TextEdit| {
        col().gap(4.0).grow(1.0).min_w(0.0).dir(Direction::Auto)
            .child(text(label).font(SMALL_STRONG).color(p.muted))
            .child(
                TextField::new(label, edit)
                    .hide_label()
                    .placeholder(&placeholder)
                    .on_edit(which)
                    .on_submit(|s: &mut State, _: &mut Tx| apply_settings(s))
                    .build(kit),
            )
    };
    let status = if s.scanning {
        text(t("در حال شناسایی دوباره…", "Detecting again…")).font(SMALL).color(p.muted)
    } else if s.settings.cpu.is_some() || s.settings.gpu.is_some() {
        text(t("مدل دستی فعال است.", "Manual model in use.")).font(SMALL).color(p.warn)
    } else {
        text(t("شناسایی خودکار", "Automatic detection")).font(SMALL).color(p.muted)
    };

    card(p).w_full()
        .child(title(
            p,
            t("شناسایی سخت‌افزار", "Hardware detection"),
            t(
                "اگر مدل پردازنده یا کارت گرافیک اشتباه شناسایی شده، نام مدل را بنویسید (مثلاً i5-12400 یا RTX 3060). خالی بگذارید تا خودکار شناسایی شود.",
                "If the CPU or GPU was detected wrongly, type the model (e.g. i5-12400 or RTX 3060). Leave empty for automatic detection.",
            ),
        ))
        .child(
            row().w_full().gap(12.0)
                .child(field(t("پردازنده", "CPU"), &s.cpu_field, detected_cpu, |s| &mut s.cpu_field))
                .child(field(t("کارت گرافیک", "GPU"), &s.gpu_field, detected_gpu, |s| &mut s.gpu_field)),
        )
        .child(
            row().w_full().gap(8.0).center_y()
                .child(button(p, "hw-apply", t("اعمال و شناسایی دوباره", "Apply and detect again"), true).on_press(apply_settings))
                .child(button(p, "hw-auto", t("بازگشت به حالت خودکار", "Back to automatic"), false).on_press(|s: &mut State| {
                    s.cpu_field = rune::TextEdit::new("");
                    s.gpu_field = rune::TextEdit::new("");
                    apply_settings(s);
                }))
                .child(rune::spacer())
                .child(status),
        )
}

fn games_file(s: &State, p: &Pal) -> El {
    let current = match &s.settings.games_file {
        Some(path) => text(ltr(&path.display().to_string())).font(BODY).color(p.text).wrap(),
        None => text(t("فایلی انتخاب نشده؛ فقط فهرست داخلی برنامه استفاده می‌شود.", "No file chosen; only the built-in list is used.")).font(BODY).color(p.muted).wrap(),
    };
    let mut c = card(p).w_full()
        .child(title(
            p,
            t("فهرست بازی‌های بیشتر", "More games"),
            t(
                "یک فایل JSON با همان قالب data/games.json انتخاب کنید تا بازی‌هایش به صفحه‌ی «بازی‌ها» اضافه شود. بازی هم‌نام جایگزین نسخه‌ی داخلی می‌شود.",
                "Choose a JSON file in the same format as data/games.json to add its games to the Games page. A game with the same name replaces the built-in entry.",
            ),
        ))
        .child(current);
    if let Some(e) = &s.db_error {
        c = c.child(banner(p, p.crit, t("خواندن فایل ناموفق بود", "Couldn't read the file"), e));
    }
    let mut buttons = row().w_full().gap(8.0).child(
        button(p, "games-pick", t("انتخاب فایل…", "Choose file…"), true).on_press_tx(|_: &mut State, tx: &mut Tx| {
            let options = FileDialogOptions { title: t("فایل بازی‌ها", "Games file").into(), ..Default::default() }.filter("JSON", &["json"]);
            tx.open_file(options, |s: &mut State, result, _| match result {
                Ok(Some(path)) => {
                    s.settings.games_file = Some(path);
                    crate::persist(s);
                    start_scan(s);
                }
                Ok(None) => {}
                Err(e) => s.notice = Some(crate::Notice { ok: false, text: e.to_string(), open: None }),
            });
        }),
    );
    if s.settings.games_file.is_some() {
        buttons = buttons.child(button(p, "games-clear", t("حذف فایل", "Remove file"), false).on_press(|s: &mut State| {
            s.settings.games_file = None;
            crate::persist(s);
            start_scan(s);
        }));
    }
    c.child(buttons)
}

fn about(p: &Pal) -> El {
    let path = settings::path().map(|p| p.display().to_string()).unwrap_or_else(|| "—".into());
    card(p).w_full()
        .child(text(t("درباره", "About")).font(H2).color(p.text))
        .child(text(tf!("گلوگاه نسخه‌ی {}", "Gologah version {}", env!("CARGO_PKG_VERSION"))).font(BODY).color(p.text).dir(Direction::Auto))
        .child(text(tf!("محل ذخیره‌ی تنظیمات: {}", "Settings file: {}", ltr(&path))).font(SMALL).color(p.muted).wrap())
        .child(
            text(t(
                "متن‌باز با مجوز MIT. فونت وزیرمتن (Vazirmatn) با مجوز SIL OFL 1.1. اطلاعات بازی‌ها از فروشگاه استیم و اعلام رسمی ناشران است.",
                "Open source under MIT. Vazirmatn font under SIL OFL 1.1. Game data comes from the Steam store and publishers' official listings.",
            ))
            .font(SMALL)
            .color(p.muted)
            .wrap(),
        )
}
