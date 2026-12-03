//! Measures request latency of `kotoscope-engine` on a synthetic dictionary stored in a real
//! SQLite database (temporary directory), and prints p50 / p95 / p99:
//!
//! - `lookup prefix` / `lookup exact`: `Engine::handle(Request::Lookup)` as the macOS IME calls
//!   it (prefix on every key of a reading, exact for the whole reading; limit 8).
//! - `lookup json`: the same prefix lookups including JSON parsing of the request and encoding
//!   of the response (what one `ks_engine_call` does besides the C string copies).
//! - `key`: `Engine::handle(Request::Key)` while typing romaji (Windows engine-side
//!   composition), excluding the conversion key.
//! - `convert`: the Space key that converts the typed reading.
//!
//! Run with: `cargo run --release -p kotoscope-engine --example latency [entries]`

use kotoscope_core::{
    DictEntry, InputSensitivity, Layer, ProjectId, Reading, ReadingSource, TermKind,
};
use kotoscope_dictionary::{ProjectRecord, Store};
use kotoscope_engine::{Engine, EngineOptions};
use kotoscope_protocol::{
    from_json, to_json, Key, KeyEvent, LookupMode, Modifiers, Request, Response,
};
use std::time::{Duration, Instant};

/// Romaji syllables used to build readings (each maps to one or two kana).
const SYLLABLES: &[(&str, &str)] = &[
    ("ka", "か"),
    ("ki", "き"),
    ("ku", "く"),
    ("ke", "け"),
    ("ko", "こ"),
    ("sa", "さ"),
    ("shi", "し"),
    ("su", "す"),
    ("se", "せ"),
    ("so", "そ"),
    ("ta", "た"),
    ("chi", "ち"),
    ("tsu", "つ"),
    ("te", "て"),
    ("to", "と"),
    ("na", "な"),
    ("ni", "に"),
    ("nu", "ぬ"),
    ("ne", "ね"),
    ("no", "の"),
    ("ha", "は"),
    ("hi", "ひ"),
    ("fu", "ふ"),
    ("he", "へ"),
    ("ho", "ほ"),
    ("ma", "ま"),
    ("mi", "み"),
    ("mu", "む"),
    ("me", "め"),
    ("mo", "も"),
    ("ra", "ら"),
    ("ri", "り"),
    ("ru", "る"),
    ("re", "れ"),
    ("ro", "ろ"),
    ("ga", "が"),
    ("gi", "ぎ"),
    ("gu", "ぐ"),
    ("de", "で"),
    ("do", "ど"),
    ("ba", "ば"),
    ("bi", "び"),
    ("pu", "ぷ"),
    ("ya", "や"),
    ("yu", "ゆ"),
];

/// Deterministic xorshift generator (no external crate).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// (romaji, kana) of a random word of 2..=6 syllables.
fn word(rng: &mut Rng) -> (String, String) {
    let n = 2 + rng.below(5);
    let mut romaji = String::new();
    let mut kana = String::new();
    for _ in 0..n {
        let (r, k) = SYLLABLES[rng.below(SYLLABLES.len())];
        romaji.push_str(r);
        kana.push_str(k);
    }
    (romaji, kana)
}

fn pct(sorted: &[Duration], p: f64) -> Duration {
    if sorted.is_empty() {
        return Duration::ZERO;
    }
    sorted[((sorted.len() as f64 - 1.0) * p).round() as usize]
}

fn report(label: &str, mut v: Vec<Duration>) {
    v.sort_unstable();
    println!(
        "{label:<14} n={:>6}  p50={:>8.1?}  p95={:>8.1?}  p99={:>8.1?}  max={:>8.1?}",
        v.len(),
        pct(&v, 0.50),
        pct(&v, 0.95),
        pct(&v, 0.99),
        v.last().copied().unwrap_or_default()
    );
}

fn ok(r: Response) {
    if let Response::Error { code, message } = r {
        panic!("engine error {code}: {message}");
    }
}

