//! The input state machine shared by the native IME front-ends.
//!
//! ```text
//!            char                Space / F6–F10 / Tab
//!   Empty ─────────▶ Composing ───────────────────────▶ Converting
//!     ▲   Esc / BS     │  ▲            Esc / BS            │
//!     └────────────────┘  └──────────────────────────────────┘
//!     ▲              Enter (commit)                          │
//!     └──────────────────────────────────────────────────────┘ Enter (commit)
//! ```
//!
//! Keys with Ctrl or Meta, and navigation keys while nothing is being composed, are not
//! consumed (`consumed == false`) so the application receives its shortcuts.

use kotoscope_core::kana::to_katakana;
use kotoscope_core::InputSensitivity;
use kotoscope_protocol::{CandidateWindow, CompositionState, InputMode, Key, KeyEvent, Segment};

use crate::engine::{dedup_candidates, ConversionEngine};
use crate::plan::{self, kana_text, raw_text, ConvSeg};
use crate::romaji::{self, kana_to_romaji, Atom, AtomKind};
use crate::width::{cycle_ascii_case, to_fullwidth_ascii, to_halfwidth_katakana};

/// Default upper bound of the preedit length (Unicode scalar values). Further characters
/// are ignored (not an error).
pub const MAX_PREEDIT_CHARS: usize = 256;

/// Composer settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposerConfig {
    /// Show the first conversion candidates in the preedit while typing (default off).
    pub live_conversion: bool,
    /// Maximum preedit length in characters (default [`MAX_PREEDIT_CHARS`]).
    pub max_preedit_chars: usize,
    /// Maximum candidates requested for predictions and ASCII lookups.
    pub candidate_limit: usize,
    /// Candidates per page for PageUp / PageDown.
    pub page_size: usize,
}

impl Default for ComposerConfig {
    fn default() -> Self {
        ComposerConfig {
            live_conversion: false,
            max_preedit_chars: MAX_PREEDIT_CHARS,
            candidate_limit: 20,
            page_size: 9,
        }
    }
}

/// Learning hook: called once per committed segment. This crate stores nothing; the
/// caller decides whether to learn (e.g. only when
/// [`InputSensitivity::allows_learning`]).
pub trait CommitObserver {
    /// `reading` is the hiragana reading (the typed keys for English segments, the
    /// dictionary reading for predictions); `surface` is the committed text.
    fn on_commit(&mut self, reading: &str, surface: &str);
}

impl<F: FnMut(&str, &str)> CommitObserver for F {
    fn on_commit(&mut self, reading: &str, surface: &str) {
        self(reading, surface)
    }
}

/// Coarse state of the composer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Nothing is being composed.
    Empty,
    /// Kana (or direct ASCII) input in progress.
    Composing,
    /// Segments are being converted / candidates selected.
    Converting,
}

#[derive(Debug, Clone)]
struct Conversion {
    segs: Vec<ConvSeg>,
    focus: usize,
    window: bool,
}

/// Romaji/kana composition and conversion state machine.
///
/// Feed every key with [`Composer::handle`] and render the returned
/// [`CompositionState`]. The composer performs no I/O.
pub struct Composer<E> {
    engine: E,
    config: ComposerConfig,
    mode: InputMode,
    sensitivity: InputSensitivity,
    atoms: Vec<Atom>,
    pending: String,
    /// Caret position as an atom index (`pending` sits at the caret).
    cursor: usize,
    /// Direct ASCII input (started with Shift+letter) until the composition ends.
    ascii: bool,
    conversion: Option<Conversion>,
    observer: Option<Box<dyn CommitObserver + Send>>,
}

impl<E: ConversionEngine> Composer<E> {
    /// Composer with the default configuration, in hiragana mode.
    pub fn new(engine: E) -> Self {
        Self::with_config(engine, ComposerConfig::default())
    }

    /// Composer with `config`.
    pub fn with_config(engine: E, config: ComposerConfig) -> Self {
        Composer {
            engine,
            config,
            mode: InputMode::Hiragana,
            sensitivity: InputSensitivity::default(),
            atoms: Vec::new(),
            pending: String::new(),
            cursor: 0,
            ascii: false,
            conversion: None,
            observer: None,
        }
    }

    /// The conversion engine.
    pub fn engine(&self) -> &E {
        &self.engine
    }

    /// Current configuration.
    pub fn config(&self) -> &ComposerConfig {
        &self.config
    }

