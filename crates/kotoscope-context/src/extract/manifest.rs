//! Package manifest extractors: npm, cargo, pyproject, go.mod, Unity.
//!
//! The project's own name becomes `Project`, dependencies become `Library` (`Module` for
//! local path dependencies), scripts become `Command`. Person names are only taken from
//! explicit author fields (`package.json` `author`, `pyproject.toml` `authors[].name`).

use crate::candidate::{Candidate, Evidence};
use crate::extract::prose::{extract_line, TOOL_WORD};
use crate::filter::is_generic;
use kotoscope_core::{Document, TermKind};
use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::Value as Json;
use toml::Value as Toml;

static PEP508_NAME: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^\s*([A-Za-z0-9][A-Za-z0-9._-]*)").expect("valid regex"));
static GO_MAJOR: Lazy<Regex> = Lazy::new(|| Regex::new(r"^v\d+$").expect("valid regex"));
static GOPKG_SUFFIX: Lazy<Regex> = Lazy::new(|| Regex::new(r"\.v\d+$").expect("valid regex"));
static PLAIN_COMMAND: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[a-z][a-z0-9-]*$").expect("valid regex"));

/// Manifest flavor, from `Document::language` or the file name.
fn manifest_type(doc: &Document) -> Option<&'static str> {
    if let Some(lang) = doc.language.as_deref() {
        return Some(match lang {
            "npm" => "npm",
            "cargo" => "cargo",
            "pyproject" => "pyproject",
            "gomod" => "gomod",
            "unity" => "unity",
            "unity-settings" => "unity-settings",
            _ => return None,
        });
    }
    let file = doc.rel_path.rsplit('/').next().unwrap_or(&doc.rel_path);
    Some(match file {
        "package.json" => "npm",
        "Cargo.toml" => "cargo",
        "pyproject.toml" => "pyproject",
        "go.mod" => "gomod",
        "manifest.json" if doc.rel_path.contains("Packages/") => "unity",
        "ProjectSettings.asset" => "unity-settings",
        _ => return None,
    })
}

/// Collects candidates with line numbers looked up in the manifest text.
struct Sink<'a> {
    text: &'a str,
    extractor: &'static str,
    out: &'a mut Vec<Candidate>,
}

impl Sink<'_> {
    fn line_of(&self, needle: &str) -> Option<u32> {
        self.text
            .lines()
            .position(|l| l.contains(needle))
            .map(|i| i as u32 + 1)
    }

    fn push(&mut self, surface: &str, kind: TermKind, ev: Evidence, needle: &str) {
        let surface = surface.trim();
        if surface.is_empty() {
            return;
        }
        let line = self.line_of(needle);
        self.out
            .push(Candidate::new(surface, kind, ev, line, self.extractor));
    }

    fn prose(&mut self, text: &str, needle: &str) {
        let line = self.line_of(needle);
        extract_line(text, line, Evidence::Prose, self.extractor, self.out);
    }

    fn person(&mut self, raw: &str) {
        // "Name <email> (url)" → "Name"
        let name = raw.split(['<', '(']).next().unwrap_or("").trim();
        let lower = name.to_lowercase();
        let collective = [
            "contributors",
            "team",
            "developers",
            "authors",
            "maintainers",
        ]
        .iter()
        .any(|w| lower.contains(w));
        if !name.is_empty() && !name.contains('@') && !collective {
            self.push(name, TermKind::Person, Evidence::Author, name);
        }
    }
}

/// Extract project name, dependencies, scripts and authors from a manifest.
/// Returns `Err` with a human-readable message when the manifest cannot be parsed.
/// Unknown manifest flavors fall back to line-wise prose extraction.
pub(crate) fn extract(doc: &Document, out: &mut Vec<Candidate>) -> Result<(), String> {
    let path = doc.rel_path.as_str();
    match manifest_type(doc) {
        Some("npm") => npm(&doc.text, out).map_err(|e| format!("invalid package.json {path}: {e}")),
        Some("cargo") => {
            cargo(&doc.text, out).map_err(|e| format!("invalid Cargo.toml {path}: {e}"))
        }
        Some("pyproject") => {
            pyproject(&doc.text, out).map_err(|e| format!("invalid pyproject.toml {path}: {e}"))
        }
        Some("gomod") => {
            gomod(&doc.text, out);
            Ok(())
        }
        Some("unity") => {
            unity(&doc.text, out).map_err(|e| format!("invalid Unity manifest {path}: {e}"))
        }
        Some("unity-settings") => {
            unity_settings(&doc.text, out);
            Ok(())
        }
        _ => {
            for (i, line) in doc.text.lines().enumerate() {
                extract_line(
                    line,
                    Some(i as u32 + 1),
                    Evidence::ConfigValue,
                    "manifest",
                    out,
                );
            }
            Ok(())
        }
    }
}

