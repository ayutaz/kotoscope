"""Stage 2 (offline): build KotoScope-Bench v0 from the cache and committed annotations."""

from __future__ import annotations

import hashlib
import json
import re
from collections import Counter, defaultdict
from collections.abc import Iterable
from pathlib import Path
from typing import Any

from . import BENCH_NAME, BENCH_VERSION
from .analyze import ProjectData, analyze, generic_surfaces
from .checks import check_dataset, validate_case, validate_term
from .config import AJIMEE, MOZC, PROJECTS
from .fetch import read_lock
from .morph import AgreedReader, SudachiAnalyzer
from .phrases import phrase_window
from .readings import Resolved, resolve_readings
from .sources import ajimee_cases, mozc_cases
from .split import dedupe_and_unleak, project_splits
from .templates import BIZDEV, MARKETING, TermFill, fill_templates
from .terms import Occurrence, TermStats

CREATED = "2026-12-03"
PER_TERM_CASES = 2
PER_PROJECT_CATEGORY = 80
PER_CATEGORY = 1000
TEMPLATE_LIMIT = {"dev": 60, "test": 90}
SPECIFIC_SPREAD = 2
LLM_ANNOTATOR = "llm:claude-opus-5-5 (independent annotator, no access to KotoScope)"


def _h(s: str) -> str:
    return hashlib.sha256(s.encode("utf-8")).hexdigest()


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


_FILE_EXT = re.compile(
    r"\.(json|jsonc|js|mjs|cjs|ts|mts|tsx|jsx|md|mdx|ya?ml|toml|rs|vue|astro|svelte|html|css|"
    r"xml|lock|sh|txt)$"
)
TEMPLATE_KINDS = (None, "abbreviation", "tech_term")


def term_kind(kind: str, surface: str) -> str | None:
    """Map the extraction class onto kotoscope-core's TermKind vocabulary.

    Only what the surface form shows is claimed: Latin words are not classified
    (product / library / person cannot be told apart by rule) and stay ``null``.
    """
    if kind == "katakana":
        return "tech_term"
    if kind == "acronym":
        return "abbreviation"
    if kind == "code":
        if " " in surface:
            return "command"
        if _FILE_EXT.search(surface):
            return "file_path"
        return "identifier"
    return None


def category_for(kind: str, spread: int) -> str:
    if kind == "code":
        return "code_mixed"
    if spread <= SPECIFIC_SPREAD:
        return "project_terms"
    return "engineer" if kind == "katakana" else "ja_en_mixed"


def cap_cases(cases: list[dict[str, Any]], per_project: int, total: int) -> list[dict[str, Any]]:
    """Deterministic caps (order by sha256 of id, never by model performance)."""
    ordered = sorted(cases, key=lambda c: _h(str(c["id"])))
    per: Counter[str] = Counter()
    out: list[dict[str, Any]] = []
    for c in ordered:
        key = str(c.get("project"))
        if per[key] >= per_project:
            continue
        per[key] += 1
        out.append(c)
        if len(out) >= total:
            break
    return sorted(out, key=lambda c: str(c["id"]))


def _snippet(o: Occurrence, width: int = 20) -> str:
    t = o.sentence.text
    return f"{o.sentence.path}:{o.sentence.line}: {t[max(0, o.start - width) : o.end + width]}"


def load_jsonl(path: Path) -> list[dict[str, Any]]:
    if not path.exists():
        return []
    return [json.loads(x) for x in path.read_text(encoding="utf-8").splitlines() if x.strip()]


def write_jsonl(path: Path, rows: Iterable[dict[str, Any]]) -> int:
    path.parent.mkdir(parents=True, exist_ok=True)
    n = 0
    with path.open("w", encoding="utf-8") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")
            n += 1
    return n


class Annotations:
    def __init__(self, ann_dir: Path) -> None:
        self.llm: dict[str, list[str]] = {}
        for r in load_jsonl(ann_dir / "llm_readings.jsonl"):
            if not r.get("reject"):
                self.llm[r["surface"]] = list(r["readings"])
        self.wikidata: dict[str, dict[str, list[str]]] = {
            r["surface"]: {"qids": r["qids"], "readings": r["readings"]}
            for r in load_jsonl(ann_dir / "wikidata_readings.jsonl")
        }

    def resolve(self, t: TermStats, derived: list[str]) -> Resolved | None:
        wd = self.wikidata.get(t.surface, {}).get("readings", [])
        return resolve_readings(t.surface, t.kind, derived, self.llm.get(t.surface), wd)


