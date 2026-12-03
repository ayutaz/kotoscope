//! Data-leak checks.
//!
//! - [`check_split_leaks`]: a project must not be in both dev and test; ids must be unique;
//!   a test conversion case must not duplicate a dev case (same input, left context and
//!   accepted outputs); data splits must agree with the manifest.
//! - [`check_dictionary_provenance`]: records which projects a dictionary was built from
//!   and which projects are evaluated, and rejects combinations that leak (e.g. an
//!   unseen-project evaluation whose dictionary used a test project).

use crate::dataset::{ConversionCase, Manifest, Split, TermGold};
use kotoscope_core::{KotoError, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One detected leak or inconsistency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LeakIssue {
    /// The same project has records in both dev and test.
    ProjectInBothSplits {
        /// Project id.
        project: String,
    },
    /// The same id appears more than once in one file.
    DuplicateId {
        /// `"terms"` or `"conversion"`.
        file: String,
        /// The repeated id.
        id: String,
    },
    /// A test conversion case has the same content as a dev case.
    TestCaseDuplicatesDev {
        /// Test case id.
        test_id: String,
        /// Dev case id.
        dev_id: String,
    },
    /// A record's split differs from the split assigned to its project in the manifest.
    SplitMismatch {
        /// Record id.
        id: String,
        /// Project id.
        project: String,
        /// Split in the manifest.
        manifest_split: Split,
        /// Split in the record.
        record_split: Split,
    },
    /// A record's project is not listed in the manifest sources.
    UnknownProject {
        /// Record id.
        id: String,
        /// Project id.
        project: String,
    },
    /// The dictionary was built from a project that is being evaluated, in a setting that
    /// forbids it.
    DictionaryUsesEvaluatedProject {
        /// Project id.
        project: String,
    },
    /// The dictionary was built from a test-split project in an unseen-project evaluation.
    DictionaryUsesTestProject {
        /// Project id.
        project: String,
    },
    /// Same-project evaluation, but the dictionary projects differ from the evaluated ones.
    DictionaryProjectMismatch {
        /// Projects used to build the dictionary.
        dictionary_projects: Vec<String>,
        /// Projects of the evaluated cases.
        evaluated_projects: Vec<String>,
    },
}

/// Result of a leak check.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeakReport {
    /// All detected issues (empty = clean).
    pub issues: Vec<LeakIssue>,
}

impl LeakReport {
    /// `true` when no issue was found.
    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }

    /// `Ok(())` when clean, otherwise an [`kotoscope_core::ErrorCode::InvalidInput`] error
    /// listing the issues.
    pub fn into_result(self) -> Result<()> {
        if self.issues.is_empty() {
            return Ok(());
        }
        let listed: Vec<String> = self
            .issues
            .iter()
            .map(|i| serde_json::to_string(i).unwrap_or_else(|e| format!("{i:?} ({e})")))
            .collect();
        Err(KotoError::invalid_input(format!(
            "data leak check failed ({} issue(s)): {}",
            self.issues.len(),
            listed.join(", ")
        )))
    }
}

