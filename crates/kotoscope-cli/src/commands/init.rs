use crate::cli::{InitArgs, RoleArg};
use crate::config::Config;
use crate::output::{emit, OutputOpts};
use crate::paths::{create_private_dir, write_private_file, DataPaths};
use kotoscope_core::Result;
use serde::Serialize;

#[derive(Serialize)]
struct InitResult {
    data_dir: String,
    created: bool,
    dry_run: bool,
    config: String,
    database: String,
}

pub fn role_name(r: RoleArg) -> &'static str {
    match r {
        RoleArg::Engineer => "engineer",
        RoleArg::Marketing => "marketing",
        RoleArg::Bizdev => "bizdev",
    }
}

pub fn run(p: &DataPaths, o: OutputOpts, a: InitArgs) -> Result<()> {
    let already = p.is_initialized();
    if !a.dry_run {
        create_private_dir(&p.root)?;
        if !already {
            let mut cfg = Config::default();
            cfg.user.role = a.role.map(|r| role_name(r).to_string());
            write_private_file(&p.config(), cfg.to_toml()?.as_bytes())?;
        } else if let Some(r) = a.role {
            let mut cfg = Config::parse(&std::fs::read_to_string(p.config())?)?;
            cfg.user.role = Some(role_name(r).to_string());
            write_private_file(&p.config(), cfg.to_toml()?.as_bytes())?;
        }
        crate::commands::open_store(p)?;
    }
    let res = InitResult {
        data_dir: p.root.display().to_string(),
        created: !already && !a.dry_run,
        dry_run: a.dry_run,
        config: p.config().display().to_string(),
        database: p.database().display().to_string(),
    };
    emit(o, &res, || {
        let verb = if a.dry_run {
            "would initialize"
        } else if already {
            "already initialized"
        } else {
            "initialized"
        };
        format!("KotoScope {verb}: {}", res.data_dir)
    });
    Ok(())
}