def build_terms(
    data: dict[str, ProjectData], splits: dict[str, str], ann: Annotations
) -> tuple[list[dict[str, Any]], dict[tuple[str, str], Resolved]]:
    rows: list[dict[str, Any]] = []
    resolved: dict[tuple[str, str], Resolved] = {}
    for name, pd in data.items():
        for t in pd.selected:
            parens = [p for p in pd.parens if p.surface == t.surface]
            counts = Counter(p.reading for p in parens)
            derived = sorted(counts, key=lambda r: (-counts[r], r))
            res = ann.resolve(t, derived)
            if res is None:
                continue
            ev = [_snippet(o) for o in t.examples[:2]]
            if t.kind == "katakana":
                ev.append("reading: katakana surface read as written")
            ev.extend(f"paren: {p.evidence}" for p in parens[:2])
            if t.surface in ann.llm:
                ev.append(LLM_ANNOTATOR)
            wd = ann.wikidata.get(t.surface)
            if wd and set(wd["readings"]) & set(res.readings):
                ev.append("wikidata (CC0) ja label: " + ",".join(wd["qids"][:3]))
            resolved[(name, t.surface)] = res
            rows.append(
                {
                    "id": f"term-{name}-{_h(t.surface)[:10]}",
                    "project": name,
                    "split": splits[name],
                    "surface": t.surface,
                    "readings": res.readings,
                    "kind": term_kind(t.kind, t.surface),
                    "evidence": ev,
                    "annotation": res.annotation,
                }
            )
    return sorted(rows, key=lambda r: str(r["id"])), resolved


def build_doc_cases(
    data: dict[str, ProjectData],
    splits: dict[str, str],
    resolved: dict[tuple[str, str], Resolved],
    ann: Annotations,
    lock: dict[str, dict[str, Any]],
    reader: AgreedReader,
    seg: SudachiAnalyzer,
) -> list[dict[str, Any]]:
    n = len(data)
    generic = generic_surfaces({k: v.stats for k, v in data.items()}, n)
    cases: list[dict[str, Any]] = []
    for name, pd in data.items():
        entry = lock[f"{name}-docs"]
        repo, commit = entry["repo"], entry["commit"]
        targets: dict[str, tuple[str, Resolved]] = {}
        for t in pd.selected:
            res = resolved.get((name, t.surface))
            if res is not None:
                targets[t.surface] = (category_for(t.kind, t.spread), res)
        for surface, kind in generic.items():
            st = pd.stats.get(surface)
            if surface in targets or st is None:
                continue
            res = ann.resolve(st, [])
            if res is not None:
                targets[surface] = ("code_mixed" if kind == "code" else "ja_en_mixed", res)
        used: Counter[str] = Counter()
        seen: set[tuple[str, str]] = set()
        occs = sorted(
            (o for o in pd.occurrences if o.surface in targets),
            key=lambda o: _h(f"{o.sentence.path}:{o.sentence.line}:{o.start}"),
        )
        for o in occs:
            if used[o.surface] >= PER_TERM_CASES:
                continue
            cat, res = targets[o.surface]
            w = phrase_window(o, seg, reader, res.readings[0])
            if w is None or (cat, w.expected) in seen:
                continue
            seen.add((cat, w.expected))
            used[o.surface] += 1
            cases.append(
                {
                    "id": f"{cat}-{name}-{_h(w.expected + o.sentence.path)[:12]}",
                    "category": cat,
                    "project": name,
                    "split": splits[name],
                    "input": w.input,
                    "left_context": w.left_context,
                    "expected": [w.expected],
                    "annotation": res.annotation,
                    "source": f"{repo}@{commit[:12]}:{o.sentence.path}#L{o.sentence.line}",
                }
            )
    out: list[dict[str, Any]] = []
    for cat in sorted({c["category"] for c in cases}):
        out.extend(
            cap_cases(
                [c for c in cases if c["category"] == cat], PER_PROJECT_CATEGORY, PER_CATEGORY
            )
        )
    return out