    /// Enable or disable live conversion.
    pub fn set_live_conversion(&mut self, on: bool) {
        self.config.live_conversion = on;
    }

    /// Register the learning hook (replaces the previous one).
    pub fn set_commit_observer(&mut self, observer: impl CommitObserver + Send + 'static) {
        self.observer = Some(Box::new(observer));
    }

    /// Coarse state.
    pub fn phase(&self) -> Phase {
        if self.conversion.is_some() {
            Phase::Converting
        } else if self.atoms.is_empty() && self.pending.is_empty() {
            Phase::Empty
        } else {
            Phase::Composing
        }
    }

    /// The user's input mode. While the field is sensitive the effective mode reported in
    /// [`CompositionState::mode`] is [`InputMode::Direct`], but this value is kept.
    pub fn mode(&self) -> InputMode {
        self.mode
    }

    /// Sensitivity of the focused field.
    pub fn sensitivity(&self) -> InputSensitivity {
        self.sensitivity
    }

    /// Set the sensitivity of the focused field. [`InputSensitivity::Sensitive`] discards
    /// any composition (without committing) and makes every key pass through
    /// (`consumed == false`) until another sensitivity is set.
    pub fn set_sensitivity(&mut self, sensitivity: InputSensitivity) {
        self.sensitivity = sensitivity;
        if sensitivity == InputSensitivity::Sensitive {
            self.clear();
        }
    }

    /// Change the input mode. Switching to [`InputMode::Direct`] commits the composition;
    /// switching between hiragana and katakana keeps it.
    pub fn set_mode(&mut self, mode: InputMode) -> CompositionState {
        let commit = if mode == InputMode::Direct {
            self.take_commit()
        } else {
            None
        };
        self.mode = mode;
        self.snapshot(true, commit)
    }

    /// Current state without processing a key (`consumed == false`).
    pub fn state(&self) -> CompositionState {
        self.snapshot(false, None)
    }

    /// Discard the composition without committing.
    pub fn reset(&mut self) -> CompositionState {
        self.clear();
        self.snapshot(true, None)
    }

    /// Commit whatever is shown (e.g. the application requested it, or focus moved).
    pub fn commit_all(&mut self) -> CompositionState {
        let commit = self.take_commit();
        self.snapshot(true, commit)
    }

    /// Process one key event.
    pub fn handle(&mut self, ev: &KeyEvent) -> CompositionState {
        if self.sensitivity == InputSensitivity::Sensitive {
            return self.passthrough();
        }
        match ev.key {
            Key::ToggleInputMode => {
                let to = if self.mode == InputMode::Direct {
                    InputMode::Hiragana
                } else {
                    InputMode::Direct
                };
                return self.set_mode(to);
            }
            Key::Eisu => return self.set_mode(InputMode::Direct),
            Key::Kana => return self.set_mode(InputMode::Hiragana),
            _ => {}
        }
        if self.mode == InputMode::Direct || ev.modifiers.ctrl || ev.modifiers.meta {
            return self.passthrough();
        }
        match self.phase() {
            Phase::Empty => self.on_empty(ev),
            Phase::Composing => self.on_composing(ev),
            Phase::Converting => self.on_converting(ev),
        }
    }

    // ---- key handlers -------------------------------------------------------------

    fn on_empty(&mut self, ev: &KeyEvent) -> CompositionState {
        match ev.key {
            Key::Char(c) if !c.is_control() && c != ' ' => {
                self.insert_char(c);
                self.snapshot(true, None)
            }
            _ => self.passthrough(),
        }
    }