/// `@scope/name` → `name` (or `scope` when `name` is generic); `@types/*` → `None`.
fn npm_display_name(name: &str) -> Option<String> {
    match name.strip_prefix('@') {
        Some(scoped) => {
            let (scope, base) = scoped.split_once('/')?;
            if scope == "types" {
                None
            } else if is_generic(base) {
                Some(scope.to_string())
            } else {
                Some(base.to_string())
            }
        }
        None => Some(name.to_string()),
    }
}

fn npm(text: &str, out: &mut Vec<Candidate>) -> Result<(), String> {
    let v: Json = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut sink = Sink {
        text,
        extractor: "npm",
        out,
    };
    if let Some(name) = v.get("name").and_then(Json::as_str) {
        if let Some(n) = npm_display_name(name) {
            sink.push(&n, TermKind::Project, Evidence::ManifestName, name);
        }
    }
    if let Some(d) = v.get("description").and_then(Json::as_str) {
        sink.prose(d, "\"description\"");
    }
    match v.get("author") {
        Some(Json::String(a)) => sink.person(a),
        Some(Json::Object(o)) => {
            if let Some(a) = o.get("name").and_then(Json::as_str) {
                sink.person(a);
            }
        }
        _ => {}
    }
    for key in [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
    ] {
        if let Some(deps) = v.get(key).and_then(Json::as_object) {
            for dep in deps.keys() {
                if let Some(n) = npm_display_name(dep) {
                    sink.push(
                        &n,
                        TermKind::Library,
                        Evidence::ManifestDep,
                        &format!("\"{dep}\""),
                    );
                }
            }
        }
    }
    if let Some(scripts) = v.get("scripts").and_then(Json::as_object) {
        for (name, cmd) in scripts {
            let needle = format!("\"{name}\"");
            sink.push(
                &format!("npm run {name}"),
                TermKind::Command,
                Evidence::ManifestScript,
                &needle,
            );
            let mut words = cmd.as_str().unwrap_or("").split_whitespace();
            let tool = words.next();
            if let Some(tool) = tool.filter(|t| PLAIN_COMMAND.is_match(t) && !is_generic(t)) {
                sink.push(tool, TermKind::Command, Evidence::ManifestScript, &needle);
                // `"dev": "astro dev --port 3000"` → `astro dev`
                if let Some(sub) = words.next().filter(|w| TOOL_WORD.is_match(w)) {
                    sink.push(
                        &format!("{tool} {sub}"),
                        TermKind::Command,
                        Evidence::ManifestScript,
                        &needle,
                    );
                }
            }
        }
    }
    Ok(())
}

fn toml_deps(sink: &mut Sink, table: Option<&Toml>) {
    let Some(deps) = table.and_then(Toml::as_table) else {
        return;
    };
    for (name, spec) in deps {
        let renamed = spec.get("package").and_then(Toml::as_str);
        let is_path = spec.get("path").is_some();
        let kind = if is_path {
            TermKind::Module
        } else {
            TermKind::Library
        };
        sink.push(renamed.unwrap_or(name), kind, Evidence::ManifestDep, name);
    }
}

fn cargo(text: &str, out: &mut Vec<Candidate>) -> Result<(), String> {
    let v: Toml = text
        .parse::<toml::Table>()
        .map(Toml::Table)
        .map_err(|e| e.to_string())?;
    let mut sink = Sink {
        text,
        extractor: "cargo_toml",
        out,
    };
    if let Some(pkg) = v.get("package") {
        if let Some(name) = pkg.get("name").and_then(Toml::as_str) {
            sink.push(name, TermKind::Project, Evidence::ManifestName, name);
        }
        if let Some(d) = pkg.get("description").and_then(Toml::as_str) {
            sink.prose(d, "description");
        }
        if let Some(authors) = pkg.get("authors").and_then(Toml::as_array) {
            for a in authors.iter().filter_map(Toml::as_str) {
                sink.person(a);
            }
        }
    }
    for key in ["dependencies", "dev-dependencies", "build-dependencies"] {
        toml_deps(&mut sink, v.get(key));
        toml_deps(&mut sink, v.get("workspace").and_then(|w| w.get(key)));
    }
    if let Some(targets) = v.get("target").and_then(Toml::as_table) {
        for t in targets.values() {
            for key in ["dependencies", "dev-dependencies", "build-dependencies"] {
                toml_deps(&mut sink, t.get(key));
            }
        }
    }
    Ok(())
}