/// Check split hygiene of a dataset. `manifest` (if given) is used to verify that every
/// record's project is listed and that its split matches.
pub fn check_split_leaks(
    terms: &[TermGold],
    cases: &[ConversionCase],
    manifest: Option<&Manifest>,
) -> LeakReport {
    let mut issues = Vec::new();

    // 1. A project must live in exactly one split.
    let mut splits_by_project: BTreeMap<&str, BTreeSet<Split>> = BTreeMap::new();
    let records = terms
        .iter()
        .map(|t| (t.id.as_str(), Some(t.project.as_str()), t.split))
        .chain(
            cases
                .iter()
                .map(|c| (c.id.as_str(), c.project.as_deref(), c.split)),
        );
    for (_, project, split) in records.clone() {
        if let Some(p) = project {
            splits_by_project.entry(p).or_default().insert(split);
        }
    }
    for (project, splits) in &splits_by_project {
        if splits.len() > 1 {
            issues.push(LeakIssue::ProjectInBothSplits {
                project: (*project).to_string(),
            });
        }
    }

    // 2. Ids are unique per file.
    for (file, ids) in [
        (
            "terms",
            terms.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
        ),
        (
            "conversion",
            cases.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        ),
    ] {
        let mut seen = BTreeSet::new();
        let mut reported = BTreeSet::new();
        for id in ids {
            if !seen.insert(id) && reported.insert(id) {
                issues.push(LeakIssue::DuplicateId {
                    file: file.to_string(),
                    id: id.to_string(),
                });
            }
        }
    }

    // 3. A test case must not repeat a dev case's content.
    let mut dev_content: BTreeMap<CaseContent<'_>, &str> = BTreeMap::new();
    for c in cases.iter().filter(|c| c.split == Split::Dev) {
        dev_content.entry(case_content(c)).or_insert(c.id.as_str());
    }
    for c in cases.iter().filter(|c| c.split == Split::Test) {
        if let Some(dev_id) = dev_content.get(&case_content(c)) {
            issues.push(LeakIssue::TestCaseDuplicatesDev {
                test_id: c.id.clone(),
                dev_id: (*dev_id).to_string(),
            });
        }
    }

    // 4. Agreement with the manifest.
    if let Some(m) = manifest {
        let manifest_splits = m.project_splits();
        for (id, project, split) in records {
            let Some(project) = project else { continue };
            match manifest_splits.get(project) {
                None => issues.push(LeakIssue::UnknownProject {
                    id: id.to_string(),
                    project: project.to_string(),
                }),
                Some(ms) if *ms != split => issues.push(LeakIssue::SplitMismatch {
                    id: id.to_string(),
                    project: project.to_string(),
                    manifest_split: *ms,
                    record_split: split,
                }),
                Some(_) => {}
            }
        }
    }
    LeakReport { issues }
}

/// How the dictionary relates to the evaluated projects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvalSetting {
    /// Generalization to projects never seen while building the dictionary or tuning:
    /// the dictionary must not use any evaluated project nor any test-split project.
    UnseenProject,
    /// The dictionary is built from the evaluated project's own (train-side) documents:
    /// dictionary projects must equal the evaluated projects. Document-level separation
    /// inside the project cannot be checked here and must be ensured by the split.
    SameProject,
    /// Misfire check (T4): the dictionary comes from other projects and must not use any
    /// evaluated project.
    CrossProject,
}

/// Record of which projects a dictionary was built from and which were evaluated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DictionaryProvenance {
    /// Evaluation setting.
    pub setting: EvalSetting,
    /// Free-form description of the dictionary (e.g. `kotoscope@<commit> from train docs`).
    pub dictionary_label: String,
    /// Projects whose documents were used to build the dictionary.
    pub dictionary_projects: BTreeSet<String>,
    /// Projects of the evaluated cases (cases without a project are not listed).
    pub evaluated_projects: BTreeSet<String>,
}

impl DictionaryProvenance {
    /// Build a record from the dictionary's source projects and the evaluated cases.
    pub fn new(
        setting: EvalSetting,
        dictionary_label: impl Into<String>,
        dictionary_projects: &[String],
        cases: &[ConversionCase],
    ) -> Self {
        Self {
            setting,
            dictionary_label: dictionary_label.into(),
            dictionary_projects: dictionary_projects.iter().cloned().collect(),
            evaluated_projects: cases.iter().filter_map(|c| c.project.clone()).collect(),
        }
    }
}

/// Check a [`DictionaryProvenance`] against the project → split map (usually
/// [`Manifest::project_splits`]).
pub fn check_dictionary_provenance(
    provenance: &DictionaryProvenance,
    project_splits: &BTreeMap<String, Split>,
) -> LeakReport {
    let mut issues = Vec::new();
    let p = provenance;
    match p.setting {
        EvalSetting::UnseenProject | EvalSetting::CrossProject => {
            for project in p.dictionary_projects.intersection(&p.evaluated_projects) {
                issues.push(LeakIssue::DictionaryUsesEvaluatedProject {
                    project: project.clone(),
                });
            }
            if p.setting == EvalSetting::UnseenProject {
                for project in &p.dictionary_projects {
                    if project_splits.get(project) == Some(&Split::Test) {
                        issues.push(LeakIssue::DictionaryUsesTestProject {
                            project: project.clone(),
                        });
                    }
                }
            }
        }
        EvalSetting::SameProject => {
            if p.dictionary_projects != p.evaluated_projects {
                issues.push(LeakIssue::DictionaryProjectMismatch {
                    dictionary_projects: p.dictionary_projects.iter().cloned().collect(),
                    evaluated_projects: p.evaluated_projects.iter().cloned().collect(),
                });
            }
        }
    }
    LeakReport { issues }
}