    fn on_composing(&mut self, ev: &KeyEvent) -> CompositionState {
        match ev.key {
            Key::Space | Key::Char(' ') if self.ascii => {
                if self.len() < self.config.max_preedit_chars {
                    self.insert_atoms(vec![Atom::literal(' ')]);
                }
            }
            Key::Space | Key::Char(' ') => self.start_conversion(),
            Key::Char(c) if c.is_control() => return self.passthrough(),
            Key::Char(c) => self.insert_char(c),
            Key::Enter => {
                let commit = self.take_commit();
                return self.snapshot(true, commit);
            }
            Key::Backspace => self.backspace(),
            Key::Delete => {
                self.flush_pending();
                if self.cursor < self.atoms.len() {
                    self.remove_atom(self.cursor);
                }
                self.clear_if_empty();
            }
            Key::Escape => self.clear(),
            Key::Left => {
                self.flush_pending();
                self.cursor = self.cursor.saturating_sub(1);
            }
            Key::Right => {
                self.flush_pending();
                self.cursor = (self.cursor + 1).min(self.atoms.len());
            }
            Key::Home => {
                self.flush_pending();
                self.cursor = 0;
            }
            Key::End => {
                self.flush_pending();
                self.cursor = self.atoms.len();
            }
            Key::Tab if !ev.modifiers.shift => self.predict(),
            Key::F6 | Key::F7 | Key::F8 | Key::F9 | Key::F10 => {
                self.flush_pending();
                let n = self.atoms.len();
                let seg = plan::segment_for_range(
                    &self.engine,
                    &self.atoms,
                    0,
                    n,
                    self.config.candidate_limit,
                );
                self.conversion = Some(Conversion {
                    segs: vec![seg],
                    focus: 0,
                    window: false,
                });
                self.apply_function_key(ev.key);
            }
            _ => {}
        }
        self.snapshot(true, None)
    }

    fn on_converting(&mut self, ev: &KeyEvent) -> CompositionState {
        let shift = ev.modifiers.shift;
        match ev.key {
            Key::Space | Key::Char(' ') | Key::Tab => {
                self.move_candidate(if shift { -1 } else { 1 })
            }
            Key::Char(c) if c.is_control() => return self.passthrough(),
            Key::Char(c) => {
                let commit = self.take_commit();
                self.insert_char(c);
                return self.snapshot(true, commit);
            }
            Key::Enter => {
                let commit = self.take_commit();
                return self.snapshot(true, commit);
            }
            Key::Backspace | Key::Escape => {
                self.conversion = None;
                self.cursor = self.atoms.len();
            }
            Key::Down => self.move_candidate(1),
            Key::Up => self.move_candidate(-1),
            Key::PageDown => self.move_page(true),
            Key::PageUp => self.move_page(false),
            Key::Left if shift => self.resize(false),
            Key::Right if shift => self.resize(true),
            Key::Left => self.move_focus(|f, _| f.saturating_sub(1)),
            Key::Right => self.move_focus(|f, n| (f + 1).min(n - 1)),
            Key::Home => self.move_focus(|_, _| 0),
            Key::End => self.move_focus(|_, n| n - 1),
            Key::F6 | Key::F7 | Key::F8 | Key::F9 | Key::F10 => self.apply_function_key(ev.key),
            _ => {}
        }
        self.snapshot(true, None)
    }

    // ---- composition editing --------------------------------------------------------

    fn len(&self) -> usize {
        self.atoms.len() + self.pending.chars().count()
    }

    fn clear(&mut self) {
        self.atoms.clear();
        self.pending.clear();
        self.cursor = 0;
        self.ascii = false;
        self.conversion = None;
    }

    fn clear_if_empty(&mut self) {
        if self.len() == 0 {
            self.clear();
        }
    }

    fn insert_atoms(&mut self, atoms: Vec<Atom>) {
        let n = atoms.len();
        self.atoms.splice(self.cursor..self.cursor, atoms);
        self.cursor += n;
    }

    fn flush_pending(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let mut out = Vec::new();
        romaji::flush(&mut self.pending, &mut out);
        self.insert_atoms(out);
    }

    fn insert_char(&mut self, c: char) {
        // Each key grows the display by at most one character (see `romaji::feed`).
        if self.len() >= self.config.max_preedit_chars {
            return;
        }
        if !self.ascii && c.is_ascii_uppercase() {
            self.flush_pending();
            self.ascii = true;
        }
        if self.ascii {
            self.insert_atoms(vec![Atom::literal(c)]);
            return;
        }
        let mut out = Vec::new();
        romaji::feed(&mut self.pending, c, &mut out);
        self.insert_atoms(out);
    }

    fn backspace(&mut self) {
        if self.pending.pop().is_none() && self.cursor > 0 {
            self.remove_atom(self.cursor - 1);
            self.cursor -= 1;
        }
        self.clear_if_empty();
    }

    /// Remove one atom, re-spelling the typed keys of a syllable that lost a character.
    fn remove_atom(&mut self, i: usize) {
        let removed = self.atoms.remove(i);
        let group_from = |atoms: &[Atom], h: usize| {
            let g = (h + 1..atoms.len())
                .find(|&k| !atoms[k].raw.is_empty())
                .unwrap_or(atoms.len());
            kana_to_romaji(&kana_text(&atoms[h..g]))
        };
        if removed.raw.is_empty() {
            if let Some(h) = (0..i).rev().find(|&k| !self.atoms[k].raw.is_empty()) {
                if self.atoms[h].kind == AtomKind::Kana {
                    self.atoms[h].raw = group_from(&self.atoms, h);
                }
            }
        } else if i < self.atoms.len() && self.atoms[i].raw.is_empty() {
            self.atoms[i].raw = group_from(&self.atoms, i);
        }
    }

