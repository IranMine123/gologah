//! Embedded hardware performance tables and fuzzy name matching.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const HARDWARE_JSON: &str = include_str!("../data/hardware.json");

#[derive(Deserialize)]
struct RawDb {
    cpus: BTreeMap<String, u32>,
    gpus: BTreeMap<String, u32>,
}

/// One table row with its pre-tokenized name.
struct Entry {
    key: String,
    tokens: Vec<String>,
    score: u32,
}

pub struct HardwareDb {
    cpus: Vec<Entry>,
    gpus: Vec<Entry>,
}

/// Result of a successful lookup.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Matched {
    pub key: String,
    pub score: u32,
}

/// Reference "top-end" scores used to put CPU and GPU on a common 0–100 scale.
pub const CPU_REF: f32 = 215.0; // Ryzen 7 9800X3D
pub const GPU_REF: f32 = 36000.0; // RTX 4090

pub fn db() -> &'static HardwareDb {
    static DB: OnceLock<HardwareDb> = OnceLock::new();
    DB.get_or_init(|| {
        let raw: RawDb = serde_json::from_str(HARDWARE_JSON).expect("embedded hardware.json is valid");
        let build = |m: BTreeMap<String, u32>| {
            m.into_iter()
                .map(|(key, score)| Entry { tokens: tokenize(&key), key, score })
                .collect()
        };
        HardwareDb { cpus: build(raw.cpus), gpus: build(raw.gpus) }
    })
}

/// Lowercase, strip trademark noise, and split into tokens. Digit/letter
/// boundaries are split too, so "RX 6600XT", "rx 6600 xt" and "i5-8400"
/// / "i5 8400" all normalize identically.
pub fn tokenize(name: &str) -> Vec<String> {
    let lowered = name
        .to_lowercase()
        .replace("(r)", " ")
        .replace("(tm)", " ")
        .replace(['®', '™'], " ");
    let mut tokens = Vec::new();
    for word in lowered.split(|c: char| !c.is_ascii_alphanumeric()) {
        let mut cur = String::new();
        let mut last_digit: Option<bool> = None;
        for ch in word.chars() {
            let d = ch.is_ascii_digit();
            if last_digit.is_some_and(|ld| ld != d) && !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
            }
            cur.push(ch);
            last_digit = Some(d);
        }
        if !cur.is_empty() {
            tokens.push(cur);
        }
    }
    tokens
}

fn contains_seq(hay: &[String], needle: &[String]) -> bool {
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == needle)
}

fn best_match(entries: &[Entry], name: &str) -> Option<Matched> {
    let hay = tokenize(name);
    entries
        .iter()
        .filter(|e| contains_seq(&hay, &e.tokens))
        // Longest token match wins: "rtx 4070 ti super" beats "rtx 4070".
        .max_by_key(|e| (e.tokens.len(), e.tokens.iter().map(|t| t.len()).sum::<usize>()))
        .map(|e| Matched { key: e.key.clone(), score: e.score })
}

impl HardwareDb {
    pub fn cpu(&self, name: &str) -> Option<Matched> {
        best_match(&self.cpus, name)
    }
    pub fn gpu(&self, name: &str) -> Option<Matched> {
        best_match(&self.gpus, name)
    }
    /// Exact-key lookup used for game requirement entries.
    pub fn cpu_key(&self, key: &str) -> Option<u32> {
        self.cpus.iter().find(|e| e.key == key).map(|e| e.score)
    }
    pub fn gpu_key(&self, key: &str) -> Option<u32> {
        self.gpus.iter().find(|e| e.key == key).map(|e| e.score)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_real_world_names() {
        let d = db();
        assert_eq!(d.cpu("Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz").unwrap().key, "i7-8700k");
        assert_eq!(d.cpu("AMD Ryzen 7 5800X3D 8-Core Processor").unwrap().key, "ryzen 7 5800x3d");
        assert_eq!(d.cpu("AMD Ryzen 5 5600X 6-Core Processor").unwrap().key, "ryzen 5 5600x");
        assert_eq!(d.cpu("12th Gen Intel(R) Core(TM) i5-12400F").unwrap().key, "i5-12400f");
        assert_eq!(d.gpu("NVIDIA GeForce RTX 4070 SUPER").unwrap().key, "rtx 4070 super");
        assert_eq!(d.gpu("NVIDIA GeForce RTX 3060 Ti").unwrap().key, "rtx 3060 ti");
        assert_eq!(d.gpu("GA106 [GeForce RTX 3060 Lite Hash Rate]").unwrap().key, "rtx 3060");
        assert_eq!(d.gpu("AMD Radeon RX 7900 XTX").unwrap().key, "rx 7900 xtx");
        assert_eq!(d.gpu("Radeon RX 6600XT").unwrap().key, "rx 6600 xt");
        assert_eq!(d.gpu("NVIDIA GeForce GTX 1060 6GB").unwrap().key, "gtx 1060");
        assert!(d.gpu("Some Unknown Adapter").is_none());
    }
}