/// Content identity of a conversion case: input, left context and the *set* of accepted
/// outputs (order-insensitive). Category / project / annotation are not part of it.
type CaseContent<'a> = (&'a str, Option<&'a str>, BTreeSet<&'a str>);

fn case_content(c: &ConversionCase) -> CaseContent<'_> {
    (
        c.input.as_str(),
        c.left_context.as_deref(),
        c.expected.iter().map(String::as_str).collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dataset::{Annotation, Category};

    fn term(id: &str, project: &str, split: Split) -> TermGold {
        TermGold {
            id: id.into(),
            project: project.into(),
            split,
            surface: "Kubernetes".into(),
            readings: vec!["くばねてぃす".into()],
            kind: None,
            evidence: vec![],
            annotation: Annotation::Derived,
        }
    }

    fn case(id: &str, project: Option<&str>, split: Split, input: &str) -> ConversionCase {
        ConversionCase {
            id: id.into(),
            category: Category::Engineer,
            project: project.map(Into::into),
            split,
            input: input.into(),
            left_context: None,
            expected: vec!["X".into()],
            annotation: "derived".into(),
            source: "s".into(),
        }
    }

    #[test]
    fn clean_dataset_has_no_issues() {
        let terms = [term("t1", "a", Split::Dev), term("t2", "b", Split::Test)];
        let cases = [
            case("c1", Some("a"), Split::Dev, "あ"),
            case("c2", Some("b"), Split::Test, "い"),
        ];
        let r = check_split_leaks(&terms, &cases, None);
        assert!(r.is_clean(), "{r:?}");
        assert!(r.into_result().is_ok());
    }

    #[test]
    fn detects_project_in_both_splits() {
        let terms = [term("t1", "a", Split::Dev)];
        let cases = [case("c1", Some("a"), Split::Test, "あ")];
        let r = check_split_leaks(&terms, &cases, None);
        assert_eq!(
            r.issues,
            vec![LeakIssue::ProjectInBothSplits {
                project: "a".into()
            }]
        );
        let err = r.into_result().unwrap_err();
        assert!(
            err.message.contains("project_in_both_splits"),
            "{}",
            err.message
        );
    }

    #[test]
    fn detects_duplicate_ids_and_test_content_copied_from_dev() {
        let terms = [term("t1", "a", Split::Dev), term("t1", "a", Split::Dev)];
        // c2 (test, general) duplicates c1 (dev, general) in content; ids differ.
        let cases = [
            case("c1", None, Split::Dev, "きょうは"),
            case("c2", None, Split::Test, "きょうは"),
            case("c3", None, Split::Test, "あした"),
            case("c3", None, Split::Test, "あさって"),
        ];
        let r = check_split_leaks(&terms, &cases, None);
        assert!(r.issues.contains(&LeakIssue::DuplicateId {
            file: "terms".into(),
            id: "t1".into()
        }));
        assert!(r.issues.contains(&LeakIssue::DuplicateId {
            file: "conversion".into(),
            id: "c3".into()
        }));
        assert!(r.issues.contains(&LeakIssue::TestCaseDuplicatesDev {
            test_id: "c2".into(),
            dev_id: "c1".into()
        }));
        assert_eq!(r.issues.len(), 3, "{r:?}");
    }

    #[test]
    fn content_duplicate_ignores_expected_order_but_not_context() {
        let mut dev = case("c1", None, Split::Dev, "きょうは");
        dev.expected = vec!["今日は".into(), "京は".into()];
        let mut test = case("c2", None, Split::Test, "きょうは");
        test.expected = vec!["京は".into(), "今日は".into()];
        let r = check_split_leaks(&[], &[dev.clone(), test.clone()], None);
        assert_eq!(r.issues.len(), 1);
        test.left_context = Some("東京の".into());
        let r = check_split_leaks(&[], &[dev, test], None);
        assert!(r.is_clean());
    }

    #[test]
    fn manifest_split_mismatch_and_unknown_project() {
        let manifest: Manifest = serde_json::from_str(
            r#"{"name":"n","version":"v","created":"c","sources":[
            {"project":"a","repo_url":"u","commit":"c","license":"MIT","split":"dev"}],
            "files":{},"sha256":{}}"#,
        )
        .unwrap();
        let terms = [term("t1", "a", Split::Test), term("t2", "z", Split::Dev)];
        let r = check_split_leaks(&terms, &[], Some(&manifest));
        assert!(r.issues.contains(&LeakIssue::SplitMismatch {
            id: "t1".into(),
            project: "a".into(),
            manifest_split: Split::Dev,
            record_split: Split::Test
        }));
        assert!(r.issues.contains(&LeakIssue::UnknownProject {
            id: "t2".into(),
            project: "z".into()
        }));
    }

    fn splits() -> BTreeMap<String, Split> {
        [
            ("a".to_string(), Split::Dev),
            ("b".to_string(), Split::Dev),
            ("t1".to_string(), Split::Test),
            ("t2".to_string(), Split::Test),
        ]
        .into_iter()
        .collect()
    }

    #[test]
    fn unseen_project_rejects_test_projects_in_dictionary() {
        let cases = [case("c1", Some("t1"), Split::Test, "あ")];
        let ok = DictionaryProvenance::new(
            EvalSetting::UnseenProject,
            "dev dict",
            &["a".into(), "b".into()],
            &cases,
        );
        assert_eq!(ok.evaluated_projects, BTreeSet::from(["t1".to_string()]));
        assert!(check_dictionary_provenance(&ok, &splits()).is_clean());

        let leak = DictionaryProvenance::new(
            EvalSetting::UnseenProject,
            "leaky",
            &["a".into(), "t1".into(), "t2".into()],
            &cases,
        );
        let r = check_dictionary_provenance(&leak, &splits());
        assert!(r
            .issues
            .contains(&LeakIssue::DictionaryUsesEvaluatedProject {
                project: "t1".into()
            }));
        assert!(r.issues.contains(&LeakIssue::DictionaryUsesTestProject {
            project: "t2".into()
        }));
        // t1 is both evaluated and test: reported under both rules
        assert!(r.issues.contains(&LeakIssue::DictionaryUsesTestProject {
            project: "t1".into()
        }));
    }

    #[test]
    fn cross_project_allows_other_test_projects_but_not_evaluated_one() {
        let cases = [case("c1", Some("t1"), Split::Test, "あ")];
        let ok =
            DictionaryProvenance::new(EvalSetting::CrossProject, "other", &["t2".into()], &cases);
        assert!(check_dictionary_provenance(&ok, &splits()).is_clean());
        let bad =
            DictionaryProvenance::new(EvalSetting::CrossProject, "self", &["t1".into()], &cases);
        assert!(!check_dictionary_provenance(&bad, &splits()).is_clean());
    }

    #[test]
    fn same_project_requires_matching_projects() {
        let cases = [
            case("c1", Some("t1"), Split::Test, "あ"),
            case("c2", None, Split::Test, "い"),
        ];
        let ok = DictionaryProvenance::new(EvalSetting::SameProject, "own", &["t1".into()], &cases);
        assert!(check_dictionary_provenance(&ok, &splits()).is_clean());
        let bad = DictionaryProvenance::new(
            EvalSetting::SameProject,
            "own+other",
            &["t1".into(), "t2".into()],
            &cases,
        );
        let r = check_dictionary_provenance(&bad, &splits());
        assert_eq!(
            r.issues,
            vec![LeakIssue::DictionaryProjectMismatch {
                dictionary_projects: vec!["t1".into(), "t2".into()],
                evaluated_projects: vec!["t1".into()],
            }]
        );
    }
}
