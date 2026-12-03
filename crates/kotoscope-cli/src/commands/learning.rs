use super::{load_config, open_store, parse_project_id};
use crate::cli::LearningCmd;
use crate::output::{emit, OutputOpts};
use crate::paths::DataPaths;
use kotoscope_core::Result;
use kotoscope_dictionary::ResetScope;

pub fn run(p: &DataPaths, o: OutputOpts, cmd: LearningCmd) -> Result<()> {
    load_config(p)?;
    let store = open_store(p)?;
    match cmd {
        LearningCmd::Reset { project, dry_run } => {
            let scope = match &project {
                Some(id) => ResetScope::Project(parse_project_id(id)?),
                None => ResetScope::All,
            };
            let removed = if dry_run {
                0
            } else {
                store.reset_learning(scope)?
            };
            emit(
                o,
                &serde_json::json!({ "project": project, "removed": removed, "dry_run": dry_run }),
                || {
                    let what = project
                        .as_deref()
                        .map(|x| format!("project {x}"))
                        .unwrap_or("all scopes".into());
                    if dry_run {
                        format!("would delete learned history of {what}")
                    } else {
                        format!("deleted {removed} learned selections ({what})")
                    }
                },
            );
        }
    }
    Ok(())
}
