use super::{
    active_context, entries_for_context, load_config, load_state, open_store, parse_layer,
};
use crate::cli::DictionaryCmd;
use crate::output::{emit, OutputOpts};
use crate::paths::{write_private_file, DataPaths};
use kotoscope_core::{
    kana::normalize_reading, DictEntry, KotoError, Layer, Reading, ReadingSource, Result, TermKind,
};
use kotoscope_export::{ExportFormat, ExportOptions};
use serde::Serialize;

#[derive(Serialize)]
struct EntryView {
    surface: String,
    readings: Vec<String>,
    kind: String,
    layer: String,
    weight: f32,
    enabled: bool,
}

fn view(e: &DictEntry) -> EntryView {
    EntryView {
        surface: e.surface.clone(),
        readings: e.readings.iter().map(|r| r.kana.clone()).collect(),
        kind: e.kind.as_str().to_string(),
        layer: e.layer.to_string(),
        weight: e.weight,
        enabled: e.enabled,
    }
}

fn render(entries: &[EntryView]) -> String {
    if entries.is_empty() {
        return "no entries".into();
    }
    entries
        .iter()
        .map(|e| {
            format!(
                "{}{:<28} {:<36} {:<14} {}",
                if e.enabled { " " } else { "-" },
                e.surface,
                e.readings.join(", "),
                e.kind,
                e.layer
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn parse_format(s: &str) -> Result<ExportFormat> {
    ExportFormat::parse(s).ok_or_else(|| {
        KotoError::invalid_input(format!(
            "unknown format {s:?}; use mozc, google, microsoft-ime, macos, atok, csv, json or jsonl"
        ))
    })
}

pub fn run(p: &DataPaths, o: OutputOpts, cmd: DictionaryCmd) -> Result<()> {
    if let DictionaryCmd::Reading { surface } = &cmd {
        // Pure computation: works without `init`.
        let gen = kotoscope_reading::ReadingGenerator::new();
        let readings: Vec<Reading> = gen.generate(surface);
        emit(
            o,
            &serde_json::json!({ "surface": surface, "readings": readings }),
            || {
                if readings.is_empty() {
                    format!("no reading could be generated for {surface:?}")
                } else {
                    readings
                        .iter()
                        .map(|r| {
                            format!(
                                "{:<32} {:<10} {:.2}",
                                r.kana,
                                r.source.as_str(),
                                r.confidence
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                }
            },
        );
        return Ok(());
    }
    if let DictionaryCmd::Validate { format, file } = &cmd {
        let fmt = parse_format(format)?;
        let bytes = std::fs::read(file)?;
        let report = kotoscope_export::validate(fmt, &bytes)?;
        let out = ValidationOut {
            format: format.clone(),
            entries: report.entries,
            valid: report.is_valid(),
            warnings: report
                .issues
                .iter()
                .map(|i| IssueOut {
                    line: i.line,
                    code: i.code,
                    message: i.message.clone(),
                })
                .collect(),
        };
        emit(o, &out, || {
            let mut s = format!(
                "{}: valid {format} dictionary ({} entries)",
                file.display(),
                out.entries
            );
            for w in &out.warnings {
                s.push_str(&format!(
                    "\n  warning{}: [{}] {}",
                    w.line.map(|l| format!(" line {l}")).unwrap_or_default(),
                    w.code,
                    w.message
                ));
            }
            s
        });
        return Ok(());
    }

    let cfg = load_config(p)?;
    let store = open_store(p)?;
    match cmd {
        DictionaryCmd::List { layer: None, .. } => {
            let layers = store.list_layers()?;
            emit(o, &layers, || {
                if layers.is_empty() {
                    return "no dictionary layers yet; run `kotoscope scan <dir>`".into();
                }
                layers
                    .iter()
                    .map(|l| {
                        format!(
                            "{:<32} {:>7} entries ({} enabled)  v{}",
                            l.layer.to_string(),
                            l.entries,
                            l.enabled_entries,
                            l.version
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            });
        }
        DictionaryCmd::List {
            layer: Some(layer),
            limit,
        } => {
            let layer = parse_layer(&layer)?;
            let mut entries = store.entries(&layer)?;
            entries.sort_by(|a, b| {
                b.weight
                    .total_cmp(&a.weight)
                    .then_with(|| a.surface.cmp(&b.surface))
            });
            let views: Vec<EntryView> = entries.iter().take(limit).map(view).collect();
            emit(o, &views, || render(&views));
        }
        DictionaryCmd::Search {
            query,
            layer,
            limit,
        } => {
            let layers = layer.map(|l| parse_layer(&l)).transpose()?.map(|l| vec![l]);
            let entries = store.search(&query, layers.as_deref(), limit)?;
            let views: Vec<EntryView> = entries.iter().map(view).collect();
            emit(o, &views, || render(&views));
        }
        DictionaryCmd::Export {
            format,
            layer,
            output,
            all_readings,
            min_confidence,
            dry_run,
        } => {
            let fmt = parse_format(&format)?;
            let entries = if layer.is_empty() {
                let ctx = active_context(&load_state(p)?, &cfg);
                entries_for_context(&store, &ctx)?
            } else {
                let layers = layer
                    .iter()
                    .map(|l| parse_layer(l))
                    .collect::<Result<Vec<Layer>>>()?;
                store.entries_for_layers(&layers)?
            };
            let opts = ExportOptions {
                include_comment: true,
                all_readings,
                min_confidence,
            };
            let mut buf = Vec::new();
            let report = kotoscope_export::export(&entries, fmt, &opts, &mut buf)?;
            // Never hand the user a file that its target IME would reject.
            kotoscope_export::validate(fmt, &buf)?;
            match (&output, dry_run) {
                (Some(path), false) => write_private_file(path, &buf)?,
                (None, false) => {
                    use std::io::Write;
                    let mut out = std::io::stdout().lock();
                    if let Err(e) = out.write_all(&buf).and_then(|_| out.flush()) {
                        if e.kind() != std::io::ErrorKind::BrokenPipe {
                            return Err(e.into());
                        }
                    }
                    if o.json || o.quiet {
                        return Ok(());
                    }
                    // Summary to stderr so stdout stays a clean dictionary file.
                    eprintln!(
                        "exported {} entries ({} skipped)",
                        report.written,
                        report.skipped.len()
                    );
                    return Ok(());
                }
                (_, true) => {}
            }
            emit(
                o,
                &serde_json::json!({
                    "format": format,
                    "written": report.written,
                    "skipped": report.skipped.len(),
                    "output": output.as_ref().map(|x| x.display().to_string()),
                    "dry_run": dry_run,
                }),
                || {
                    format!(
                        "{} {} entries as {format}{} ({} skipped)",
                        if dry_run { "would export" } else { "exported" },
                        report.written,
                        output
                            .as_ref()
                            .map(|x| format!(" to {}", x.display()))
                            .unwrap_or_default(),
                        report.skipped.len()
                    )
                },
            );
        }
        DictionaryCmd::Import {
            file,
            layer,
            dry_run,
        } => {
            let target = layer.map(|l| parse_layer(&l)).transpose()?;
            let f = std::fs::File::open(&file)?;
            let mut r = std::io::BufReader::new(f);
            let report = store.import_jsonl(&mut r, target.as_ref(), dry_run)?;
            emit(o, &report, || {
                format!(
                    "{}: {} added, {} updated, {} unchanged, {} rejected",
                    if dry_run { "dry run" } else { "imported" },
                    report.added,
                    report.updated,
                    report.unchanged,
                    report.rejected.len()
                )
            });
        }
        DictionaryCmd::Add {
            surface,
            reading,
            kind,
            layer,
            dry_run,
        } => {
            let kind = TermKind::parse(&kind)
                .ok_or_else(|| KotoError::invalid_input(format!("unknown kind {kind:?}")))?;
            let layer = layer
                .map(|l| parse_layer(&l))
                .transpose()?
                .unwrap_or_else(Layer::user);
            let r = Reading::new(&reading, ReadingSource::User, 1.0)?;
            let mut e = DictEntry::new(&surface, vec![r], kind, layer)?;
            e.weight = 1.0;
            if !dry_run {
                store.add_user_entry(&e)?;
            }
            emit(o, &view(&e), || {
                format!(
                    "{} {} ({}) to {}",
                    if dry_run { "would add" } else { "added" },
                    e.surface,
                    e.readings[0].kana,
                    e.layer
                )
            });
        }
        DictionaryCmd::Disable {
            surface,
            reading,
            layer,
            dry_run,
        } => toggle(&store, o, &surface, &reading, &layer, false, dry_run)?,
        DictionaryCmd::Enable {
            surface,
            reading,
            layer,
            dry_run,
        } => toggle(&store, o, &surface, &reading, &layer, true, dry_run)?,
        DictionaryCmd::Correct {
            surface,
            old_reading,
            new_reading,
            layer,
            dry_run,
        } => {
            let layer = parse_layer(&layer)?;
            let old = normalize_reading(&old_reading)?;
            let new = normalize_reading(&new_reading)?;
            if !dry_run {
                store.correct_reading(&layer, &surface, &old, &new)?;
            }
            emit(
                o,
                &serde_json::json!({ "surface": surface, "old": old, "new": new, "layer": layer.to_string(), "dry_run": dry_run }),
                || {
                    format!(
                        "{} {surface}: {old} → {new}",
                        if dry_run {
                            "would correct"
                        } else {
                            "corrected"
                        }
                    )
                },
            );
        }
        DictionaryCmd::Reading { .. } | DictionaryCmd::Validate { .. } => {}
    }
    Ok(())
}

fn toggle(
    store: &kotoscope_dictionary::Store,
    o: OutputOpts,
    surface: &str,
    reading: &str,
    layer: &str,
    enabled: bool,
    dry_run: bool,
) -> Result<()> {
    let layer = parse_layer(layer)?;
    let reading = normalize_reading(reading)?;
    if !dry_run {
        store.set_entry_enabled(&layer, surface, &reading, enabled)?;
    }
    emit(
        o,
        &serde_json::json!({ "surface": surface, "reading": reading, "layer": layer.to_string(), "enabled": enabled, "dry_run": dry_run }),
        || {
            let verb = match (enabled, dry_run) {
                (true, false) => "enabled",
                (false, false) => "disabled",
                (true, true) => "would enable",
                (false, true) => "would disable",
            };
            format!("{verb} {surface} ({reading}) in {layer}")
        },
    );
    Ok(())
}

/// JSON form of a successful validation (`validate` returns an error when any issue is an
/// error, so only warnings can remain here).
#[derive(serde::Serialize)]
struct ValidationOut {
    format: String,
    entries: usize,
    valid: bool,
    warnings: Vec<IssueOut>,
}

#[derive(serde::Serialize)]
struct IssueOut {
    line: Option<usize>,
    code: &'static str,
    message: String,
}
