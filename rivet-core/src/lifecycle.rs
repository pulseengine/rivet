// SAFETY-REVIEW (SCRC Phase 1, DD-058): File-scope blanket allow for
// the v0.4.3 clippy restriction-lint escalation. These lints are
// enabled at workspace scope at `warn` so new violations surface in
// CI; the existing call sites here are grandfathered in via this
// file-level allow until Phase 2 (per-site #[allow(...)] + rewrite).
// Rationale per lint class:
//   * unwrap_used / expect_used: legacy sites — many are on parser
//     post-conditions, BTreeMap lookups by key just inserted, or
//     regex::new on literals. Safe to keep; will migrate to ? with
//     typed errors in Phase 2 where user-facing.
//   * indexing_slicing / arithmetic_side_effects: tight math in
//     CST offsets, layout coordinates, and counted-loop indices that
//     is reviewed but not rewritten to checked_* for readability.
//   * as_conversions / cast_possible_truncation / cast_sign_loss:
//     usize<->u32/u64 in offsets where the value range is bounded by
//     input size (bytes of a loaded YAML file).
//   * wildcard_enum_match_arm / match_wildcard_for_single_variants:
//     tolerant parsers intentionally catch-all on token kinds.
//   * panic: only reached on programmer-error invariants.
//   * print_stdout / print_stderr: rivet-cli binary I/O.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::wildcard_enum_match_arm,
    clippy::match_wildcard_for_single_variants,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented,
    clippy::dbg_macro,
    clippy::print_stdout,
    clippy::print_stderr
)]

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::links::LinkGraph;
use crate::model::{Artifact, TRACED_STATUSES};
use crate::schema::Schema;

/// A gap in the lifecycle traceability chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifecycleGap {
    /// The artifact with incomplete coverage.
    pub artifact_id: String,
    pub artifact_type: String,
    pub artifact_status: Option<String>,
    /// What's missing.
    pub missing: Vec<String>,
}