    // ---- conversion ------------------------------------------------------------------

    fn start_conversion(&mut self) {
        self.flush_pending();
        let segs = plan::plan(&self.engine, &self.atoms, 0, self.config.candidate_limit);
        if !segs.is_empty() {
            self.conversion = Some(Conversion {
                segs,
                focus: 0,
                window: false,
            });
        }
    }

    fn predict(&mut self) {
        let limit = self.config.candidate_limit;
        let reading = kana_text(&self.atoms);
        let mut cands = if self.ascii {
            Vec::new()
        } else {
            self.engine.predict(&reading, limit)
        };
        let mut typed = raw_text(&self.atoms, 0, self.atoms.len());
        typed.push_str(&self.pending);
        if !typed.is_empty() && typed.chars().all(|c| c.is_ascii_alphabetic()) {
            cands.extend(self.engine.convert_ascii(&typed, limit));
        }
        dedup_candidates(&mut cands);
        if cands.is_empty() {
            return;
        }
        self.flush_pending();
        let n = self.atoms.len();
        let seg = ConvSeg {
            start: 0,
            end: n,
            reading: kana_text(&self.atoms),
            candidates: cands,
            selected: 0,
            english: false,
            predicted: true,
        };
        self.conversion = Some(Conversion {
            segs: vec![seg],
            focus: 0,
            window: true,
        });
    }

    fn move_candidate(&mut self, delta: isize) {
        if let Some(conv) = self.conversion.as_mut() {
            let seg = &mut conv.segs[conv.focus];
            let n = seg.candidates.len() as isize;
            // The first move opens the window and already advances (Space Space → 2nd).
            conv.window = true;
            seg.selected = (seg.selected as isize + delta).rem_euclid(n) as usize;
        }
    }

    fn move_page(&mut self, down: bool) {
        let page = self.config.page_size.max(1);
        if let Some(conv) = self.conversion.as_mut() {
            conv.window = true;
            let seg = &mut conv.segs[conv.focus];
            let last = seg.candidates.len() - 1;
            seg.selected = if down {
                (seg.selected + page).min(last)
            } else {
                seg.selected.saturating_sub(page)
            };
        }
    }

    fn move_focus(&mut self, f: impl Fn(usize, usize) -> usize) {
        if let Some(conv) = self.conversion.as_mut() {
            conv.focus = f(conv.focus, conv.segs.len());
            conv.window = false;
        }
    }

    fn resize(&mut self, grow: bool) {
        let Some(conv) = self.conversion.as_mut() else {
            return;
        };
        let (start, end) = (conv.segs[conv.focus].start, conv.segs[conv.focus].end);
        let new_end = match grow {
            true if end < self.atoms.len() => end + 1,
            false if end - start > 1 => end - 1,
            _ => return,
        };
        let limit = self.config.candidate_limit;
        let head = plan::segment_for_range(&self.engine, &self.atoms, start, new_end, limit);
        let rest = plan::plan(&self.engine, &self.atoms[new_end..], new_end, limit);
        conv.segs.truncate(conv.focus);
        conv.segs.push(head);
        conv.segs.extend(rest);
        conv.window = false;
    }

    fn apply_function_key(&mut self, key: Key) {
        let Some(conv) = self.conversion.as_mut() else {
            return;
        };
        conv.window = false;
        let seg = &mut conv.segs[conv.focus];
        let kana = kana_text(&self.atoms[seg.start..seg.end]);
        let raw = raw_text(&self.atoms, seg.start, seg.end);
        let current = seg.surface().to_string();
        let (form, note) = match key {
            Key::F6 => (kana, "ひらがな"),
            Key::F7 => (to_katakana(&kana), "カタカナ"),
            Key::F8 => (to_halfwidth_katakana(&kana), "半角カタカナ"),
            Key::F9 => (
                cycle_ascii_case(&current, &to_fullwidth_ascii(&raw)),
                "全角英数",
            ),
            _ => (cycle_ascii_case(&current, &raw), "半角英数"),
        };
        seg.select_or_push(form, note);
    }

