//! Deterministic synthetic dictionary + keystroke workload shared by the criterion bench
//! and `examples/latency.rs`. No external RNG dependency.

#![allow(dead_code)]

use kotoscope_core::{
    ActiveContext, AppId, DictEntry, InputSensitivity, Layer, ProjectId, Reading, ReadingSource,
    Role, TermKind,
};
use kotoscope_ranking::{InMemoryHistory, MatchMode};

/// Basic hiragana used for readings (46 gojūon + dakuten + small kana).
const KANA: &str = "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわをんがぎぐげござじずぜぞだぢづでどばびぶべぼぱぴぷぺぽゃゅょっー";

/// xorshift64* PRNG.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Skewed (Zipf s=0.7) choice of the first kana, so that a few initial characters
/// cover >10% of the dictionary each, like real Japanese readings.
fn first_kana(rng: &mut Rng, chars: &[char]) -> char {
    let n = 46usize;
    let weights: Vec<f64> = (1..=n).map(|k| (k as f64).powf(-0.7)).collect();
    let total: f64 = weights.iter().sum();
    let mut x = rng.unit() as f64 * total;
    for (i, w) in weights.iter().enumerate() {
        if x < *w {
            return chars[i];
        }
        x -= w;
    }
    chars[0]
}

fn random_reading(rng: &mut Rng, chars: &[char]) -> String {
    let len = 2 + rng.below(7); // 2..=8 chars
    let mut s = String::new();
    s.push(first_kana(rng, chars));
    for _ in 1..len {
        // avoid starting-mark issues: only the first char is constrained
        s.push(chars[rng.below(chars.len())]);
    }
    s
}

const KINDS: [TermKind; 8] = [
    TermKind::Library,
    TermKind::Function,
    TermKind::Type,
    TermKind::Product,
    TermKind::Brand,
    TermKind::Person,
    TermKind::BusinessTerm,
    TermKind::Other,
];

fn random_layer(rng: &mut Rng) -> Layer {
    match rng.below(100) {
        0..=59 => Layer::global(),
        60..=69 => Layer::user(),
        70..=74 => Layer::temporary(),
        75..=89 => Layer::project(format!("proj{}", rng.below(5))),
        90..=94 => Layer::app(format!("app.{}", rng.below(3))),
        _ => Layer::role(["engineer", "marketing", "bizdev"][rng.below(3)]),
    }
}

/// `n` synthetic entries (1–2 readings each, mixed layers / kinds / weights).
pub fn entries(n: usize, seed: u64) -> Vec<DictEntry> {
    let chars: Vec<char> = KANA.chars().collect();
    let mut rng = Rng::new(seed);
    (0..n)
        .map(|i| {
            let nreadings = 1 + usize::from(rng.below(4) == 0);
            let readings = (0..nreadings)
                .map(|_| {
                    let conf = 0.3 + 0.7 * rng.unit();
                    Reading::new(&random_reading(&mut rng, &chars), ReadingSource::Rule, conf)
                        .expect("synthetic reading is valid")
                })
                .collect();
            let kind = KINDS[rng.below(KINDS.len())];
            let mut e = DictEntry::new(&format!("語{i}"), readings, kind, random_layer(&mut rng))
                .expect("synthetic entry is valid");
            e.weight = rng.unit();
            e
        })
        .collect()
}

/// Context: project proj0, app app.0, engineer role.
pub fn context() -> ActiveContext {
    ActiveContext {
        project: Some(ProjectId::new("proj0").expect("valid id")),
        app: Some(AppId("app.0".into())),
        role: Some(Role::Engineer),
        document: None,
        sensitivity: InputSensitivity::Normal,
    }
}

/// A history with `n` learned selections drawn from `entries`.
pub fn history(entries: &[DictEntry], n: usize, seed: u64) -> InMemoryHistory {
    let mut rng = Rng::new(seed);
    let mut h = InMemoryHistory::new();
    for _ in 0..n {
        let e = &entries[rng.below(entries.len())];
        h.record(&e.readings[0].kana, &e.surface);
    }
    h
}

/// Keystroke workload: for `words` random entries, every prefix of the reading
/// (Prefix mode, as typed) followed by the full reading in Exact mode (conversion key).
pub fn keystrokes(entries: &[DictEntry], words: usize, seed: u64) -> Vec<(String, MatchMode)> {
    let mut rng = Rng::new(seed);
    let mut out = Vec::new();
    for _ in 0..words {
        let r = &entries[rng.below(entries.len())].readings[0].kana;
        let mut prefix = String::new();
        for c in r.chars() {
            prefix.push(c);
            out.push((prefix.clone(), MatchMode::Prefix));
        }
        out.push((r.clone(), MatchMode::Exact));
    }
    out
}
