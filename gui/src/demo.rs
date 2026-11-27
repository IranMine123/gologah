//! Fixed-data scenes for headless snapshots (`--snap out.png --scene NAME`)
//! and the README screenshots. Real runs never use them.

use crate::{GameFilter, HISTORY, State, Tab, recompute};
use gologah::hw::{CpuInfo, DiskInfo, GpuInfo, SystemInfo};
use gologah::i18n::{self, Lang};
use gologah::monitor::Sample;

type Scene = (&'static str, fn(&mut State));

pub const SCENES: &[Scene] = &[
    ("system", |s| fill(s, Tab::System, false)),
    ("monitor", |s| fill(s, Tab::Monitor, false)),
    ("games", |s| fill(s, Tab::Games, false)),
    ("games-en", |s| fill(s, Tab::Games, true)),
    ("system-en", |s| fill(s, Tab::System, true)),
];

fn fill(s: &mut State, tab: Tab, english: bool) {
    s.demo = true;
    s.english = english;
    i18n::set_lang(if english { Lang::En } else { Lang::Fa });
    s.tab = tab;
    s.filter = GameFilter::All;
    s.expanded = Some("Cyberpunk 2077".into());
    let gb = 1u64 << 30;
    s.sys = Some(SystemInfo {
        os: "Windows 11 (26100)".into(),
        cpu: CpuInfo {
            brand: "Intel(R) Core(TM) i5-8400 CPU @ 2.80GHz".into(),
            physical_cores: 6,
            logical_cores: 6,
            max_ghz: 4.0,
            score: 88,
            matched: Some("i5-8400".into()),
        },
        ram_bytes: 16 * gb - 600 * (1 << 20),
        swap_bytes: 4 * gb,
        gpus: vec![GpuInfo {
            name: "NVIDIA GeForce RTX 4070".into(),
            vendor: "NVIDIA".into(),
            vram_bytes: Some(12 * gb),
            score: Some(17800),
            matched: Some("rtx 4070".into()),
            integrated: false,
        }],
        disks: vec![
            DiskInfo { mount: "C:\\".into(), name: "NVMe".into(), kind: "SSD".into(), total_bytes: 476 * gb, available_bytes: 38 * gb, is_system: true },
            DiskInfo { mount: "D:\\".into(), name: "HDD".into(), kind: "HDD".into(), total_bytes: 931 * gb, available_bytes: 410 * gb, is_system: false },
        ],
    });
    s.db = gologah::games::load(None).unwrap_or_default();
    s.installed = vec![];
    s.history = (0..HISTORY)
        .map(|i| {
            let x = i as f32;
            Sample {
                cpu_total: 62.0 + 8.0 * (x * 0.35).sin(),
                cpu_max_core: 96.0 + 3.0 * (x * 0.5).sin(),
                gpu_util: Some(68.0 + 6.0 * (x * 0.27).cos()),
                vram_pct: Some(71.0),
                ram_pct: 74.0 + 2.0 * (x * 0.1).sin(),
                swap_used_mb: 300.0,
                disk_busy_pct: Some(4.0),
                disk_mb_s: 12.5,
                cpu_temp: Some(78.0),
            }
        })
        .collect();
    recompute(s);
}
