// "Live monitor" page: rolling charts of load and the current diagnosis.

use super::system::finding;
use super::{page, scroller};
use crate::style::{BODY_STRONG, H2, NUMBER, Pal, SMALL, card, sparkline};
use crate::{DIAG_WINDOW, State, empty_note};
use gologah::i18n::t;
use gologah::monitor::Sample;
use gologah::tf;
use rune::{El, FileDialogOptions, col, el, row, text};

pub fn view(s: &State, p: &Pal) -> El {
    let hist = &s.history;
    let series = |f: &dyn Fn(&Sample) -> Option<f32>| -> Vec<f32> { hist.iter().filter_map(f).collect() };

    let cpu = series(&|x| Some(x.cpu_total));
    let core = series(&|x| Some(x.cpu_max_core));
    let gpu = series(&|x| x.gpu_util);
    let ram = series(&|x| Some(x.ram_pct));

    let metrics = row().w_full().gap(14.0)
        .child(metric(p, t("پردازنده (کل)", "CPU (total)"), &cpu, 85.0, 95.0))
        .child(metric(p, t("پرمصرف‌ترین هسته", "Busiest core"), &core, 90.0, 97.0))
        .child(metric(p, t("کارت گرافیک", "GPU"), &gpu, 101.0, 101.0))
        .child(metric(p, t("رم", "RAM"), &ram, 80.0, 90.0));

    let last = hist.back();
    let pct = |v: Option<f32>| v.map(|x| format!("{x:.0}%")).unwrap_or_else(|| "—".into());
    let small = row().w_full().gap(14.0)
        .child(stat(p, "VRAM", pct(last.and_then(|x| x.vram_pct))))
        .child(stat(p, t("مشغولی دیسک", "Disk busy"), pct(last.and_then(|x| x.disk_busy_pct))))
        .child(stat(p, t("سرعت دیسک", "Disk I/O"), last.map(|x| format!("{:.1} MB/s", x.disk_mb_s)).unwrap_or_else(|| "—".into())))
        .child(stat(p, t("دمای پردازنده", "CPU temp"), last.and_then(|x| x.cpu_temp).map(|v| format!("{v:.0}°C")).unwrap_or_else(|| "—".into())));

    let recording = if s.active_session.is_some() {
        crate::style::button(p, "monitor-stop", t("توقف ضبط", "Stop recording"), false)
            .on_press(crate::stop_monitor_recording)
    } else {
        crate::style::button(p, "monitor-start", t("شروع ضبط نشست", "Start recording session"), true)
            .on_press(crate::start_monitor_recording)
    };

    let sessions = col().w_full().gap(8.0)
        .child(text(t("نشست‌های ذخیره‌شده", "Saved sessions")).font(H2).color(p.text))
        .children(s.monitor_sessions.iter().map(|session| {
            let id = session.id;
            let selected = s.selected_session == Some(id);
            row().w_full().gap(8.0).center_y()
                .child(text(format!("#{} · {} نمونه · {}", id, session.sample_count, session.started_at))
                    .font(SMALL).color(p.text).grow(1.0).min_w(0.0))
                .child(crate::style::button(p, "session-view", t("نمایش", "View"), selected)
                    .on_press(move |s: &mut State| crate::load_monitor_session(s, id)))
                .child(crate::style::button(p, "session-export", "CSV", false).on_press_tx(move |_s: &mut State, tx| {
                    tx.save_file(
                        FileDialogOptions { title: t("خروجی CSV", "Export CSV").into(), file_name: Some(format!("gologah-monitor-{id}.csv")), ..Default::default() },
                        move |s: &mut State, result, _| match result {
                            Ok(Some(path)) => crate::export_monitor_session(s, id, &path),
                            Ok(None) => {},
                            Err(e) => s.notice = Some(crate::Notice { ok: false, text: e.to_string(), open: None }),
                        },
                    );
                }))
                .child(crate::style::button(p, "session-delete", t("حذف", "Delete"), false)
                    .on_press(move |s: &mut State| crate::delete_monitor_session(s, id)))
        }));

    let recording_status = text(if s.active_session.is_some() {
        t("ضبط فعال است و داده‌ها فقط روی همین دستگاه ذخیره می‌شوند.", "Recording is active. Samples stay on this device.")
    } else {
        t("برای ذخیره‌ی تاریخچه، ضبط را دستی شروع کنید.", "Start recording manually to save history.")
    }).font(SMALL).color(p.muted).wrap();

    let hint = row().w_full().gap(12.0).center_y()
        .child(
            text(t(
                "بازی را اجرا کنید و وارد یک صحنه‌ی سنگین شوید؛ تشخیص بر اساس ۳۰ ثانیه‌ی آخر به‌روز می‌شود.",
                "Start your game and enter a heavy scene; the diagnosis updates from the last 30 seconds.",
            ))
            .font(SMALL)
            .color(p.muted)
            .wrap()
            .grow(1.0)
            .min_w(0.0),
        )
        .child(
            el().key("reset")
                .role("button")
                .label(t("پاک کردن", "Reset"))
                .focusable(true)
                .px(12.0)
                .py(5.0)
                .radius(8.0)
                .border(1.0, p.border)
                .hover_fill(p.accent_soft)
                .child(text(t("پاک کردن تاریخچه", "Reset history")).font(SMALL).color(p.text))
                .on_press(|s: &mut State| {
                    s.history.clear();
                    s.diagnoses.clear();
                }),
        );

    let diag_title = tf!("تشخیص گلوگاه ({} نمونه)", "Bottleneck diagnosis ({} samples)", hist.len().min(DIAG_WINDOW));
    let diags: El = if s.diagnoses.is_empty() {
        empty_note(p, t("در حال جمع‌آوری داده…", "Collecting data…"))
    } else {
        col().w_full().gap(8.0).children(s.diagnoses.iter().map(|d| finding(p, d.severity, d.component.label(), &d.title, &d.advice)))
    };

    scroller(
        "monitor-scroll",
        page("monitor-page")
            .child(row().w_full().gap(10.0).center_y().child(recording_status).child(recording))
            .child(hint)
            .child(metrics)
            .child(small)
            .child(sessions)
            .child(text(diag_title).font(H2).color(p.text))
            .child(diags),
    )
}

// A card with the current value, a 0–100 chart and the 95th percentile.
fn metric(p: &Pal, label: &str, values: &[f32], warn: f32, crit: f32) -> El {
    let now = values.last().copied();
    let c = now.map(|v| p.load(v, warn, crit)).unwrap_or(p.muted);
    let line = if warn > 100.0 { p.accent } else { c };
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let p95 = (!sorted.is_empty()).then(|| sorted[((sorted.len() as f32 * 0.95).ceil() as usize).clamp(1, sorted.len()) - 1]);

    card(p)
        .grow(1.0)
        .min_w(0.0)
        .child(text(label).font(SMALL).color(p.muted))
        .child(
            text(now.map(|v| format!("{v:.0}%")).unwrap_or_else(|| t("ناموجود", "n/a").into()))
                .font(NUMBER)
                .color(if warn > 100.0 { p.text } else { c }),
        )
        .child(sparkline(values, line, 220.0, 54.0))
        .child(text(p95.map(|v| format!("p95  {v:.0}%")).unwrap_or_default()).font(SMALL).color(p.muted))
}

fn stat(p: &Pal, label: &str, value: String) -> El {
    card(p)
        .grow(1.0)
        .min_w(0.0)
        .gap(2.0)
        .padding(12.0)
        .child(text(label).font(SMALL).color(p.muted))
        .child(text(value).font(BODY_STRONG).color(p.text).dir(rune::Direction::Ltr))
}
