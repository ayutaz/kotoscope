use super::{canonical_dir, load_config, load_state, open_store, parse_project_id};
use crate::cli::ContextCmd;
use crate::output::{emit, OutputOpts};
use crate::paths::DataPaths;
use kotoscope_core::{KotoError, Layer, Result};
use kotoscope_dictionary::ProjectRecord;
use serde::Serialize;

#[derive(Serialize)]
struct ProjectView {
    id: String,
    name: String,
    root: String,
    role: Option<String>,
    entries: usize,
    active: bool,
}

#[derive(Serialize)]
struct StatusView {
    project: Option<String>,
    source: Option<String>,
    app: Option<String>,
    agent: Option<String>,
    role: Option<String>,
    layers: Vec<String>,
}

#[derive(Serialize)]
struct HintView {
    project: Option<String>,
    changed: bool,
}

pub fn run(p: &DataPaths, o: OutputOpts, cmd: ContextCmd) -> Result<()> {
    let cfg = load_config(p)?;
    let store = open_store(p)?;
    let mut state = load_state(p)?;
    match cmd {
        ContextCmd::List => {
            let layers = store.list_layers()?;
            let views: Vec<ProjectView> = store
                .list_projects()?
                .into_iter()
                .map(|r| ProjectView {
                    entries: layers
                        .iter()
                        .find(|l| l.layer == Layer::project(r.id.as_str()))
                        .map(|l| l.enabled_entries)
                        .unwrap_or(0),
                    active: state.active_project.as_ref() == Some(&r.id),
                    id: r.id.to_string(),
                    name: r.name,
                    root: r.root,
                    role: r.role.map(|x| x.as_str().to_string()),
                })
                .collect();
            emit(o, &views, || {
                if views.is_empty() {
                    return "no projects; run `kotoscope scan <dir>`".into();
                }
                views
                    .iter()
                    .map(|v| {
                        format!(
                            "{} {:<24} {:>6} terms  {}",
                            if v.active { "*" } else { " " },
                            v.id,
                            v.entries,
                            v.root
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            });
        }
        ContextCmd::Activate { project } => {
            let id = parse_project_id(&project)?;
            if store.get_project(&id)?.is_none() {
                return Err(KotoError::not_found(format!(
                    "project {id} is not registered"
                )));
            }
            state.active_project = Some(id.clone());
            state.source = Some("manual".into());
            state.touch();
            state.save(&p.state())?;
            emit(
                o,
                &HintView {
                    project: Some(id.to_string()),
                    changed: true,
                },
                || format!("active project: {id}"),
            );
        }
        ContextCmd::Deactivate => {
            let changed = state.active_project.take().is_some();
            state.source = Some("manual".into());
            state.touch();
            state.save(&p.state())?;
            emit(
                o,
                &HintView {
                    project: None,
                    changed,
                },
                || "no active project (global dictionaries only)".into(),
            );
        }
        ContextCmd::Status => {
            let ctx = super::active_context(&state, &cfg);
            let layers = kotoscope_profiles::active_layers(&ctx)
                .iter()
                .map(|l| l.to_string())
                .collect();
            let v = StatusView {
                project: state.active_project.as_ref().map(|x| x.to_string()),
                source: state.source.clone(),
                app: state.app.clone(),
                agent: state.agent.clone(),
                role: cfg.role().map(|r| r.as_str().to_string()),
                layers,
            };
            emit(o, &v, || {
                format!(
                    "project: {}\nrole:    {}\napp:     {}\nlayers:  {}",
                    v.project.as_deref().unwrap_or("(none — global only)"),
                    v.role.as_deref().unwrap_or("(none)"),
                    v.app.as_deref().unwrap_or("(unknown)"),
                    v.layers.join(" > ")
                )
            });
        }
        ContextCmd::Hint { path, app, agent } => {
            // A path that no longer exists simply means "no project" — integrations call this
            // on every directory change and must never see an error for a deleted directory.
            let found = match canonical_dir(&path) {
                Ok(c) => store.find_project_for_path(&c.to_string_lossy())?,
                Err(_) => None,
            };
            let new_project = found.map(|r: ProjectRecord| r.id);
            let changed = new_project != state.active_project;
            if changed || app.is_some() || agent.is_some() {
                state.active_project = new_project.clone();
                state.source = Some("hint".into());
                if app.is_some() {
                    state.app = app;
                }
                state.agent = agent;
                state.touch();
                state.save(&p.state())?;
            }
            emit(
                o,
                &HintView {
                    project: new_project.as_ref().map(|x| x.to_string()),
                    changed,
                },
                || match &new_project {
                    Some(id) => format!("active project: {id}"),
                    None => "no registered project here (global dictionaries only)".into(),
                },
            );
        }
        ContextCmd::Remove { project, dry_run } => {
            let id = parse_project_id(&project)?;
            let rec = store
                .get_project(&id)?
                .ok_or_else(|| KotoError::not_found(format!("project {id} is not registered")))?;
            if !dry_run {
                store.remove_project(&id)?;
                if state.active_project.as_ref() == Some(&id) {
                    state.active_project = None;
                    state.touch();
                    state.save(&p.state())?;
                }
            }
            emit(
                o,
                &serde_json::json!({ "project": id.to_string(), "root": rec.root, "dry_run": dry_run }),
                || {
                    format!(
                        "{} project {id} ({})",
                        if dry_run { "would remove" } else { "removed" },
                        rec.root
                    )
                },
            );
        }
    }
    Ok(())
}
