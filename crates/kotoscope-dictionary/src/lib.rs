//! Dynamic layered dictionary store (SQLite) for KotoScope.
//!
//! [`Store`] persists dictionary layers (global / role / app / project / document / user
//! / temporary), generation history, registered projects, scan fingerprints and learned
//! candidate selections in a single SQLite database (WAL mode).
//!
//! See the crate README for the schema, migrations and concurrency model.

mod model;
mod schema;
mod store;

pub use model::{
    FingerprintRecord, GenerationRecord, GenerationReport, ImportReport, LayerSummary,
    LineRejection, Origin, ProjectRecord, Rejection, ResetScope,
};
pub use schema::SCHEMA_VERSION;
pub use store::Store;
