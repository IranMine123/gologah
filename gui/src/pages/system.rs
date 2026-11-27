//! "System" page: detected hardware, CPU/GPU indices and static findings.

use super::{page, scroller};
use crate::State;
use crate::style::{BODY, BODY_STRONG, H2, NUMBER, Pal, SMALL, card, label_value, meter, pill};
use gologah::analyze::{Analysis, Severity};
use gologah::hw::SystemInfo;
use gologah::i18n::t;
use gologah::tf;
use gologah::ui::gib;
use rune::{Direction, El, col, el, row, text};

pub fn view(_s: &State, sys: &SystemInfo, a: &Analysis, p: &Pal) -> El {
    let gpu = sys.primary_gpu();

    let cpu_card = card(p)
        .grow(1.0)
        .min_w(0.0)
        .child(text(t("پردازنده", "CPU")).font(SMALL).color(p.muted))
        .child(text(&sys.cpu.brand).font(BODY_STRONG).color(p.text).dir(Direction::Ltr).truncate())
        .child(label_value(p, t("هسته / رشته", "Cores / threads"), format!("{} / {}", sys.cpu.physical_cores, sys.cpu.logical_cores)))
        .child(label_value(
            p,
            t("امتیاز", "Score"),
            match &sys.cpu.matched {
                Some(_) => format!("{}", sys.cpu.score),
                None => tf!("{} (تخمینی)", "{} (estimated)", sys.cpu.score),
            },
        ))
        .child(index_row(p, a.cpu_index));

    let mut gpu_card = card(p).grow(1.0).min_w(0.0).child(text(t("کارت گرافیک", "GPU")).font(SMALL).color(p.muted));
    match gpu {
        Some(g) => {
            gpu_card = gpu_card
                .child(text(&g.name).font(BODY_STRONG).color(p.text).dir(Direction::Ltr).truncate())
                .child(label_value(p, t("حافظه گرافیک", "VRAM"), g.vram_bytes.map(|v| format!("{:.0} GB", gib(v))).unwrap_or_else(|| "—".into())))
                .child(label_value(
                    p,
                    t("نوع", "Type"),
                    if g.integrated { t("مجتمع", "Integrated") } else { t("مجزا", "Discrete") }.into(),
                ))
                .child(index_row(p, a.gpu_index.unwrap_or(0.0)));
        }
        None => gpu_card = gpu_card.child(text(t("شناسایی نشد", "Not detected")).font(BODY_STRONG).color(p.crit)),
    }

    let ram_card = card(p)
        .grow(1.0)
        .min_w(0.0)
        .child(text(t("حافظه و دیسک", "Memory & storage")).font(SMALL).color(p.muted))
        .child(text(format!("{:.0} GB RAM", sys.ram_gb().round())).font(BODY_STRONG).color(p.text).dir(Direction::Ltr))
        .child(label_value(p, "Swap", format!("{:.1} GB", gib(sys.swap_bytes))))
        .children(sys.disks.iter().take(3).map(|d| {
            label_value(p, &d.mount, format!("{} · {:.0}/{:.0} GB", d.kind, gib(d.available_bytes), gib(d.total_bytes)))
        }));

    let tier = card(p)
        .w_full()
        .child(
            row().w_full().gap(16.0).center_y()
                .child(
                    col().grow(1.0).min_w(0.0).gap(2.0)
                        .child(text(t("کیفیت مورد انتظار بازی‌های جدید در 1080p", "Expected preset for new games at 1080p")).font(SMALL).color(p.muted))
                        .child(text(&a.tier).font(NUMBER).color(p.accent)),
                )
                .child(balance_badge(a, p)),
        );

    let findings = col().w_full().gap(8.0).children(a.findings.iter().map(|f| finding(p, f.severity, f.component.label(), &f.title, &f.advice)));

    scroller(
        "system-scroll",
        page("system-page")
            .child(row().w_full().gap(14.0).items_stretch().child(cpu_card).child(gpu_card).child(ram_card))
            .child(tier)
            .child(text(t("گلوگاه‌ها و هشدارها", "Bottlenecks & warnings")).font(H2).color(p.text))
            .child(findings),
    )
}

fn index_row(p: &Pal, idx: f32) -> El {
    col().gap(4.0).w_full()
        .child(label_value(p, t("شاخص نسبی (۱۰۰ = رده‌بالا)", "Relative index (100 = top tier)"), format!("{idx:.0}")))
        .child(meter(p, idx, p.accent))
}

fn balance_badge(a: &Analysis, p: &Pal) -> El {
    let Some(gi) = a.gpu_index else { return el() };
    let ratio = gi / a.cpu_index.max(1.0);
    let (label, c) = if ratio > 1.6 {
        (t("پردازنده، گرافیک را محدود می‌کند", "CPU limits the GPU"), p.warn)
    } else if ratio < 0.45 {
        (t("کارت گرافیک حلقه‌ی ضعیف است", "GPU is the weak link"), p.warn)
    } else {
        (t("CPU و GPU متوازن‌اند", "CPU and GPU balanced"), p.ok)
    };
    pill(label, c)
}

pub fn finding(p: &Pal, sev: Severity, comp: &str, title: &str, advice: &str) -> El {
    let c = p.severity(sev);
    let mut body = col().grow(1.0).min_w(0.0).gap(3.0)
        .child(row().gap(8.0).center_y().child(pill(comp, c)))
        .child(text(title).font(BODY).color(p.text).wrap());
    if !advice.is_empty() {
        body = body.child(text(advice).font(SMALL).color(p.muted).wrap());
    }
    row().w_full()
        .radius(10.0)
        .fill(p.card)
        .border(1.0, p.border)
        .child(el().w(4.0).self_stretch().radius(2.0).fill(c))
        .child(body.padding(12.0))
}