    /// Commit everything, notify the observer, and clear. `None` if nothing to commit.
    fn take_commit(&mut self) -> Option<String> {
        let segs: Vec<(String, String)> = match self.phase() {
            Phase::Empty => return None,
            Phase::Converting => self
                .conversion
                .take()
                .map(|c| {
                    c.segs
                        .iter()
                        .map(|s| (s.commit_reading().to_string(), s.surface().to_string()))
                        .collect()
                })
                .unwrap_or_default(),
            Phase::Composing => {
                self.flush_pending();
                if self.live_active() {
                    self.live_segments()
                        .iter()
                        .map(|s| (s.commit_reading().to_string(), s.surface().to_string()))
                        .collect()
                } else {
                    vec![(kana_text(&self.atoms), self.display(&self.atoms))]
                }
            }
        };
        self.clear();
        if let Some(o) = self.observer.as_mut() {
            for (r, s) in &segs {
                o.on_commit(r, s);
            }
        }
        Some(segs.into_iter().map(|(_, s)| s).collect())
    }

    // ---- rendering ---------------------------------------------------------------------

    fn display(&self, atoms: &[Atom]) -> String {
        let text = kana_text(atoms);
        if self.mode == InputMode::Katakana {
            to_katakana(&text)
        } else {
            text
        }
    }

    fn live_active(&self) -> bool {
        self.config.live_conversion
            && self.mode == InputMode::Hiragana
            && !self.ascii
            && !self.atoms.is_empty()
            && self.cursor == self.atoms.len()
    }

    fn live_segments(&self) -> Vec<ConvSeg> {
        plan::plan(&self.engine, &self.atoms, 0, self.config.candidate_limit)
    }

    fn passthrough(&self) -> CompositionState {
        self.snapshot(false, None)
    }

    fn snapshot(&self, consumed: bool, commit: Option<String>) -> CompositionState {
        if self.sensitivity == InputSensitivity::Sensitive {
            return CompositionState {
                consumed,
                commit,
                mode: InputMode::Direct,
                ..CompositionState::default()
            };
        }
        let (segments, cursor, candidates) = match (&self.conversion, self.phase()) {
            (Some(conv), _) => self.converting_view(conv),
            (None, Phase::Empty) => (Vec::new(), 0, None),
            (None, _) => self.composing_view(),
        };
        CompositionState {
            consumed,
            segments,
            cursor,
            candidates,
            commit,
            mode: self.mode,
        }
    }

    fn composing_view(&self) -> (Vec<Segment>, u32, Option<CandidateWindow>) {
        if self.live_active() {
            let mut segs: Vec<Segment> = self
                .live_segments()
                .iter()
                .map(|s| Segment {
                    text: s.surface().to_string(),
                    reading: s.reading.clone(),
                    focused: false,
                    converted: false,
                })
                .collect();
            if !self.pending.is_empty() {
                segs.push(Segment {
                    text: self.pending.clone(),
                    reading: self.pending.clone(),
                    focused: false,
                    converted: false,
                });
            }
            let cursor = segs.iter().map(|s| s.text.chars().count()).sum::<usize>();
            return (segs, cursor as u32, None);
        }
        let (before, after) = self.atoms.split_at(self.cursor);
        let text = format!(
            "{}{}{}",
            self.display(before),
            self.pending,
            self.display(after)
        );
        let reading = format!("{}{}{}", kana_text(before), self.pending, kana_text(after));
        let cursor = self.cursor + self.pending.chars().count();
        let seg = Segment {
            text,
            reading,
            focused: false,
            converted: false,
        };
        (vec![seg], cursor as u32, None)
    }

    fn converting_view(&self, conv: &Conversion) -> (Vec<Segment>, u32, Option<CandidateWindow>) {
        let segments: Vec<Segment> = conv
            .segs
            .iter()
            .enumerate()
            .map(|(i, s)| Segment {
                text: s.surface().to_string(),
                reading: s.reading.clone(),
                focused: i == conv.focus,
                converted: true,
            })
            .collect();
        let cursor: usize = segments[..=conv.focus]
            .iter()
            .map(|s| s.text.chars().count())
            .sum();
        let candidates = conv.window.then(|| {
            let seg = &conv.segs[conv.focus];
            CandidateWindow {
                items: seg.candidates.clone(),
                selected: seg.selected as u32,
            }
        });
        (segments, cursor as u32, candidates)
    }
}
