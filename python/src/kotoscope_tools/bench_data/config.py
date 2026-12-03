"""Source repositories used by KotoScope-Bench v0.

Only repositories whose licence was checked by hand (GitHub API + LICENSE text,
2026-12-03) are listed. ``docs`` repositories provide the Japanese text from which
gold data is derived; ``code`` repositories are pinned so that an evaluation run
can build a KotoScope dictionary from the project's code, but no gold data is
taken from them.
"""

from __future__ import annotations

from dataclasses import dataclass, field


@dataclass(frozen=True)
class RepoSource:
    """One git repository pinned in the lock file."""

    name: str
    project: str | None
    role: str  # "docs" | "code" | "external"
    repo: str  # "owner/name" on GitHub
    ref: str  # branch used to resolve the commit when no lock exists
    license: str
    license_note: str
    sparse_paths: tuple[str, ...] = ()
    include_suffixes: tuple[str, ...] = (".md", ".mdx")
    exclude_suffixes: tuple[str, ...] = ()

    @property
    def repo_url(self) -> str:
        return f"https://github.com/{self.repo}"


@dataclass(frozen=True)
class Project:
    name: str
    docs: RepoSource
    code: RepoSource | None = None
    extra: tuple[RepoSource, ...] = field(default_factory=tuple)


def _docs(
    project: str,
    repo: str,
    ref: str,
    license: str,
    note: str,
    paths: tuple[str, ...],
    exclude: tuple[str, ...] = (),
) -> RepoSource:
    return RepoSource(
        name=f"{project}-docs",
        project=project,
        role="docs",
        repo=repo,
        ref=ref,
        license=license,
        license_note=note,
        sparse_paths=paths,
        exclude_suffixes=exclude,
    )


def _code(project: str, repo: str, ref: str, license: str, note: str) -> RepoSource:
    return RepoSource(
        name=f"{project}-code",
        project=project,
        role="code",
        repo=repo,
        ref=ref,
        license=license,
        license_note=note,
    )


PROJECTS: tuple[Project, ...] = (
    Project(
        "kubernetes",
        _docs(
            "kubernetes",
            "kubernetes/website",
            "main",
            "CC-BY-4.0",
            "LICENSE (GitHub: CC-BY-4.0)",
            ("content/ja",),
        ),
        _code("kubernetes", "kubernetes/kubernetes", "master", "Apache-2.0", "GitHub: Apache-2.0"),
    ),
    Project(
        "react",
        _docs(
            "react",
            "reactjs/ja.react.dev",
            "main",
            "CC-BY-4.0",
            "LICENSE-DOCS.md (GitHub: CC-BY-4.0)",
            ("src/content",),
        ),
        _code("react", "react/react", "main", "MIT", "GitHub: MIT"),
    ),
    Project(
        "vue",
        _docs(
            "vue",
            "vuejs-translations/docs-ja",
            "main",
            "CC-BY-4.0",
            "LICENSE: contents except image files are CC BY 4.0 (GitHub: NOASSERTION)",
            ("src",),
        ),
        _code("vue", "vuejs/core", "main", "MIT", "GitHub: MIT"),
    ),
    Project(
        "js-primer",
        _docs(
            "js-primer",
            "js-primer/js-primer",
            "master",
            "CC-BY-4.0",
            "README/LICENSE: text CC BY 4.0, code MIT (GitHub: CC-BY-4.0)",
            ("source",),
        ),
    ),
    Project(
        "vite",
        _docs(
            "vite",
            "vitejs/docs-ja",
            "main",
            "MIT",
            "LICENSE (GitHub: MIT)",
            ("guide", "config", "plugins", "blog", "changes"),
        ),
        _code("vite", "vitejs/vite", "main", "MIT", "GitHub: MIT"),
    ),
    Project(
        "angular",
        _docs(
            "angular",
            "angular/angular-ja",
            "main",
            "MIT",
            "LICENSE (GitHub: MIT)",
            ("adev-ja/src/content",),
            exclude=(".en.md", ".en.mdx"),
        ),
        _code("angular", "angular/angular", "main", "MIT", "GitHub: MIT"),
    ),
    Project(
        "astro",
        _docs(
            "astro",
            "withastro/docs",
            "main",
            "MIT",
            "LICENSE (GitHub: MIT)",
            ("src/content/docs/ja",),
        ),
        _code(
            "astro",
            "withastro/astro",
            "main",
            "MIT",
            "LICENSE starts with 'MIT License' (GitHub: NOASSERTION)",
        ),
    ),
    Project(
        "tauri",
        _docs(
            "tauri",
            "tauri-apps/tauri-docs",
            "v2",
            "MIT",
            "LICENSE (GitHub: MIT)",
            ("src/content/docs/ja",),
        ),
        _code(
            "tauri", "tauri-apps/tauri", "dev", "Apache-2.0 OR MIT", "GitHub: Apache-2.0 (dual MIT)"
        ),
    ),
    Project(
        "biome",
        _docs(
            "biome",
            "biomejs/website",
            "main",
            "MIT",
            "LICENSE (GitHub: MIT)",
            ("src/content/docs/ja",),
        ),
        _code(
            "biome", "biomejs/biome", "main", "Apache-2.0 OR MIT", "GitHub: Apache-2.0 (dual MIT)"
        ),
    ),
    Project(
        "nodejs",
        _docs(
            "nodejs",
            "nodejs/nodejs.org",
            "main",
            "MIT",
            "LICENSE (GitHub: MIT)",
            ("apps/site/pages/ja",),
        ),
        _code(
            "nodejs",
            "nodejs/node",
            "main",
            "MIT",
            "LICENSE: Node.js MIT-style licence with bundled third-party notices "
            "(GitHub: NOASSERTION)",
        ),
    ),
    Project(
        "repomix",
        _docs(
            "repomix",
            "yamadashy/repomix",
            "main",
            "MIT",
            "LICENSE (GitHub: MIT)",
            ("website/client/src/ja",),
        ),
    ),
    Project(
        "rust-by-example",
        _docs(
            "rust-by-example",
            "rust-lang-ja/rust-by-example-ja",
            "master",
            "MIT OR Apache-2.0",
            "LICENSE-MIT and LICENSE-APACHE (GitHub: Apache-2.0)",
            ("src",),
        ),
        _code(
            "rust-by-example",
            "rust-lang/rust-by-example",
            "master",
            "MIT OR Apache-2.0",
            "GitHub: Apache-2.0",
        ),
    ),
)

MOZC = RepoSource(
    name="mozc-quality-regression",
    project=None,
    role="external",
    repo="google/mozc",
    ref="master",
    license="BSD-3-Clause",
    license_note="LICENSE (BSD-3-Clause, Google); src/data/dictionary* carry extra terms "
    "but quality_regression_test is under the BSD notice",
    sparse_paths=("src/data/test/quality_regression_test",),
    include_suffixes=(".tsv",),
)

AJIMEE = RepoSource(
    name="ajimee-bench",
    project=None,
    role="external",
    repo="azooKey/AJIMEE-Bench",
    ref="main",
    license="CC-BY-SA-3.0",
    license_note="README: data follows the source (JWTD v2) and is CC BY-SA 3.0 (GitHub: null)",
    sparse_paths=("JWTD_v2",),
    include_suffixes=(".json",),
)


def all_sources() -> list[RepoSource]:
    out: list[RepoSource] = []
    for p in PROJECTS:
        out.append(p.docs)
        if p.code is not None:
            out.append(p.code)
        out.extend(p.extra)
    out.extend([MOZC, AJIMEE])
    return out


def project_names() -> list[str]:
    return [p.name for p in PROJECTS]
