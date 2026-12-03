//! Registered projects (data sources) and their scan fingerprints.

use super::codec::{layer_cols, role_from, selection_scope};
use super::{db_err, Store};
use crate::model::{FingerprintRecord, ProjectRecord};
use kotoscope_core::{KotoError, Layer, ProjectId, Result};
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::collections::BTreeMap;

const PROJECT_COLS: &str = "id, name, root, role, created_at, updated_at";

fn project_from_row(
    r: &Row<'_>,
) -> rusqlite::Result<(String, String, String, Option<String>, i64, i64)> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
    ))
}

fn to_record(
    (id, name, root, role, created_at, updated_at): (
        String,
        String,
        String,
        Option<String>,
        i64,
        i64,
    ),
) -> Result<ProjectRecord> {
    Ok(ProjectRecord {
        id: ProjectId::new(&id)
            .map_err(|e| KotoError::storage(format!("invalid project id in database: {e}")))?,
        name,
        root,
        role: role_from(role)?,
        created_at,
        updated_at,
    })
}

fn list(conn: &Connection) -> Result<Vec<ProjectRecord>> {
    let mut st = conn
        .prepare_cached(&format!("SELECT {PROJECT_COLS} FROM projects ORDER BY id"))
        .map_err(db_err("prepare project list"))?;
    let rows = st
        .query_map([], project_from_row)
        .map_err(db_err("list projects"))?;
    rows.map(|r| r.map_err(db_err("read project row")).and_then(to_record))
        .collect()
}

/// Strip trailing path separators (`/` and `\`).
fn trim_root(root: &str) -> &str {
    strip_verbatim(root).trim_end_matches(['/', '\\'])
}

/// Drop the Windows verbatim prefix (`\\?\C:\...`, what `std::fs::canonicalize` returns there),
/// so that a root stored in either form matches a path in either form. `\\?\UNC\...` is kept:
/// it is not the same string as the `\\server\share` form without further rewriting.
fn strip_verbatim(p: &str) -> &str {
    match p.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => rest,
        _ => p,
    }
}

/// `true` if `path` is `root` or inside it, respecting separator boundaries:
/// `/a/bc` is not inside `/a/b`. A root of `/` contains every absolute path.
pub(crate) fn root_contains(root: &str, path: &str) -> bool {
    let root = trim_root(root);
    let path = strip_verbatim(path);
    if root.is_empty() {
        return path.starts_with(['/', '\\']);
    }
    path.strip_prefix(root)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '\\']))
}

impl Store {
    /// Insert or update a project. On update, `created_at` of the existing row is kept.
    ///
    /// # Errors
    /// `invalid_input` if `name` or `root` is blank; `storage` on database failure.
    pub fn upsert_project(&self, p: &ProjectRecord) -> Result<()> {
        if p.name.trim().is_empty() {
            return Err(KotoError::invalid_input("project name must not be empty"));
        }
        if p.root.trim().is_empty() {
            return Err(KotoError::invalid_input("project root must not be empty"));
        }
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO projects (id, name, root, role, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (id) DO UPDATE SET \
             name = excluded.name, root = excluded.root, role = excluded.role, \
             updated_at = excluded.updated_at",
            params![
                p.id.as_str(),
                p.name,
                p.root,
                p.role.map(|r| r.as_str()),
                p.created_at,
                p.updated_at
            ],
        )
        .map_err(db_err("upsert project"))?;
        Ok(())
    }

    /// The project `id`, if registered.
    ///
    /// # Errors
    /// `storage` on database failure.
    pub fn get_project(&self, id: &ProjectId) -> Result<Option<ProjectRecord>> {
        let conn = self.lock()?;
        conn.query_row(
            &format!("SELECT {PROJECT_COLS} FROM projects WHERE id = ?1"),
            [id.as_str()],
            project_from_row,
        )
        .optional()
        .map_err(db_err("read project"))?
        .map(to_record)
        .transpose()
    }

    /// All projects, sorted by id.
    ///
    /// # Errors
    /// `storage` on database failure.
    pub fn list_projects(&self) -> Result<Vec<ProjectRecord>> {
        list(&*self.lock()?)
    }

    /// Unregister a project and delete everything derived from it: its project layer
    /// (entries, version, history), its fingerprints and its learned selections.
    ///
    /// # Errors
    /// `not_found` if the project is not registered; `storage` on database failure.
    pub fn remove_project(&self, id: &ProjectId) -> Result<()> {
        let layer = Layer::project(id.as_str());
        let (k, s) = layer_cols(&layer);
        self.write(|tx| {
            let n = tx
                .execute("DELETE FROM projects WHERE id = ?1", [id.as_str()])
                .map_err(db_err("delete project"))?;
            if n == 0 {
                return Err(KotoError::not_found(format!(
                    "project {id} is not registered"
                )));
            }
            for sql in [
                "DELETE FROM entries WHERE layer_kind = ?1 AND layer_scope = ?2",
                "DELETE FROM layer_versions WHERE layer_kind = ?1 AND layer_scope = ?2",
                "DELETE FROM generation_history WHERE layer_kind = ?1 AND layer_scope = ?2",
            ] {
                tx.execute(sql, params![k, s])
                    .map_err(db_err("delete project layer"))?;
            }
            tx.execute(
                "DELETE FROM fingerprints WHERE project_id = ?1",
                [id.as_str()],
            )
            .map_err(db_err("delete project fingerprints"))?;
            tx.execute(
                "DELETE FROM selections WHERE scope = ?1",
                [selection_scope(Some(id))],
            )
            .map_err(db_err("delete project learning"))?;
            Ok(())
        })
    }

