//! Mapping from a relative path to a [`DocKind`] (and language / manifest type).

use std::path::Path;

use kotoscope_core::DocKind;

/// Exact file names that are package manifests, with their manifest type.
const MANIFEST_NAMES: &[(&str, &str)] = &[
    ("package.json", "npm"),
    ("Cargo.toml", "cargo"),
    ("pyproject.toml", "pyproject"),
    ("go.mod", "gomod"),
    ("requirements.txt", "pip"),
    ("Gemfile", "gem"),
    ("composer.json", "composer"),
    ("pubspec.yaml", "pub"),
];

/// Lock files are machine-generated noise (hashes, transitive versions).
const LOCK_FILES: &[&str] = &[
    "package-lock.json",
    "npm-shrinkwrap.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "composer.lock",
    "Gemfile.lock",
    "poetry.lock",
    "Pipfile.lock",
    "Cargo.lock",
    "go.sum",
    "pubspec.lock",
    "packages-lock.json",
];

/// Extension (lower-case) → language for [`DocKind::Code`].
const CODE_EXTENSIONS: &[(&str, &str)] = &[
    ("rs", "rust"),
    ("py", "python"),
    ("pyi", "python"),
    ("ts", "typescript"),
    ("tsx", "typescript"),
    ("mts", "typescript"),
    ("cts", "typescript"),
    ("js", "javascript"),
    ("jsx", "javascript"),
    ("mjs", "javascript"),
    ("cjs", "javascript"),
    ("go", "go"),
    ("java", "java"),
    ("kt", "kotlin"),
    ("kts", "kotlin"),
    ("swift", "swift"),
    ("c", "c"),
    ("h", "c"),
    ("cc", "cpp"),
    ("cpp", "cpp"),
    ("cxx", "cpp"),
    ("hh", "cpp"),
    ("hpp", "cpp"),
    ("hxx", "cpp"),
    ("m", "objective-c"),
    ("mm", "objective-cpp"),
    ("cs", "csharp"),
    ("fs", "fsharp"),
    ("vb", "vb"),
    ("rb", "ruby"),
    ("php", "php"),
    ("scala", "scala"),
    ("lua", "lua"),
    ("sh", "shell"),
    ("bash", "shell"),
    ("zsh", "shell"),
    ("ps1", "powershell"),
    ("psm1", "powershell"),
    ("sql", "sql"),
    ("dart", "dart"),
    ("ex", "elixir"),
    ("exs", "elixir"),
    ("erl", "erlang"),
    ("zig", "zig"),
    ("hs", "haskell"),
    ("ml", "ocaml"),
    ("clj", "clojure"),
    ("r", "r"),
    ("jl", "julia"),
    ("pl", "perl"),
    ("groovy", "groovy"),
    ("gradle", "groovy"),
    ("vue", "vue"),
    ("svelte", "svelte"),
    ("shader", "shaderlab"),
    ("hlsl", "hlsl"),
    ("glsl", "glsl"),
    ("gd", "gdscript"),
    ("proto", "protobuf"),
    ("graphql", "graphql"),
    ("gql", "graphql"),
    ("tf", "terraform"),
    ("html", "html"),
    ("htm", "html"),
    ("css", "css"),
    ("scss", "scss"),
];

/// File names without a useful extension that are code.
const CODE_NAMES: &[(&str, &str)] = &[
    ("Dockerfile", "dockerfile"),
    ("Makefile", "make"),
    ("CMakeLists.txt", "cmake"),
    ("Rakefile", "ruby"),
];

const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown", "mdx", "rst", "adoc", "asciidoc"];
const STRUCTURED_EXTENSIONS: &[&str] = &["json", "jsonc", "json5", "yaml", "yml", "toml"];

/// Classify a path by its file name and extension.
///
/// Returns `None` for files the indexer does not extract text from (images, archives,
/// lock files, unknown extensions). The second element is the programming language for
/// [`DocKind::Code`], the manifest type for [`DocKind::Manifest`] (e.g. `"cargo"`,
/// `"npm"`, `"unity"`), the delimiter flavour for [`DocKind::Csv`] (`"csv"`/`"tsv"`),
/// and `None` otherwise. Extension matching is case-insensitive.
pub fn detect_kind(rel_path: &Path) -> Option<(DocKind, Option<String>)> {
    let name = rel_path.file_name()?.to_str()?;
    let parent = rel_path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|p| p.to_str());

    if LOCK_FILES.contains(&name) {
        return None;
    }
    if name == "manifest.json" && parent == Some("Packages") {
        return some(DocKind::Manifest, Some("unity"));
    }
    if name == "ProjectSettings.asset" && parent == Some("ProjectSettings") {
        return some(DocKind::Manifest, Some("unity-settings"));
    }
    if let Some((_, t)) = MANIFEST_NAMES.iter().find(|(n, _)| *n == name) {
        return some(DocKind::Manifest, Some(t));
    }
    if let Some((_, l)) = CODE_NAMES.iter().find(|(n, _)| *n == name) {
        return some(DocKind::Code, Some(l));
    }
    if name.eq_ignore_ascii_case("README") {
        return some(DocKind::Markdown, None);
    }

    let ext = rel_path.extension()?.to_str()?.to_ascii_lowercase();
    let ext = ext.as_str();
    if let Some((_, l)) = CODE_EXTENSIONS.iter().find(|(e, _)| *e == ext) {
        return some(DocKind::Code, Some(l));
    }
    if MARKDOWN_EXTENSIONS.contains(&ext) {
        return some(DocKind::Markdown, None);
    }
    if STRUCTURED_EXTENSIONS.contains(&ext) {
        return some(DocKind::Structured, None);
    }
    match ext {
        "csv" => some(DocKind::Csv, Some("csv")),
        "tsv" => some(DocKind::Csv, Some("tsv")),
        "txt" | "text" => some(DocKind::Text, None),
        "pdf" => some(DocKind::Pdf, None),
        "docx" => some(DocKind::Docx, None),
        _ => None,
    }
}