def build_template_cases(terms: list[dict[str, Any]], reader: AgreedReader) -> list[dict[str, Any]]:
    out: list[dict[str, Any]] = []
    for cat, templates in (("marketing", MARKETING), ("bizdev", BIZDEV)):
        for split in ("dev", "test"):
            own = [
                t for t in templates if (int(_h(cat + t)[:8], 16) % 100 < 40) == (split == "dev")
            ]
            fills = [
                TermFill(r["project"], r["surface"], r["readings"][0], r["id"])
                for r in terms
                if r["split"] == split and r["kind"] in TEMPLATE_KINDS
            ]
            out.extend(fill_templates(cat, own, fills, split, reader, TEMPLATE_LIMIT[split]))
    return out


def make_manifest(
    out_dir: Path, files: list[str], sources: list[dict[str, Any]], created: str = CREATED
) -> dict[str, Any]:
    counts = {
        f: {"count": sum(1 for x in (out_dir / f).read_text(encoding="utf-8").splitlines() if x)}
        for f in files
    }
    return {
        "name": BENCH_NAME,
        "version": BENCH_VERSION,
        "created": created,
        "sources": sources,
        "files": counts,
        "sha256": {f: sha256_file(out_dir / f) for f in files},
    }


def manifest_sources(
    lock: dict[str, dict[str, Any]], splits: dict[str, str]
) -> list[dict[str, Any]]:
    """One entry per project (the documents the data comes from), split dev|test.

    Code repositories are pinned in ``sources.lock.json`` only: listing them under
    the same project name would duplicate the project. Mozc's general cases are
    split per item, so Mozc appears once per split under a suffixed name.
    """
    out: list[dict[str, Any]] = []
    for name in sorted(lock):
        e = lock[name]
        base = {"repo_url": e["repo_url"], "commit": e["commit"], "license": e["license"]}
        if e["role"] == "docs":
            out.append({"project": e["project"], **base, "split": splits[e["project"]]})
        elif name == MOZC.name:
            out.extend({"project": f"{name}-{sp}", **base, "split": sp} for sp in ("dev", "test"))
    return out


def stats_of(terms: list[dict[str, Any]], cases: list[dict[str, Any]]) -> dict[str, Any]:
    def tally(rows: list[dict[str, Any]], *keys: str) -> dict[str, int]:
        c = Counter("/".join(str(r[k]) for k in keys) for r in rows)
        return dict(sorted(c.items()))

    return {
        "terms_by_split": tally(terms, "split"),
        "terms_by_project": tally(terms, "project"),
        "terms_by_kind_annotation": tally(terms, "kind", "annotation"),
        "conversion_by_category_split": tally(cases, "category", "split"),
        "conversion_by_category_annotation": tally(cases, "category", "annotation"),
        "conversion_by_project_category": tally(cases, "project", "category"),
    }


_COPYRIGHT = re.compile(r"^Copyright\b.*(\(c\)|©|\d{4})")


def _copyright_lines(repo_dir: Path) -> list[str]:
    for name in ("LICENSE", "LICENSE.md", "LICENSE-MIT", "LICENSE-DOCS.md", "LICENSE.txt"):
        f = repo_dir / name
        if f.exists():
            lines = [
                x.strip() for x in f.read_text(encoding="utf-8", errors="replace").splitlines()
            ]
            return [x for x in lines if _COPYRIGHT.match(x)][:3]
    return []