    /// The project whose root contains `path`, choosing the longest root when projects
    /// are nested. Matching respects path boundaries (`/a/bc` is not inside `/a/b`) and
    /// accepts both `/` and `\` separators.
    ///
    /// # Errors
    /// `storage` on database failure.
    pub fn find_project_for_path(&self, path: &str) -> Result<Option<ProjectRecord>> {
        let projects = self.list_projects()?;
        Ok(projects
            .into_iter()
            .filter(|p| root_contains(&p.root, path))
            .max_by_key(|p| trim_root(&p.root).len()))
    }

    /// Replace the stored fingerprint snapshot of `project` with `fps` (path → record).
    ///
    /// # Errors
    /// `invalid_input` if a size does not fit in `i64` (nothing is written);
    /// `storage` on database failure.
    pub fn save_fingerprints(
        &self,
        project: &ProjectId,
        fps: &BTreeMap<String, FingerprintRecord>,
    ) -> Result<()> {
        self.write(|tx| {
            tx.execute(
                "DELETE FROM fingerprints WHERE project_id = ?1",
                [project.as_str()],
            )
            .map_err(db_err("clear fingerprints"))?;
            let mut st = tx
                .prepare_cached(
                    "INSERT INTO fingerprints (project_id, path, size, modified_unix_ms, sha256) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )
                .map_err(db_err("prepare fingerprint insert"))?;
            for (path, fp) in fps {
                let size = i64::try_from(fp.size).map_err(|_| {
                    KotoError::invalid_input(format!(
                        "file size {} of {path:?} is too large",
                        fp.size
                    ))
                })?;
                st.execute(params![
                    project.as_str(),
                    path,
                    size,
                    fp.modified_unix_ms,
                    fp.sha256
                ])
                .map_err(db_err("insert fingerprint"))?;
            }
            Ok(())
        })
    }

    /// The fingerprint snapshot of `project` (empty if none was saved).
    ///
    /// # Errors
    /// `storage` on database failure.
    pub fn load_fingerprints(
        &self,
        project: &ProjectId,
    ) -> Result<BTreeMap<String, FingerprintRecord>> {
        let conn = self.lock()?;
        let mut st = conn
            .prepare_cached(
                "SELECT path, size, modified_unix_ms, sha256 FROM fingerprints WHERE project_id = ?1",
            )
            .map_err(db_err("prepare fingerprint query"))?;
        let rows = st
            .query_map([project.as_str()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(db_err("read fingerprints"))?;
        let mut out = BTreeMap::new();
        for row in rows {
            let (path, size, modified_unix_ms, sha256) =
                row.map_err(db_err("read fingerprint row"))?;
            let size = u64::try_from(size).map_err(|_| {
                KotoError::storage(format!("negative file size {size} in database"))
            })?;
            out.insert(
                path,
                FingerprintRecord {
                    size,
                    modified_unix_ms,
                    sha256,
                },
            );
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kotoscope_core::ErrorCode;

    #[test]
    fn root_boundaries() {
        assert!(root_contains("/a/b", "/a/b"));
        assert!(root_contains("/a/b/", "/a/b/c"));
        assert!(!root_contains("/a/b", "/a/bc"));
        assert!(root_contains("/", "/x"));
        assert!(!root_contains("/", "relative"));
        assert!(root_contains(r"C:\p", r"C:\p\x"));
    }

    /// `std::fs::canonicalize` returns `\\?\C:\...` on Windows; the CLI and the engine store and
    /// look up the form without it. Either form must match the other.
    #[test]
    fn windows_verbatim_prefix_matches_the_plain_form() {
        assert!(root_contains(r"\\?\C:\repos\beta", r"C:\repos\beta"));
        assert!(root_contains(r"C:\repos\beta", r"\\?\C:\repos\beta\src"));
        assert!(root_contains(
            r"\\?\C:\repos\beta\",
            r"\\?\C:\repos\beta\src"
        ));
        assert!(!root_contains(r"\\?\C:\repos\beta", r"C:\repos\betamax"));
        // UNC paths keep their verbatim form (rewriting them is not a prefix strip).
        assert!(!root_contains(r"\\?\UNC\srv\share", r"UNC\srv\share"));
        assert_eq!(trim_root(r"\\?\C:\repos\"), r"C:\repos");
    }

    #[test]
    fn corrupt_project_rows_are_storage_errors() {
        let store = Store::open_in_memory().unwrap();
        {
            let conn = store.lock().unwrap();
            conn.execute(
                "INSERT INTO projects VALUES ('Bad Id', 'n', '/r', NULL, 0, 0)",
                [],
            )
            .unwrap();
        }
        assert_eq!(store.list_projects().unwrap_err().code, ErrorCode::Storage);
        {
            let conn = store.lock().unwrap();
            conn.execute("DELETE FROM projects", []).unwrap();
            conn.execute("INSERT INTO fingerprints VALUES ('p', 'a', -1, 0, 'x')", [])
                .unwrap();
        }
        let p = ProjectId::new("p").unwrap();
        assert_eq!(
            store.load_fingerprints(&p).unwrap_err().code,
            ErrorCode::Storage
        );
    }
}
