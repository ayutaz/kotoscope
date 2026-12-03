use super::{
    active_context, entries_for_context, load_config, load_state, open_store, parse_project_id,
    StoreHistory,
};
use crate::cli::LookupArgs;
use crate::output::{emit, OutputOpts};
use crate::paths::DataPaths;
use kotoscope_core::{kana::normalize_reading, Result};
use kotoscope_ranking::{CandidateIndex, MatchMode, RankingConfig};
use serde::Serialize;

#[derive(Serialize)]
struct View {
    reading: String,
    project: Option<String>,
    candidates: Vec<CandView>,
}

#[derive(Serialize)]
struct CandView {
    surface: String,
    reading: String,
    layer: String,
    kind: String,
    score: f32,
    exact: bool,
}

pub fn run(p: &DataPaths, o: OutputOpts, a: LookupArgs) -> Result<()> {
    let cfg = load_config(p)?;
    let store = open_store(p)?;
    let mut ctx = active_context(&load_state(p)?, &cfg);
    if let Some(proj) = a.project {
        ctx.project = Some(parse_project_id(&proj)?);
    }
    let reading = normalize_reading(&a.reading)?;
    let index = CandidateIndex::build(entries_for_context(&store, &ctx)?);
    let history = StoreHistory::load(&store, &ctx, &reading)?;
    let mode = if a.prefix {
        MatchMode::Prefix
    } else {
        MatchMode::Exact
    };
    let cands = index.lookup(
        &reading,
        mode,
        &ctx,
        &history,
        &RankingConfig::default(),
        a.limit,
    );
    let v = View {
        reading: reading.clone(),
        project: ctx.project.as_ref().map(|x| x.to_string()),
        candidates: cands
            .into_iter()
            .map(|c| CandView {
                surface: c.surface,
                reading: c.reading,
                layer: c.layer.to_string(),
                kind: c.kind.as_str().to_string(),
                score: c.score,
                exact: c.exact,
            })
            .collect(),
    };
    emit(o, &v, || {
        if v.candidates.is_empty() {
            return format!("no KotoScope candidates for {}", v.reading);
        }
        v.candidates
            .iter()
            .enumerate()
            .map(|(i, c)| {
                format!(
                    "{:>2}. {:<28} {:<20} {:<22} {:.3}",
                    i + 1,
                    c.surface,
                    c.reading,
                    c.layer,
                    c.score
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    });
    Ok(())
}