def write_attribution(path: Path, lock: dict[str, dict[str, Any]], cache: Path) -> None:
    lines = [
        "# Attribution / 出典表示 (KotoScope-Bench v0)",
        "",
        "Text excerpts in `terms.jsonl` (evidence) and `conversion.jsonl` (expected,",
        "left_context) are taken from the repositories below and remain under their",
        "licences. Each row's `source` / `evidence` names the file and line. Changes:",
        "Markdown markup removed, sentences shortened to phrases, readings added.",
        "",
        "| source | repository | commit | licence | copyright notice in LICENSE |",
        "|---|---|---|---|---|",
    ]
    for name in sorted(lock):
        e = lock[name]
        if e["role"] == "code" or name == AJIMEE.name:
            continue
        cr = "; ".join(_copyright_lines(cache / name)) or "(see repository)"
        lines.append(f"| {name} | {e['repo_url']} | `{e['commit']}` | {e['license']} | {cr} |")
    lines += [
        "",
        "Licence texts: CC BY 4.0 <https://creativecommons.org/licenses/by/4.0/>,",
        "MIT <https://opensource.org/license/mit>, Apache-2.0",
        "<https://www.apache.org/licenses/LICENSE-2.0>, BSD-3-Clause",
        "<https://opensource.org/license/bsd-3-clause>.",
        "Readings confirmed with Wikidata use labels under CC0.",
        "",
    ]
    path.write_text("\n".join(lines), encoding="utf-8")


def build(root: Path) -> dict[str, Any]:
    cache = root / "datasets" / "cache"
    out_dir = root / "datasets" / "kotoscope-bench" / "v0"
    lock = read_lock(out_dir / "sources.lock.json")
    ann = Annotations(out_dir / "annotations")
    data = analyze(cache, PROJECTS)
    splits = project_splits(list(data))
    reader = AgreedReader.default()
    seg = SudachiAnalyzer()

    terms, resolved = build_terms(data, splits, ann)
    cases = build_doc_cases(data, splits, resolved, ann, lock, reader, seg)
    mz = lock[MOZC.name]
    mroot = cache / MOZC.name
    mfiles = sorted((mroot / MOZC.sparse_paths[0]).glob("*.tsv"))
    mfiles = [f for f in mfiles if f.name in ("oss.tsv", "regression.tsv")]
    general = mozc_cases(mfiles, mz["repo"], mz["commit"], mroot)
    cases += cap_cases(general, PER_CATEGORY, PER_CATEGORY)
    cases += build_template_cases(terms, reader)
    cases = sorted(cases, key=lambda c: (c["split"] != "test", str(c["id"])))
    cases, report = dedupe_and_unleak(cases)
    cases = sorted(cases, key=lambda c: str(c["id"]))

    errors = [e for r in terms for e in validate_term(r)]
    errors += [e for c in cases for e in validate_case(c)]
    errors += check_dataset(terms, cases)
    if errors:
        raise SystemExit("quality check failed:\n" + "\n".join(errors[:50]))

    write_jsonl(out_dir / "terms.jsonl", terms)
    write_jsonl(out_dir / "conversion.jsonl", cases)
    stats = stats_of(terms, cases)
    stats["dedupe_report"] = report
    stats["project_splits"] = splits
    (out_dir / "stats.json").write_text(
        json.dumps(stats, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    write_attribution(out_dir / "ATTRIBUTION.md", lock, cache)
    manifest = make_manifest(
        out_dir, ["terms.jsonl", "conversion.jsonl"], manifest_sources(lock, splits)
    )
    (out_dir / "manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )

    # AJIMEE-Bench (CC BY-SA 3.0) -> datasets/external/, never mixed into v0
    aj = lock[AJIMEE.name]
    aroot = cache / AJIMEE.name
    ext_dir = root / "datasets" / "external" / "ajimee-bench"
    ext = ajimee_cases(
        aroot / "JWTD_v2" / "v1" / "evaluation_items.json", aj["repo"], aj["commit"], aroot
    )
    ext_err = [e for c in ext for e in validate_case(c, external=True)]
    if ext_err:
        raise SystemExit("external check failed:\n" + "\n".join(ext_err[:50]))
    write_jsonl(ext_dir / "conversion.jsonl", ext)
    ext_manifest = make_manifest(
        ext_dir,
        ["conversion.jsonl"],
        [
            {
                "project": f"{AJIMEE.name}-{sp}",
                "repo_url": aj["repo_url"],
                "commit": aj["commit"],
                "license": aj["license"],
                "split": sp,
            }
            for sp in ("dev", "test")
        ],
    )
    ext_manifest["name"] = "kotoscope-bench-external-ajimee"
    (ext_dir / "manifest.json").write_text(
        json.dumps(ext_manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    by_split: dict[str, int] = defaultdict(int)
    for c in ext:
        by_split[c["split"]] += 1
    stats["external_ajimee_by_split"] = dict(by_split)
    return stats