fn press(key: Key) -> Request {
    Request::Key {
        event: KeyEvent {
            key,
            modifiers: Modifiers::default(),
        },
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let n: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(100_000);
    let tmp = std::env::temp_dir().join(format!("kotoscope-engine-latency-{}", std::process::id()));
    let data = tmp.join("data");
    let root = tmp.join("repo");
    std::fs::create_dir_all(&root)?;
    let root = std::fs::canonicalize(&root)?;

    // Dictionary: n entries in project "bench" (+ 1/10 as many in global).
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let project = Layer::project("bench");
    let global = Layer::global();
    let mut words = Vec::with_capacity(n);
    let mut project_entries = Vec::with_capacity(n);
    let mut global_entries = Vec::new();
    for i in 0..n {
        let (romaji, kana) = word(&mut rng);
        let layer = if i % 10 == 0 { &global } else { &project };
        let mut e = DictEntry::new(
            &format!("Term{i}"),
            vec![Reading::new(&kana, ReadingSource::Rule, 0.8)?],
            TermKind::TechTerm,
            layer.clone(),
        )?;
        e.weight = (i % 100) as f32 / 100.0;
        if i % 10 == 0 {
            global_entries.push(e);
        } else {
            project_entries.push(e);
        }
        words.push((romaji, kana));
    }
    let t = Instant::now();
    {
        let store = Store::open(&data.join("kotoscope.db"))?;
        store.upsert_project(&ProjectRecord {
            id: ProjectId::new("bench")?,
            name: "bench".into(),
            root: root.to_string_lossy().into_owned(),
            role: None,
            created_at: 0,
            updated_at: 0,
        })?;
        store.apply_generation(&project, &project_entries, "latency")?;
        store.apply_generation(&global, &global_entries, "latency")?;
    }
    let store_time = t.elapsed();

    let t = Instant::now();
    let mut engine = Engine::open(EngineOptions::new(&data))?;
    let open_time = t.elapsed();
    ok(engine.handle(Request::Hello {
        client: "latency".into(),
        protocol_version: kotoscope_protocol::PROTOCOL_VERSION,
    }));
    ok(engine.handle(Request::SetContext {
        app: Some("com.apple.TextEdit".into()),
        sensitivity: InputSensitivity::Normal,
        path_hint: Some(root.to_string_lossy().into_owned()),
    }));
    println!("entries={n} store_write={store_time:.1?} engine_open(index build)={open_time:.1?}");

    let sample: Vec<&(String, String)> =
        (0..2_000).map(|_| &words[rng.below(words.len())]).collect();
    // Warm-up.
    for (_, kana) in sample.iter().take(200) {
        ok(engine.handle(Request::Lookup {
            reading: kana.clone(),
            mode: LookupMode::Prefix,
            limit: 8,
        }));
    }

    let mut prefix = Vec::new();
    let mut exact = Vec::new();
    let mut json = Vec::new();
    for (_, kana) in &sample {
        let chars: Vec<char> = kana.chars().collect();
        for end in 1..=chars.len() {
            let reading: String = chars[..end].iter().collect();
            let req = Request::Lookup {
                reading: reading.clone(),
                mode: LookupMode::Prefix,
                limit: 8,
            };
            let t = Instant::now();
            let r = engine.handle(req.clone());
            prefix.push(t.elapsed());
            std::hint::black_box(r);

            let text = to_json(&req)?;
            let t = Instant::now();
            let parsed: Request = from_json(&text)?;
            let out = to_json(&engine.handle(parsed))?;
            json.push(t.elapsed());
            std::hint::black_box(out);
        }
        let t = Instant::now();
        let r = engine.handle(Request::Lookup {
            reading: kana.clone(),
            mode: LookupMode::Exact,
            limit: 8,
        });
        exact.push(t.elapsed());
        std::hint::black_box(r);
    }

    let mut keys = Vec::new();
    let mut convert = Vec::new();
    for (romaji, _) in sample.iter().take(500) {
        for c in romaji.chars() {
            let t = Instant::now();
            let r = engine.handle(press(Key::Char(c)));
            keys.push(t.elapsed());
            std::hint::black_box(r);
        }
        let t = Instant::now();
        let r = engine.handle(press(Key::Space));
        convert.push(t.elapsed());
        std::hint::black_box(r);
        ok(engine.handle(Request::Reset));
    }

    report("lookup prefix", prefix);
    report("lookup exact", exact);
    report("lookup json", json);
    report("key", keys);
    report("convert", convert);

    drop(engine);
    std::fs::remove_dir_all(&tmp)?;
    Ok(())
}