/// Check lifecycle completeness for artifacts using schema traceability rules.
///
/// For each artifact type that has traceability rules expecting backlinks or
/// forward links, verify that approved/implemented artifacts satisfy them.
/// Reports gaps where the traceability chain is incomplete.
///
/// Derives expectations from the schema rather than hardcoding type mappings.
pub fn check_lifecycle_completeness(
    artifacts: &[Artifact],
    schema: &Schema,
    graph: &LinkGraph,
) -> Vec<LifecycleGap> {
    // Each rule names the types that can satisfy it: any one of its
    // `from-types`, or of an alternate backlink's, is enough (#1441).
    let mut expected_backlink_types: BTreeMap<String, Vec<BTreeSet<&str>>> = BTreeMap::new();
    for rule in &schema.traceability_rules {
        if rule.required_backlink.is_some() && !rule.from_types.is_empty() {
            let accepted = rule
                .from_types
                .iter()
                .chain(rule.alternate_backlinks.iter().flat_map(|a| &a.from_types))
                .map(String::as_str)
                .collect();
            expected_backlink_types
                .entry(rule.source_type.clone())
                .or_default()
                .push(accepted);
        }
    }

    // Statuses that imply "this should be fully traced"
    let traced_statuses: HashSet<&str> = TRACED_STATUSES.iter().copied().collect();

    // Build artifact type lookup
    let artifact_type_map: BTreeMap<&str, &str> = artifacts
        .iter()
        .map(|a| (a.id.as_str(), a.artifact_type.as_str()))
        .collect();

    let mut gaps = Vec::new();

    for artifact in artifacts {
        // Skip verification artifacts — those with verifies/partially-verifies
        // links are leaf nodes in the traceability chain
        let is_verification = artifact
            .links
            .iter()
            .any(|l| l.link_type.contains("verifies"));
        if is_verification {
            continue;
        }

        // Only check artifact types that have traceability rules expecting backlinks
        let expected = match expected_backlink_types.get(&artifact.artifact_type) {
            Some(rules) => rules,
            None => continue,
        };

        // Only check artifacts with "done"-like status
        let status = match &artifact.status {
            Some(s) => s.as_str(),
            None => continue,
        };
        if !traced_statuses.contains(status) {
            continue;
        }

        // Collect types that link TO this artifact (backlinks from the graph)
        let backlink_types: BTreeSet<&str> = graph
            .backlinks_to(&artifact.id)
            .iter()
            .filter_map(|bl| artifact_type_map.get(bl.source.as_str()).copied())
            .collect();

        // Also check what this artifact links TO (forward links)
        // e.g., FEAT-001 --implements--> DD-031 means design-decision is covered
        let forward_types: BTreeSet<&str> = artifact
            .links
            .iter()
            .filter_map(|l| artifact_type_map.get(l.target.as_str()).copied())
            .collect();

        // Combine both directions
        let mut covered_types: BTreeSet<&str> = backlink_types;
        covered_types.extend(forward_types);

        // The types of every rule that none of them covers. A `BTreeSet`
        // keeps `--format text` and `--format json` byte-stable, which
        // diffing two validate reports needs (#746).
        let missing: BTreeSet<&str> = expected
            .iter()
            .filter(|accepted| accepted.is_disjoint(&covered_types))
            .flatten()
            .copied()
            .collect();
        let missing: Vec<String> = missing.into_iter().map(String::from).collect();

        if !missing.is_empty() {
            gaps.push(LifecycleGap {
                artifact_id: artifact.id.clone(),
                artifact_type: artifact.artifact_type.clone(),
                artifact_status: artifact.status.clone(),
                missing: if covered_types.is_empty() {
                    vec!["no downstream artifacts found".into()]
                } else {
                    missing
                },
            });
        }
    }

    gaps
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{Schema, Severity, TraceabilityRule};
    use crate::store::Store;
    use crate::test_helpers::{artifact_with_links, minimal_schema};

    fn make_artifact(
        id: &str,
        atype: &str,
        status: Option<&str>,
        links: Vec<(&str, &str)>,
    ) -> Artifact {
        let mut a = artifact_with_links(id, atype, &links);
        a.status = status.map(|s| s.into());
        a
    }

    fn make_schema_with_rules(rules: Vec<TraceabilityRule>) -> Schema {
        let mut file = minimal_schema("test");
        file.traceability_rules = rules;
        Schema::merge(&[file])
    }

    fn build_graph(artifacts: &[Artifact], schema: &Schema) -> LinkGraph {
        let mut store = Store::new();
        for a in artifacts {
            let _ = store.insert(a.clone());
        }
        LinkGraph::build(&store, schema)
    }

    // rivet: verifies REQ-004
    #[test]
    fn implemented_req_without_downstream_reports_gap() {
        let schema = make_schema_with_rules(vec![TraceabilityRule {
            name: "req-needs-feature".into(),
            description: "Requirements need features".into(),
            source_type: "requirement".into(),
            required_link: None,
            required_backlink: Some("satisfies".into()),
            target_types: vec![],
            from_types: vec!["feature".into()],
            severity: Severity::Warning,
            alternate_backlinks: vec![],
            exempt_when_field: None,
        }]);
        let artifacts = vec![make_artifact(
            "REQ-001",
            "requirement",
            Some("implemented"),
            vec![],
        )];
        let graph = build_graph(&artifacts, &schema);
        let gaps = check_lifecycle_completeness(&artifacts, &schema, &graph);
        assert_eq!(gaps.len(), 1);
        assert_eq!(gaps[0].artifact_id, "REQ-001");
    }

    // rivet: verifies REQ-004
    #[test]
    fn implemented_req_with_feature_has_coverage() {
        let schema = make_schema_with_rules(vec![TraceabilityRule {
            name: "req-needs-feature".into(),
            description: "Requirements need features".into(),
            source_type: "requirement".into(),
            required_link: None,
            required_backlink: Some("satisfies".into()),
            target_types: vec![],
            from_types: vec!["feature".into()],
            severity: Severity::Warning,
            alternate_backlinks: vec![],
            exempt_when_field: None,
        }]);
        let artifacts = vec![
            make_artifact("REQ-001", "requirement", Some("implemented"), vec![]),
            make_artifact(
                "FEAT-001",
                "feature",
                Some("done"),
                vec![("satisfies", "REQ-001")],
            ),
        ];
        let graph = build_graph(&artifacts, &schema);
        let gaps = check_lifecycle_completeness(&artifacts, &schema, &graph);
        // REQ-001 has a feature satisfying it — no gap for requirement
        let req_gaps: Vec<_> = gaps.iter().filter(|g| g.artifact_id == "REQ-001").collect();
        assert!(
            req_gaps.is_empty(),
            "REQ with satisfying feature should have no gap"
        );
    }

    // rivet: partially-verifies REQ-004
    #[test]
    fn draft_req_not_checked() {
        let schema = make_schema_with_rules(vec![TraceabilityRule {
            name: "req-needs-feature".into(),
            description: "Requirements need features".into(),
            source_type: "requirement".into(),
            required_link: None,
            required_backlink: Some("satisfies".into()),
            target_types: vec![],
            from_types: vec!["feature".into()],
            severity: Severity::Warning,
            alternate_backlinks: vec![],
            exempt_when_field: None,
        }]);
        let artifacts = vec![make_artifact(
            "REQ-001",
            "requirement",
            Some("draft"),
            vec![],
        )];
        let graph = build_graph(&artifacts, &schema);
        let gaps = check_lifecycle_completeness(&artifacts, &schema, &graph);
        assert!(gaps.is_empty()); // draft status not checked
    }

    // rivet: verifies REQ-004
    // #746 regression: the `missing` list on a `LifecycleGap` must be
    // sorted so `--format text` (joined) and `--format json` (raw) are
    // byte-stable across runs. The upstream `expected` set is a HashSet
    // whose iteration order flipped between processes; two identical
    // repo states used to emit `missing: [feature, design-decision]` on
    // one run and `[design-decision, feature]` on the next, breaking
    // `diff` and `grep -c` on the report (the exact symptom from the
    // issue body).
    #[test]
    fn lifecycle_gap_missing_is_sorted_alphabetically() {
        let rule = |name: &str, from: &[&str]| TraceabilityRule {
            name: name.into(),
            description: name.into(),
            source_type: "requirement".into(),
            required_link: None,
            required_backlink: Some("satisfies".into()),
            target_types: vec![],
            from_types: from.iter().map(|t| (*t).into()).collect(),
            severity: Severity::Warning,
            alternate_backlinks: vec![],
            exempt_when_field: None,
        };
        let schema = make_schema_with_rules(vec![
            rule("needs-a-feature", &["feature"]),
            // Out of order, and across rules.
            rule("needs-a-test", &["test"]),
            rule("needs-a-decision", &["design-decision"]),
        ]);
        // Provide ONE covered type so the `covered_types.is_empty()`
        // "no downstream artifacts found" short-circuit doesn't fire and
        // we exercise the real `missing` list ordering.
        let artifacts = vec![
            make_artifact("REQ-001", "requirement", Some("implemented"), vec![]),
            make_artifact("FEAT-001", "feature", None, vec![("satisfies", "REQ-001")]),
        ];
        let graph = build_graph(&artifacts, &schema);
        let gaps = check_lifecycle_completeness(&artifacts, &schema, &graph);
        let req_gap = gaps
            .iter()
            .find(|g| g.artifact_id == "REQ-001")
            .expect("REQ-001 should have a gap for the two uncovered types");
        assert_eq!(
            req_gap.missing,
            vec!["design-decision".to_string(), "test".to_string()],
            "missing must be sorted alphabetically for byte-stable reports"
        );
    }

    /// #1441: every from-type of every rule was demanded, so a requirement
    /// that `validate` found satisfied by a feature still "missed" a decision.
    // rivet: verifies REQ-004
    #[test]
    fn one_accepted_type_satisfies_a_rule() {
        let schema = make_schema_with_rules(vec![TraceabilityRule {
            name: "requirement-coverage".into(),
            description: "a feature or a decision".into(),
            source_type: "requirement".into(),
            required_link: None,
            required_backlink: Some("satisfies".into()),
            target_types: vec![],
            from_types: vec!["design-decision".into(), "feature".into()],
            severity: Severity::Warning,
            alternate_backlinks: vec![crate::schema::AlternateBacklink {
                link_type: "implements".into(),
                from_types: vec!["component".into()],
            }],
            exempt_when_field: None,
        }]);
        let gaps_for = |from: &str| {
            let artifacts = vec![
                make_artifact("REQ-001", "requirement", Some("implemented"), vec![]),
                make_artifact("X-001", from, None, vec![("satisfies", "REQ-001")]),
            ];
            let graph = build_graph(&artifacts, &schema);
            check_lifecycle_completeness(&artifacts, &schema, &graph)
        };
        for from in ["feature", "design-decision", "component"] {
            assert!(gaps_for(from).is_empty(), "{from}");
        }
        assert_eq!(
            gaps_for("test")[0].missing,
            ["component", "design-decision", "feature"]
        );
    }

    // rivet: verifies REQ-004
    #[test]
    fn fully_covered_req_no_gap() {
        let schema = make_schema_with_rules(vec![TraceabilityRule {
            name: "req-needs-feature".into(),
            description: "reqs need features".into(),
            source_type: "requirement".into(),
            required_link: None,
            required_backlink: Some("satisfies".into()),
            target_types: vec![],
            from_types: vec!["feature".into(), "design-decision".into()],
            severity: Severity::Warning,
            alternate_backlinks: vec![],
            exempt_when_field: None,
        }]);
        let artifacts = vec![
            make_artifact("REQ-001", "requirement", Some("implemented"), vec![]),
            make_artifact("FEAT-001", "feature", None, vec![("satisfies", "REQ-001")]),
            make_artifact(
                "DD-001",
                "design-decision",
                None,
                vec![("satisfies", "REQ-001")],
            ),
        ];
        let graph = build_graph(&artifacts, &schema);
        let gaps = check_lifecycle_completeness(&artifacts, &schema, &graph);
        assert!(gaps.is_empty()); // all expected types present
    }
}
