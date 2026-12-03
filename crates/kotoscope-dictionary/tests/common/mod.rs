//! Shared helpers for the integration tests.
#![allow(dead_code)]

use kotoscope_core::{
    ActiveContext, DictEntry, InputSensitivity, Layer, ProjectId, Provenance, Reading,
    ReadingSource, TermKind,
};
use kotoscope_dictionary::{ProjectRecord, Store};

pub fn entry(surface: &str, readings: &[&str], layer: Layer) -> DictEntry {
    let rs = readings
        .iter()
        .map(|r| Reading::new(r, ReadingSource::Lexicon, 0.8).unwrap())
        .collect();
    let mut e = DictEntry::new(surface, rs, TermKind::TechTerm, layer).unwrap();
    e.provenance.push(Provenance {
        source_id: "src".into(),
        path: Some("README.md".into()),
        line: Some(1),
        extractor: "test".into(),
    });
    e
}

pub fn ctx(project: Option<&str>) -> ActiveContext {
    ActiveContext {
        project: project.map(|p| ProjectId::new(p).unwrap()),
        sensitivity: InputSensitivity::Normal,
        ..Default::default()
    }
}

pub fn pid(id: &str) -> ProjectId {
    ProjectId::new(id).unwrap()
}

pub fn project(id: &str, root: &str) -> ProjectRecord {
    ProjectRecord {
        id: pid(id),
        name: id.to_uppercase(),
        root: root.into(),
        role: None,
        created_at: 1_000,
        updated_at: 1_000,
    }
}

pub fn mem() -> Store {
    Store::open_in_memory().unwrap()
}

pub fn surfaces(entries: &[DictEntry]) -> Vec<String> {
    entries.iter().map(|e| e.surface.clone()).collect()
}