fn pep508(sink: &mut Sink, spec: &str) {
    if let Some(m) = PEP508_NAME.captures(spec).and_then(|c| c.get(1)) {
        let name = m.as_str();
        if name != "python" {
            sink.push(name, TermKind::Library, Evidence::ManifestDep, name);
        }
    }
}

fn pyproject(text: &str, out: &mut Vec<Candidate>) -> Result<(), String> {
    let v: Toml = text
        .parse::<toml::Table>()
        .map(Toml::Table)
        .map_err(|e| e.to_string())?;
    let mut sink = Sink {
        text,
        extractor: "pyproject",
        out,
    };
    let strings = |a: Option<&Toml>| -> Vec<String> {
        a.and_then(Toml::as_array)
            .map(|xs| {
                xs.iter()
                    .filter_map(Toml::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let poetry = v.get("tool").and_then(|t| t.get("poetry"));
    for project in [v.get("project"), poetry].into_iter().flatten() {
        if let Some(name) = project.get("name").and_then(Toml::as_str) {
            sink.push(name, TermKind::Project, Evidence::ManifestName, name);
        }
        if let Some(d) = project.get("description").and_then(Toml::as_str) {
            sink.prose(d, "description");
        }
    }
    if let Some(project) = v.get("project") {
        for dep in strings(project.get("dependencies")) {
            pep508(&mut sink, &dep);
        }
        if let Some(groups) = project
            .get("optional-dependencies")
            .and_then(Toml::as_table)
        {
            for g in groups.values() {
                for dep in strings(Some(g)) {
                    pep508(&mut sink, &dep);
                }
            }
        }
        if let Some(authors) = project.get("authors").and_then(Toml::as_array) {
            for name in authors
                .iter()
                .filter_map(|a| a.get("name"))
                .filter_map(Toml::as_str)
            {
                sink.person(name);
            }
        }
        if let Some(scripts) = project.get("scripts").and_then(Toml::as_table) {
            for name in scripts.keys() {
                sink.push(name, TermKind::Command, Evidence::ManifestScript, name);
            }
        }
    }
    if let Some(groups) = v.get("dependency-groups").and_then(Toml::as_table) {
        for g in groups.values() {
            for dep in strings(Some(g)) {
                pep508(&mut sink, &dep);
            }
        }
    }
    if let Some(poetry) = poetry {
        let mut tables = vec![poetry.get("dependencies"), poetry.get("dev-dependencies")];
        if let Some(groups) = poetry.get("group").and_then(Toml::as_table) {
            tables.extend(groups.values().map(|g| g.get("dependencies")));
        }
        for t in tables.into_iter().flatten().filter_map(Toml::as_table) {
            for name in t.keys().filter(|k| k.as_str() != "python") {
                sink.push(name, TermKind::Library, Evidence::ManifestDep, name);
            }
        }
    }
    Ok(())
}

/// `github.com/jackc/pgx/v5` → `pgx`, `gopkg.in/yaml.v3` → `yaml`.
fn go_module_name(path: &str) -> Option<String> {
    let segs: Vec<&str> = path.split('/').filter(|s| !GO_MAJOR.is_match(s)).collect();
    if segs.len() < 2 && path.contains('.') && !path.contains('/') {
        return None; // a bare domain
    }
    let last = segs.last()?;
    Some(GOPKG_SUFFIX.replace(last, "").into_owned())
}

fn gomod(text: &str, out: &mut Vec<Candidate>) {
    let mut sink = Sink {
        text,
        extractor: "go_mod",
        out,
    };
    let mut block: Option<String> = None;
    for raw in text.lines() {
        let line = raw.split("//").next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line == ")" {
            block = None;
            continue;
        }
        let mut words = line.split_whitespace();
        let first = words.next().unwrap_or("");
        let (directive, path) = match (&block, first) {
            (Some(b), _) => (b.clone(), first),
            (None, d) => {
                let next = words.next().unwrap_or("");
                if next == "(" {
                    block = Some(d.to_string());
                    continue;
                }
                (d.to_string(), next)
            }
        };
        let Some(name) = go_module_name(path) else {
            continue;
        };
        match directive.as_str() {
            "module" => sink.push(&name, TermKind::Project, Evidence::ManifestName, path),
            "require" => sink.push(&name, TermKind::Library, Evidence::ManifestDep, path),
            _ => {}
        }
    }
}

fn unity(text: &str, out: &mut Vec<Candidate>) -> Result<(), String> {
    let v: Json = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut sink = Sink {
        text,
        extractor: "unity_manifest",
        out,
    };
    if let Some(deps) = v.get("dependencies").and_then(Json::as_object) {
        for id in deps.keys() {
            if id.starts_with("com.unity.modules.") {
                continue; // built-in engine modules
            }
            let segs: Vec<&str> = id.split('.').collect();
            let name = if segs.len() >= 3 {
                segs[2..].join(".")
            } else {
                id.clone()
            };
            sink.push(&name, TermKind::Library, Evidence::ManifestDep, id);
        }
    }
    Ok(())
}

fn unity_settings(text: &str, out: &mut Vec<Candidate>) {
    let mut sink = Sink {
        text,
        extractor: "unity_settings",
        out,
    };
    for line in text.lines() {
        let t = line.trim();
        let (key, kind) = if t.starts_with("productName:") {
            ("productName:", TermKind::Product)
        } else if t.starts_with("companyName:") {
            ("companyName:", TermKind::Organization)
        } else {
            continue;
        };
        let value = t[key.len()..].trim().trim_matches(['"', '\'']);
        if !value.is_empty() && value != "DefaultCompany" {
            sink.push(value, kind, Evidence::ManifestName, key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidate::test_util::*;
    use crate::candidate::Evidence;
    use kotoscope_core::{DocKind, TermKind};

    fn doc(path: &str, lang: Option<&str>, text: &str) -> Document {
        Document {
            source_id: "p".into(),
            rel_path: path.into(),
            kind: DocKind::Manifest,
            language: lang.map(str::to_string),
            text: text.into(),
        }
    }

    fn run(d: &Document) -> Vec<Candidate> {
        let mut out = Vec::new();
        extract(d, &mut out).expect("manifest parses");
        out
    }

    #[test]
    fn npm_package_json() {
        let c = run(&doc(
            "web/package.json",
            Some("npm"),
            r#"{
              "name": "@acme/tsubame-web",
              "author": "Hanako Sato <hanako@example.com> (https://example.com)",
              "scripts": { "build": "vite build", "lint": "eslint .", "dev": "astro dev --port 3000" },
              "dependencies": { "react": "^18", "@tanstack/react-query": "^5", "@types/node": "*" },
              "devDependencies": { "vitest": "^1" }
            }"#,
        ));
        assert!(has(&c, "tsubame-web", TermKind::Project));
        assert!(has(&c, "react", TermKind::Library));
        assert!(has(&c, "react-query", TermKind::Library));
        assert!(has(&c, "vitest", TermKind::Library));
        assert!(!any_contains(&c, "types"));
        assert!(has(&c, "npm run build", TermKind::Command));
        assert!(has(&c, "vite", TermKind::Command));
        assert!(
            has(&c, "vite build", TermKind::Command),
            "tool and sub-command"
        );
        assert!(has(&c, "astro dev", TermKind::Command));
        assert!(!any_contains(&c, "eslint ."));
        assert!(has(&c, "Hanako Sato", TermKind::Person));
        assert!(!any_contains(&c, "@"));
        let p = find(&c, "tsubame-web").expect("project");
        assert_eq!(p.evidence, Evidence::ManifestName);
    }

    #[test]
    fn npm_detected_from_file_name_and_author_object() {
        let c = run(&doc(
            "package.json",
            None,
            r#"{"name":"kumo","author":{"name":"Taro Yamada","email":"t@example.com"}}"#,
        ));
        assert!(has(&c, "kumo", TermKind::Project));
        assert!(has(&c, "Taro Yamada", TermKind::Person));
    }

    #[test]
    fn invalid_manifest_is_an_error_not_a_panic() {
        let mut out = Vec::new();
        let r = extract(&doc("package.json", Some("npm"), "{ not json"), &mut out);
        assert!(r.is_err());
        assert!(out.is_empty());
        let r = extract(
            &doc("Cargo.toml", Some("cargo"), "[package\nname="),
            &mut out,
        );
        assert!(r.is_err());
    }

    #[test]
    fn cargo_toml() {
        let c = run(&doc(
            "Cargo.toml",
            Some("cargo"),
            r#"
[package]
name = "tsubame-sync"
description = "受注管理と与信チェックのための同期エンジン"

[dependencies]
serde = { version = "1", features = ["derive"] }
tokio = "1"
tsubame-ledger = { path = "../ledger" }

[dev-dependencies]
proptest = "1"

[workspace.dependencies]
axum = "0.7"
"#,
        ));
        assert!(has(&c, "tsubame-sync", TermKind::Project));
        assert!(has(&c, "serde", TermKind::Library));
        assert!(has(&c, "tokio", TermKind::Library));
        assert!(has(&c, "proptest", TermKind::Library));
        assert!(has(&c, "axum", TermKind::Library));
        assert!(has(&c, "tsubame-ledger", TermKind::Module));
        assert!(has(&c, "受注管理", TermKind::BusinessTerm));
    }

    #[test]
    fn pyproject_toml() {
        let c = run(&doc(
            "pyproject.toml",
            Some("pyproject"),
            r#"
[project]
name = "demand-forecaster"
dependencies = ["numpy>=1.26", "scikit-learn[extra]~=1.4", "onnxruntime ; python_version>'3.9'"]
authors = [{ name = "Taro Yamada", email = "taro@example.com" }]

[project.optional-dependencies]
dev = ["pytest>=8"]

[project.scripts]
forecast = "demand_forecaster.cli:main"

[tool.poetry.dependencies]
python = "^3.11"
pandas = "^2"
"#,
        ));
        assert!(has(&c, "demand-forecaster", TermKind::Project));
        for lib in ["numpy", "scikit-learn", "onnxruntime", "pytest", "pandas"] {
            assert!(has(&c, lib, TermKind::Library), "{lib}");
        }
        assert!(!has_surface(&c, "python"));
        assert!(has(&c, "forecast", TermKind::Command));
        assert!(has(&c, "Taro Yamada", TermKind::Person));
        assert!(!any_contains(&c, "example.com"));
    }

    #[test]
    fn go_mod() {
        let c = run(&doc(
            "go.mod",
            Some("gomod"),
            "module github.com/acme/tsubame-api/v2\n\ngo 1.22\n\nrequire (\n\tgithub.com/jackc/pgx/v5 v5.5.0\n\tgopkg.in/yaml.v3 v3.0.1 // indirect\n)\n\nrequire github.com/spf13/cobra v1.8.0\n",
        ));
        assert!(has(&c, "tsubame-api", TermKind::Project));
        assert!(has(&c, "pgx", TermKind::Library));
        assert!(has(&c, "cobra", TermKind::Library));
        assert!(has(&c, "yaml", TermKind::Library));
        assert!(!any_contains(&c, "github.com"));
    }

    #[test]
    fn unity_manifest() {
        let c = run(&doc(
            "Packages/manifest.json",
            Some("unity"),
            r#"{"dependencies":{
                "com.unity.textmeshpro":"3.0.6",
                "com.unity.render-pipelines.universal":"14.0.8",
                "com.unity.modules.physics":"1.0.0",
                "jp.keijiro.klak.ndi":"2.0.0"}}"#,
        ));
        assert!(has(&c, "textmeshpro", TermKind::Library));
        assert!(has(&c, "render-pipelines.universal", TermKind::Library));
        assert!(has(&c, "klak.ndi", TermKind::Library));
        assert!(!any_contains(&c, "physics"));
    }

    #[test]
    fn unity_project_settings() {
        let c = run(&doc(
            "ProjectSettings/ProjectSettings.asset",
            Some("unity-settings"),
            "%YAML 1.1\nPlayerSettings:\n  companyName: Hanamaru Games\n  productName: Tsubame Run\n",
        ));
        assert!(has(&c, "Hanamaru Games", TermKind::Organization));
        assert!(has(&c, "Tsubame Run", TermKind::Product));
        let c = run(&doc(
            "ProjectSettings/ProjectSettings.asset",
            Some("unity-settings"),
            "  companyName: DefaultCompany\n",
        ));
        assert!(c.is_empty());
    }
}
