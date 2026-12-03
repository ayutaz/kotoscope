#![allow(dead_code)]

use kotoscope_core::{
    ActiveContext, AppId, DictEntry, InputSensitivity, Layer, ProjectId, Reading, ReadingSource,
    Role, TermKind,
};

/// Entry with a single reading, confidence 1.0 and weight 0.5.
pub fn entry(surface: &str, reading: &str, kind: TermKind, layer: Layer) -> DictEntry {
    entry_full(surface, &[reading], kind, layer, 0.5, 1.0)
}

pub fn entry_full(
    surface: &str,
    readings: &[&str],
    kind: TermKind,
    layer: Layer,
    weight: f32,
    confidence: f32,
) -> DictEntry {
    let readings = readings
        .iter()
        .map(|r| Reading::new(r, ReadingSource::Lexicon, confidence).unwrap())
        .collect();
    let mut e = DictEntry::new(surface, readings, kind, layer).unwrap();
    e.weight = weight;
    e
}

pub fn ctx_project(p: &str) -> ActiveContext {
    ActiveContext {
        project: Some(ProjectId::new(p).unwrap()),
        sensitivity: InputSensitivity::Normal,
        ..Default::default()
    }
}

pub fn ctx_full(project: Option<&str>, app: Option<&str>, role: Option<Role>) -> ActiveContext {
    ActiveContext {
        project: project.map(|p| ProjectId::new(p).unwrap()),
        app: app.map(|a| AppId(a.to_string())),
        role,
        document: None,
        sensitivity: InputSensitivity::Normal,
    }
}

pub fn surfaces(c: &[kotoscope_ranking::Candidate]) -> Vec<&str> {
    c.iter().map(|c| c.surface.as_str()).collect()
}
