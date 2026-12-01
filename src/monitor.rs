// Live bottleneck detection: sample CPU / GPU / RAM / disk while a game is
// running and diagnose which resource saturates first.

use crate::analyze::{Component, Severity};
use crate::i18n::t;
use crate::tf;
use serde::Serialize;
use std::time::Instant;
use sysinfo::{Components, Disks, Gpus, System};

#[derive(Serialize, Clone, Debug, Default)]
pub struct Sample {
    pub cpu_total: f32,
    pub cpu_max_core: f32,
    pub gpu_util: Option<f32>,
    pub vram_pct: Option<f32>,
    pub gpu_identity: Option<String>,
    pub ram_pct: f32,
    pub swap_used_mb: f32,
    pub disk_busy_pct: Option<f32>,
    pub disk_mb_s: f32,
    pub cpu_temp: Option<f32>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Diagnosis {
    pub severity: Severity,
    pub component: Component,
    pub title: String,
    pub advice: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct Summary {
    pub samples: usize,
    pub avg: Sample,
    pub p95: Sample,
    pub diagnoses: Vec<Diagnosis>,
}

// Samples live system load; call [`Sampler::sample`] at a steady interval
// (CPU usage is measured as a delta between calls).
pub struct Sampler {
    sys: System,
    gpus: Option<Gpus>,
    disks: Disks,
    comps: Components,
    io: diskio::DiskIo,
    last: Instant,
    selected_gpu: Option<String>,
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}

impl Sampler {
    pub fn new() -> Self {
        let mut sys = System::new().expect("system info");
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        Self {
            sys,
            gpus: Gpus::new_with_refreshed_list().ok(),
            disks: Disks::new_with_refreshed_list()
                .unwrap_or_else(|_| Disks::new().expect("disks")),
            comps: Components::new_with_refreshed_list()
                .unwrap_or_else(|_| Components::new().expect("components")),
            io: diskio::DiskIo::new(),
            last: Instant::now(),
            selected_gpu: None,
        }
    }

    pub fn set_selected_gpu(&mut self, identity: Option<String>) {
        self.selected_gpu = identity;
    }

    pub fn sample(&mut self) -> Sample {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.disks.refresh(false);
        self.comps.refresh(false);
        if let Some(g) = &mut self.gpus {
            g.refresh(false);
        }
        let dt = self.last.elapsed().as_secs_f32().max(0.05);
        self.last = Instant::now();

        let cpu_max_core = self
            .sys
            .cpus()
            .iter()
            .map(|c| c.usage())
            .fold(0.0, f32::max);

        let selected_gpu = self.selected_gpu.as_deref();
        let gpu_reading = self.gpus.as_ref().and_then(|gpus| {
            let readings = gpus
                .iter()
                .filter_map(|gpu| {
                    let model = gpu.model().unwrap_or_default();
                    let identity =
                        crate::hw::gpu_identity(gpu.pci(), gpu.vendor().unwrap_or_default(), model);
                    let model = model.to_lowercase();
                    let virtual_adapter = [
                        "llvmpipe",
                        "microsoft basic",
                        "virtualbox",
                        "vmware",
                        "virtio",
                        "parsec",
                        "qxl",
                        "bochs",
                    ]
                    .iter()
                    .any(|token| model.contains(token));
                    if virtual_adapter {
                        return None;
                    }
                    let usage = gpu.usage()?;
                    let memory = match (gpu.used_memory(), gpu.total_memory()) {
                        (Some(used), Some(total)) if total > 0 => {
                            Some(used as f32 / total as f32 * 100.0)
                        }
                        _ => None,
                    };
                    Some((identity, usage, memory))
                })
                .collect();
            select_gpu_reading(readings, selected_gpu)
        });
        let (gpu_identity, gpu_util, vram_pct) = gpu_reading
            .map(|(identity, usage, memory)| (Some(identity), Some(usage), memory))
            .unwrap_or((None, None, None));

        let bytes: u64 = self
            .disks
            .iter()
            .map(|d| d.usage().read_bytes + d.usage().written_bytes)
            .sum();

        let cpu_temp = self
            .comps
            .iter()
            .filter(|c| {
                let l = c.label().to_lowercase();
                ["cpu", "package", "tctl", "tdie", "core"]
                    .iter()
                    .any(|k| l.contains(k))
            })
            .filter_map(|c| c.temperature())
            .filter(|t| t.is_finite() && *t > 0.0)
            .fold(None, |acc: Option<f32>, t| {
                Some(acc.map_or(t, |a| a.max(t)))
            });

        Sample {
            cpu_total: self.sys.global_cpu_usage(),
            cpu_max_core,
            gpu_util,
            vram_pct,
            gpu_identity,
            ram_pct: self.sys.used_memory() as f32 / self.sys.total_memory().max(1) as f32 * 100.0,
            swap_used_mb: self.sys.used_swap() as f32 / 1_048_576.0,
            disk_busy_pct: self.io.busy_pct(),
            disk_mb_s: bytes as f32 / 1_048_576.0 / dt,
            cpu_temp,
        }
    }
}

fn select_gpu_reading(
    readings: Vec<(String, f32, Option<f32>)>,
    selected: Option<&str>,
) -> Option<(String, f32, Option<f32>)> {
    if let Some(identity) = selected {
        readings
            .into_iter()
            .find(|(candidate, _, _)| candidate == identity)
    } else {
        readings
            .into_iter()
            .max_by(|left, right| left.1.total_cmp(&right.1))
    }
}

fn mean(xs: impl Iterator<Item = f32>) -> Option<f32> {
    let v: Vec<f32> = xs.collect();
    (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
}

fn p95(xs: impl Iterator<Item = f32>) -> Option<f32> {
    let mut v: Vec<f32> = xs.collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some(
        v[((v.len() as f32 * 0.95).ceil() as usize)
            .saturating_sub(1)
            .min(v.len() - 1)],
    )
}

fn aggregate(
    samples: &[Sample],
    f: impl Fn(Box<dyn Iterator<Item = f32> + '_>) -> Option<f32>,
) -> Sample {
    macro_rules! col {
        ($field:ident) => {
            f(Box::new(samples.iter().map(|s| s.$field)))
        };
        (opt $field:ident) => {
            f(Box::new(samples.iter().filter_map(|s| s.$field)))
        };
    }
    Sample {
        cpu_total: col!(cpu_total).unwrap_or(0.0),
        cpu_max_core: col!(cpu_max_core).unwrap_or(0.0),
        gpu_util: col!(opt gpu_util),
        vram_pct: col!(opt vram_pct),
        gpu_identity: None,
        ram_pct: col!(ram_pct).unwrap_or(0.0),
        swap_used_mb: col!(swap_used_mb).unwrap_or(0.0),
        disk_busy_pct: col!(opt disk_busy_pct),
        disk_mb_s: col!(disk_mb_s).unwrap_or(0.0),
        cpu_temp: col!(opt cpu_temp),
    }
}

pub fn summarize(samples: &[Sample]) -> Summary {
    let avg = aggregate(samples, |it| mean(it));
    let p = aggregate(samples, |it| p95(it));
    let swap_growth = match (samples.first(), samples.last()) {
        (Some(a), Some(b)) => b.swap_used_mb - a.swap_used_mb,
        _ => 0.0,
    };
    Summary {
        samples: samples.len(),
        diagnoses: diagnose(&avg, &p, swap_growth),
        avg,
        p95: p,
    }
}

// Turn averaged load into an ordered list of bottlenecks.
pub fn diagnose(avg: &Sample, p95: &Sample, swap_growth_mb: f32) -> Vec<Diagnosis> {
    use Component::*;
    use Severity::*;
    let mut out = Vec::new();
    let d = |severity, component, title: String, advice: &str| Diagnosis {
        severity,
        component,
        title,
        advice: advice.into(),
    };

    let gpu_busy = avg.gpu_util.is_some_and(|g| g >= 90.0);
    let gpu_idle = avg.gpu_util.is_none_or(|g| g < 85.0);

    if gpu_busy {
        out.push(d(Warn, Gpu,
            tf!("گلوگاه: کارت گرافیک (میانگین مصرف {:.0}٪). GPU با تمام توان کار می‌کند.", "Bottleneck: GPU (average {:.0}% busy). The GPU is fully loaded.", avg.gpu_util.unwrap()),
            t("این حالت طبیعی و مطلوب در بازی است. برای FPS بیشتر: رزولوشن/سایه/Anti-aliasing را کم کنید یا DLSS/FSR را روشن کنید.",
              "This is normal and desirable in games. For more FPS lower resolution/shadows/AA or enable DLSS/FSR.")));
    }
    if gpu_idle && (avg.cpu_total >= 85.0 || avg.cpu_max_core >= 92.0) {
        let single = avg.cpu_total < 70.0;
        let title = if single {
            tf!(
                "گلوگاه: پردازنده (تک‌هسته). یک هسته در {:.0}٪ است در حالی که کل CPU {:.0}٪ و GPU بیکار است.",
                "Bottleneck: CPU (single-thread). One core sits at {:.0}% while total CPU is {:.0}% and the GPU waits.",
                avg.cpu_max_core,
                avg.cpu_total
            )
        } else {
            tf!(
                "گلوگاه: پردازنده. مصرف کل CPU {:.0}٪ است و GPU منتظر می‌ماند.",
                "Bottleneck: CPU. Total CPU is {:.0}% and the GPU is waiting.",
                avg.cpu_total
            )
        };
        out.push(d(Critical, Cpu, title,
            t("تنظیمات وابسته به CPU (فاصله دید، تراکم جمعیت، فیزیک) را کم کنید، برنامه‌های پس‌زمینه را ببندید؛ ارتقای CPU بیشترین اثر را دارد.",
              "Lower CPU-bound settings (view distance, crowd density, physics), close background apps; a CPU upgrade helps most.")));
    }
    if avg.gpu_util.is_none() {
        out.push(d(
            Info,
            Gpu,
            t(
                "مصرف GPU قابل خواندن نیست؛ تشخیص گلوگاه گرافیک ممکن نشد.",
                "GPU usage is not readable; GPU bottleneck could not be assessed.",
            )
            .into(),
            t(
                "درایور رسمی NVIDIA/AMD را نصب کنید.",
                "Install the official NVIDIA/AMD driver.",
            ),
        ));
    }
    if let Some(v) = p95.vram_pct.filter(|v| *v >= 95.0) {
        out.push(d(
            Critical,
            Vram,
            tf!(
                "حافظه گرافیک پر شده است ({:.0}٪).",
                "VRAM is full ({:.0}%).",
                v
            ),
            t(
                "کیفیت Textures را کم کنید؛ پر شدن VRAM باعث استاتر شدید می‌شود.",
                "Lower Texture quality; full VRAM causes heavy stutter.",
            ),
        ));
    }
    if p95.ram_pct >= 90.0 || swap_growth_mb > 256.0 {
        out.push(d(
            Critical,
            Ram,
            tf!(
                "رم کم است: مصرف تا {:.0}٪ رسید و {:.0} مگابایت به Swap منتقل شد.",
                "RAM is short: usage peaked at {:.0}% and {:.0} MB spilled to swap.",
                p95.ram_pct,
                swap_growth_mb.max(0.0)
            ),
            t(
                "برنامه‌های دیگر را ببندید یا رم را ارتقا دهید.",
                "Close other programs or add more RAM.",
            ),
        ));
    } else if p95.ram_pct >= 80.0 {
        out.push(d(
            Warn,
            Ram,
            tf!(
                "مصرف رم بالاست ({:.0}٪).",
                "RAM usage is high ({:.0}%).",
                p95.ram_pct
            ),
            t(
                "مرورگر و برنامه‌های اضافه را هنگام بازی ببندید.",
                "Close the browser and extra apps while gaming.",
            ),
        ));
    }
    if let Some(b) = p95.disk_busy_pct.filter(|b| *b >= 90.0) {
        out.push(d(
            Warn,
            Storage,
            tf!(
                "دیسک در لحظات اوج {:.0}٪ مشغول است (احتمال استاتر هنگام لود).",
                "Disk is {:.0}% busy at peaks (likely loading stutter).",
                b
            ),
            t("بازی را روی SSD نصب کنید.", "Install the game on an SSD."),
        ));
    }
    if let Some(tmp) = p95.cpu_temp.filter(|t| *t >= 95.0) {
        out.push(d(
            Critical,
            Cpu,
            tf!(
                "دمای پردازنده {:.0}°C است؛ احتمال Thermal Throttling.",
                "CPU temperature is {:.0}°C; thermal throttling likely.",
                tmp
            ),
            t(
                "خمیر سیلیکون و فن‌ها را بررسی کنید.",
                "Check thermal paste and cooling.",
            ),
        ));
    }
    if out.iter().all(|x| x.severity <= Info) {
        out.push(d(Ok, Balance,
            t("هیچ منبعی اشباع نشد. اگر در حین بازی اجرا شده، احتمالاً FPS قفل (V-Sync/FPS cap) است یا بازی سبک است.",
              "No resource saturated. If a game was running, FPS is probably capped (V-Sync/limit) or the game is light.").into(),
            t("برای تشخیص دقیق، پایش را حین یک صحنه سنگین بازی اجرا کنید.", "Run the monitor during a heavy in-game scene for a precise diagnosis.")));
    }
    out.sort_by_key(|x| std::cmp::Reverse(x.severity));
    out
}

// Disk "busy" percentage. Only Linux exposes this cheaply (/proc/diskstats).
mod diskio {
    #[cfg(target_os = "linux")]
    pub struct DiskIo {
        last: Option<(std::time::Instant, std::collections::HashMap<String, u64>)>,
    }

    #[cfg(target_os = "linux")]
    impl DiskIo {
        pub fn new() -> Self {
            let mut s = Self { last: None };
            s.busy_pct();
            s
        }

        fn read() -> std::collections::HashMap<String, u64> {
            let mut m = std::collections::HashMap::new();
            if let Ok(src) = std::fs::read_to_string("/proc/diskstats") {
                for line in src.lines() {
                    let f: Vec<&str> = line.split_whitespace().collect();
                    if f.len() < 13 {
                        continue;
                    }
                    let name = f[2];
                    // Whole physical devices only.
                    let whole = std::path::Path::new(&format!("/sys/block/{name}/device")).exists();
                    if whole && let Ok(ticks) = f[12].parse() {
                        m.insert(name.to_string(), ticks);
                    }
                }
            }
            m
        }

        pub fn busy_pct(&mut self) -> Option<f32> {
            let now = std::time::Instant::now();
            let cur = Self::read();
            let res = self.last.as_ref().and_then(|(t, prev)| {
                let ms = now.duration_since(*t).as_millis().max(1) as f32;
                cur.iter()
                    .filter_map(|(k, v)| {
                        prev.get(k)
                            .map(|p| v.saturating_sub(*p) as f32 / ms * 100.0)
                    })
                    .fold(None, |a: Option<f32>, x| Some(a.map_or(x, |a| a.max(x))))
                    .map(|x| x.min(100.0))
            });
            self.last = Some((now, cur));
            res
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub struct DiskIo;

    #[cfg(not(target_os = "linux"))]
    impl DiskIo {
        pub fn new() -> Self {
            Self
        }
        pub fn busy_pct(&mut self) -> Option<f32> {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(cpu: f32, core: f32, gpu: Option<f32>, ram: f32) -> Sample {
        Sample {
            cpu_total: cpu,
            cpu_max_core: core,
            gpu_util: gpu,
            ram_pct: ram,
            ..Default::default()
        }
    }

    #[test]
    fn detects_gpu_bound() {
        let a = s(45.0, 70.0, Some(98.0), 50.0);
        let d = diagnose(&a, &a, 0.0);
        assert!(
            d.iter()
                .any(|x| x.component == Component::Gpu && x.severity == Severity::Warn)
        );
        assert!(!d.iter().any(|x| x.component == Component::Cpu));
    }

    #[test]
    fn detects_single_thread_cpu_bound() {
        let a = s(40.0, 99.0, Some(60.0), 50.0);
        let d = diagnose(&a, &a, 0.0);
        assert_eq!(d[0].component, Component::Cpu);
    }

    #[test]
    fn detects_ram_pressure() {
        let a = s(40.0, 50.0, Some(60.0), 95.0);
        let d = diagnose(&a, &a, 0.0);
        assert!(
            d.iter()
                .any(|x| x.component == Component::Ram && x.severity == Severity::Critical)
        );
    }

    #[test]
    fn selects_requested_gpu_or_busiest_gpu() {
        let readings = vec![
            ("integrated".into(), 24.0, Some(40.0)),
            ("discrete".into(), 91.0, Some(75.0)),
        ];
        let selected = select_gpu_reading(readings.clone(), Some("integrated")).unwrap();
        assert_eq!(selected.0, "integrated");
        let automatic = select_gpu_reading(readings, None).unwrap();
        assert_eq!(automatic.0, "discrete");
        assert!(
            select_gpu_reading(vec![("integrated".into(), 24.0, None)], Some("missing")).is_none()
        );
    }
}