fn some(kind: DocKind, extra: Option<&str>) -> Option<(DocKind, Option<String>)> {
    Some((kind, extra.map(str::to_owned)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(p: &str) -> Option<(DocKind, Option<String>)> {
        detect_kind(Path::new(p))
    }

    fn lang(p: &str) -> Option<String> {
        k(p).and_then(|(_, l)| l)
    }

    #[test]
    fn code_extensions_carry_language() {
        for (p, l) in [
            ("src/main.rs", "rust"),
            ("app.py", "python"),
            ("web/App.tsx", "typescript"),
            ("web/index.ts", "typescript"),
            ("web/index.js", "javascript"),
            ("web/Comp.jsx", "javascript"),
            ("cmd/main.go", "go"),
            ("Main.java", "java"),
            ("Main.kt", "kotlin"),
            ("App.swift", "swift"),
            ("lib.c", "c"),
            ("lib.h", "c"),
            ("lib.cc", "cpp"),
            ("lib.cpp", "cpp"),
            ("lib.hpp", "cpp"),
            ("Assets/Scripts/Player.cs", "csharp"),
            ("app.rb", "ruby"),
            ("index.php", "php"),
            ("Main.scala", "scala"),
            ("init.lua", "lua"),
            ("deploy.sh", "shell"),
            ("setup.ps1", "powershell"),
            ("schema.sql", "sql"),
            ("main.dart", "dart"),
            ("app.ex", "elixir"),
            ("build.zig", "zig"),
            ("SRC/MAIN.RS", "rust"),
        ] {
            assert_eq!(k(p).map(|x| x.0), Some(DocKind::Code), "{p}");
            assert_eq!(lang(p).as_deref(), Some(l), "{p}");
        }
    }

    #[test]
    fn markdown_family() {
        for p in [
            "README.md",
            "docs/guide.mdx",
            "docs/index.rst",
            "docs/manual.adoc",
            "AGENTS.md",
            "CLAUDE.md",
            "README",
            "Notes.MD",
        ] {
            assert_eq!(k(p).map(|x| x.0), Some(DocKind::Markdown), "{p}");
        }
    }

    #[test]
    fn manifests_by_name() {
        for (p, t) in [
            ("package.json", "npm"),
            ("web/package.json", "npm"),
            ("Cargo.toml", "cargo"),
            ("pyproject.toml", "pyproject"),
            ("go.mod", "gomod"),
            ("Packages/manifest.json", "unity"),
            ("game/Packages/manifest.json", "unity"),
            ("ProjectSettings/ProjectSettings.asset", "unity-settings"),
            ("requirements.txt", "pip"),
            ("Gemfile", "gem"),
            ("composer.json", "composer"),
            ("pubspec.yaml", "pub"),
        ] {
            assert_eq!(k(p).map(|x| x.0), Some(DocKind::Manifest), "{p}");
            assert_eq!(lang(p).as_deref(), Some(t), "{p}");
        }
    }

    #[test]
    fn manifest_json_outside_packages_is_structured() {
        assert_eq!(
            k("extension/manifest.json"),
            Some((DocKind::Structured, None))
        );
    }

    #[test]
    fn other_unity_assets_are_not_indexed() {
        assert_eq!(k("Assets/Scenes/Main.asset"), None);
        assert_eq!(k("Assets/Player.prefab"), None);
    }

    #[test]
    fn structured_csv_text_pdf_docx() {
        assert_eq!(k("config.json"), Some((DocKind::Structured, None)));
        assert_eq!(k("ci.yaml"), Some((DocKind::Structured, None)));
        assert_eq!(k("ci.yml"), Some((DocKind::Structured, None)));
        assert_eq!(k("settings.toml"), Some((DocKind::Structured, None)));
        assert_eq!(
            k("data/terms.csv"),
            Some((DocKind::Csv, Some("csv".into())))
        );
        assert_eq!(
            k("data/terms.tsv"),
            Some((DocKind::Csv, Some("tsv".into())))
        );
        assert_eq!(k("notes.txt"), Some((DocKind::Text, None)));
        assert_eq!(k("spec.pdf"), Some((DocKind::Pdf, None)));
        assert_eq!(k("spec.DOCX"), Some((DocKind::Docx, None)));
    }

    #[test]
    fn unknown_binary_and_lock_files_are_none() {
        for p in [
            "logo.png",
            "archive.zip",
            "app.exe",
            "Cargo.lock",
            "package-lock.json",
            "yarn.lock",
            "pnpm-lock.yaml",
            "noext",
        ] {
            assert_eq!(k(p), None, "{p}");
        }
    }
}
