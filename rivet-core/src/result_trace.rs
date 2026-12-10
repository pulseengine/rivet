//! Forward req → test-result trace (#547 / REQ-238).
//!
//! The trace graph is authored "upstream": a verification/test artifact carries
//! an outgoing `verifies` link to the requirement it covers, and its pass/fail
//! outcome lives in the [`ResultStore`] keyed by that verification's id. So
//! "given a requirement, what are its test results?" means walking **backlinks**
//! (incoming links) from the requirement — possibly several hops, e.g. the
//! ASPICE chain `sw-req <- sw-detail-design <- unit-verification` — and reading
//! the latest result for each reached artifact.
//!
//! This module computes that trace as plain data; the CLI and the `rivet serve`
//! dashboard render it (the dashboard adds the graphical view).

// SAFETY-REVIEW (SCRC Phase 1, DD-058): file-scope allow, see sibling modules.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]

use std::collections::{BTreeSet, VecDeque};

use crate::links::LinkGraph;
use crate::results::{ResultStore, TestStatus};

/// One artifact reached while tracing backwards from a requirement toward its
/// test evidence.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ResultTraceNode {
    /// The reached artifact's id.
    pub artifact_id: String,
    /// The id one hop closer to the root that this node links to (its parent in
    /// the trace tree) — so a consumer can draw edges. `None` for depth-1 nodes
    /// whose parent is the root itself is still the root's id.
    pub via_target: String,
    /// The link type connecting this node to `via_target` (e.g. `verifies`,
    /// `satisfies`).
    pub link_type: String,
    /// Hops from the root requirement (1 = directly links to it).
    pub distance: usize,
    /// Latest test-result status for this artifact, if the result store has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<TestStatus>,
}

impl ResultTraceNode {
    /// True when this node carries an actual test outcome (i.e. it is a leaf
    /// verification with a recorded result), as opposed to an intermediate
    /// design/architecture artifact on the path.
    pub fn has_result(&self) -> bool {
        self.status.is_some()
    }
}

/// Trace from a requirement to the test results that cover it.
///
/// Breadth-first over backlinks from `root`, up to `max_depth` hops (a sane
/// default is 4 — long enough for the ASPICE V, short enough to stay cheap).
/// Every reached artifact is returned once (nearest distance wins), annotated
/// with its latest test-result status if any. The result is sorted by
/// `(distance, artifact_id)` for stable rendering. `root` itself is not
/// included.
pub fn trace_test_results(
    root: &str,
    graph: &LinkGraph,
    results: &ResultStore,
    max_depth: usize,
) -> Vec<ResultTraceNode> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    seen.insert(root.to_string());
    let mut out: Vec<ResultTraceNode> = Vec::new();
    let mut queue: VecDeque<(String, usize)> = VecDeque::new();
    queue.push_back((root.to_string(), 0));

    while let Some((current, depth)) = queue.pop_front() {
        if depth >= max_depth {
            continue;
        }
        // Deterministic order: sort backlinks by (source, link_type).
        let mut backlinks: Vec<&crate::links::Backlink> =
            graph.backlinks_to(&current).iter().collect();
        backlinks.sort_by(|a, b| a.source.cmp(&b.source).then(a.link_type.cmp(&b.link_type)));
        for bl in backlinks {
            if !seen.insert(bl.source.clone()) {
                continue;
            }
            let status = results.status_across_environments(&bl.source);
            out.push(ResultTraceNode {
                artifact_id: bl.source.clone(),
                via_target: current.clone(),
                link_type: bl.link_type.clone(),
                distance: depth + 1,
                status,
            });
            queue.push_back((bl.source.clone(), depth + 1));
        }
    }

    out.sort_by(|a, b| {
        a.distance
            .cmp(&b.distance)
            .then(a.artifact_id.cmp(&b.artifact_id))
    });
    out
}

/// Roll up a trace into a one-line verdict for the root requirement: does it
/// have any test evidence, and did all recorded results pass?
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TraceVerdict {
    /// At least one reached verification recorded a result, and every recorded
    /// result passed.
    Passing,
    /// At least one reached verification recorded a failing/erroring result.
    Failing,
    /// No reached artifact has any recorded test result.
    NoEvidence,
}

/// Summarise a trace (as produced by [`trace_test_results`]).
pub fn verdict(nodes: &[ResultTraceNode]) -> TraceVerdict {
    let mut any = false;
    let mut all_pass = true;
    for n in nodes {
        match n.status.as_ref() {
            Some(TestStatus::Pass) => any = true,
            Some(_) => {
                any = true;
                all_pass = false;
            }
            None => {}
        }
    }
    match (any, all_pass) {
        (false, _) => TraceVerdict::NoEvidence,
        (true, true) => TraceVerdict::Passing,
        (true, false) => TraceVerdict::Failing,
    }
}

/// One node of the trace rendered as a tree rather than a flat list.
///
/// [`trace_test_results`] already returns a tree — it walks breadth-first with a
/// `seen` set, so every reached artifact has exactly one `via_target` — but it
/// returns that tree flattened, which is why the dashboard rendered deep ASPICE
/// chains as an undifferentiated wall of hops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceTreeNode<'a> {
    /// The flat node this tree entry wraps.
    pub node: &'a ResultTraceNode,
    /// Nodes one hop further from the requirement.
    pub children: Vec<TraceTreeNode<'a>>,
}

impl TraceTreeNode<'_> {
    /// Total nodes in this subtree, including itself.
    pub fn len(&self) -> usize {
        1 + self.children.iter().map(TraceTreeNode::len).sum::<usize>()
    }

    /// Always false — a `TraceTreeNode` contains at least itself. Present
    /// because clippy asks for it alongside `len`.
    pub fn is_empty(&self) -> bool {
        false
    }
}

/// Rebuild the parent/child structure that [`trace_test_results`] flattens.
///
/// Nodes are attached to the entry whose `artifact_id` equals their
/// `via_target`; those pointing at `root` become top-level.
///
/// A node whose `via_target` names something not in `nodes` and is not `root`
/// is **kept at top level, not dropped**. Silently discarding it would make the
/// rendered tree smaller than the trace it claims to show — a view that looks
/// complete while omitting hops is exactly the failure this trace exists to
/// prevent. [`tree_preserves_every_node`] pins that.
pub fn as_tree<'a>(root: &str, nodes: &'a [ResultTraceNode]) -> Vec<TraceTreeNode<'a>> {
    use std::collections::BTreeMap;

    // child via_target -> the nodes hanging off it, input order preserved.
    let mut by_parent: BTreeMap<&str, Vec<&'a ResultTraceNode>> = BTreeMap::new();
    for n in nodes {
        by_parent.entry(n.via_target.as_str()).or_default().push(n);
    }
    fn build<'a>(
        parent: &str,
        by_parent: &BTreeMap<&str, Vec<&'a ResultTraceNode>>,
        on_path: &mut Vec<String>,
    ) -> Vec<TraceTreeNode<'a>> {
        by_parent
            .get(parent)
            .map(|kids| {
                kids.iter()
                    .filter_map(|n| {
                        let id = n.artifact_id.as_str();
                        // `trace_test_results` cannot produce a cycle — its
                        // `seen` set makes the walk a tree — but a hand-built
                        // or future input could, and unguarded recursion would
                        // turn that into a stack overflow.
                        //
                        // This tracks the CURRENT PATH rather than capping
                        // depth. An earlier version bailed out past depth 64,
                        // which silently dropped the entire subtree — the exact
                        // node loss `tree_preserves_every_node` forbids, and
                        // invisible because nothing exercised the guard. The
                        // rivet-core mutation gate is what surfaced it: the
                        // comparison survived mutation, meaning no test
                        // distinguished `>` from `==`. A legitimately deep
                        // chain must render in full; only a genuine revisit is
                        // skipped.
                        if on_path.iter().any(|p| p == id) {
                            return None;
                        }
                        on_path.push(id.to_string());
                        let children = build(id, by_parent, on_path);
                        on_path.pop();
                        Some(TraceTreeNode { node: n, children })
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn collect_ids(nodes: &[TraceTreeNode<'_>], out: &mut std::collections::BTreeSet<String>) {
        for n in nodes {
            out.insert(n.node.artifact_id.clone());
            collect_ids(&n.children, out);
        }
    }

    let mut on_path: Vec<String> = vec![root.to_string()];
    let mut out = build(root, &by_parent, &mut on_path);

    // Nothing may be lost. Rather than special-casing orphans, sweep for any
    // input node absent from the tree and re-home it at top level. That covers
    // both a parent that was never reached and a group of nodes cycling among
    // themselves with no path from the root. Neither is reachable from
    // `trace_test_results`, and both would otherwise vanish silently — a
    // rendered tree smaller than the trace it claims to show.
    let mut rendered = std::collections::BTreeSet::new();
    collect_ids(&out, &mut rendered);
    for n in nodes {
        if rendered.contains(&n.artifact_id) {
            continue;
        }
        let mut path = vec![n.artifact_id.clone()];
        let subtree = TraceTreeNode {
            node: n,
            children: build(&n.artifact_id, &by_parent, &mut path),
        };
        collect_ids(std::slice::from_ref(&subtree), &mut rendered);
        out.push(subtree);
    }
    out
}

/// How many backlink hops [`evidence_for`] follows. The ASPICE chain
/// `sw-req <- sw-detail-design <- unit-verification` is two; four leaves room.
pub const EVIDENCE_DEPTH: usize = 4;

/// What the recorded results say about one artifact, as the release gate
/// (`release.require: results`, #1129) and `rivet coverage --tests` (#1128)
/// read them.
///
/// Deliberately NOT [`verdict`]. That roll-up counts a skip as failing, which
/// is right for `rivet trace-results`' exit code but not here: a skipped test
/// did not exercise the requirement, so it reads like having no result at
/// all. A skip still does not make anything ready; it only stops being
/// reported as a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum EvidenceState {
    /// A latest result passed, and none failed or errored.
    Passing,
    /// A latest result failed or errored. Dominates any pass.
    Failing,
    /// Results are recorded, but every one is `skip` or `blocked`.
    NotExercised,
    /// Nothing is recorded for the artifact or anything that traces to it.
    NoResults,
}

/// One latest result that [`evidence_for`] read.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct EvidenceHit {
    /// The artifact the result is recorded against: the root itself, or an
    /// artifact that traces to it (typically a verification).
    pub artifact_id: String,
    /// The run that recorded it, so a reviewer can tell a CI run from a bench.
    pub run_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    pub status: TestStatus,
}

/// The classified evidence for one artifact.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Evidence {
    pub state: EvidenceState,
    /// Every latest result read: the root's first, then in trace order.
    pub hits: Vec<EvidenceHit>,
}

impl Evidence {
    /// The hits whose latest result passed.
    pub fn passing(&self) -> impl Iterator<Item = &EvidenceHit> {
        self.hits.iter().filter(|h| h.status.is_pass())
    }

    /// Require a passing latest result in each of `required` (#1241) and
    /// return the environments that have none. When one is missing, a
    /// `Passing` state becomes `NotExercised`: a pass on `macos-arm64` says
    /// nothing about `rpi5`. A pass recorded with no environment matches no
    /// required one. `Failing` and `NoResults` keep their state, since they
    /// already withhold the artifact. An empty `required` changes nothing.
    /// An entry that was not written as text never matches.
    pub fn require_environments(&mut self, required: &[RequiredEnvironment]) -> Vec<String> {
        let missing: Vec<String> = required
            .iter()
            .filter(|env| {
                !(env.is_text
                    && self
                        .passing()
                        .any(|h| h.environment.as_deref() == Some(env.name.as_str())))
            })
            .map(|env| env.name.clone())
            .collect();
        if self.state == EvidenceState::Passing && !missing.is_empty() {
            self.state = EvidenceState::NotExercised;
        }
        missing
    }
}

/// The environments `artifact` declares it must pass on: its
/// `fields: { verify-on: [macos-arm64, rpi5] }`, or one name as a string
/// (#1241). The names are matched against a results file's
/// `run.environment` exactly. A non-text entry (`1`, `true`, a mapping) is
/// kept, named by its YAML text, with `is_text` false: it matches no
/// environment, even one recorded as `"1"`, and withholds the artifact
/// instead of being dropped, so a malformed declaration fails closed.
pub fn verify_on(artifact: &crate::model::Artifact) -> Vec<RequiredEnvironment> {
    use rivet_yaml::Value;
    let text = |v: &Value| match v {
        Value::String(s) => RequiredEnvironment {
            name: s.clone(),
            is_text: true,
        },
        other => RequiredEnvironment {
            name: rivet_yaml::to_string(other)
                .map(|t| t.trim_end().to_string())
                .unwrap_or_default(),
            is_text: false,
        },
    };
    match artifact.fields.get(VERIFY_ON) {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Sequence(items)) => items.iter().map(text).collect(),
        Some(one) => vec![text(one)],
    }
}

/// The artifact field naming the environments it must pass on (#1241).
pub const VERIFY_ON: &str = "verify-on";

/// One `verify-on` entry (#1241): its name, and whether it was written as
/// text. Only a text entry can be matched by a result's `run.environment`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequiredEnvironment {
    pub name: String,
    pub is_text: bool,
}

/// The latest recorded result of `root` ITSELF and of every artifact
/// [`trace_test_results`] reaches from it, classified into [`EvidenceState`].
///
/// The root's own result counts. [`trace_test_results`] never reads it, which
/// suits a trace view but not evidence: a hardware-in-the-loop run recorded
/// straight against `REQ-PIX-001` (#1128) IS that requirement's evidence, with
/// no verification artifact in between.
///
/// Like the trace, this follows every backlink type, so a requirement that
/// another one `traces-to` inherits that one's results. For a gate that only
/// adds conditions to a ready status, a related failure blocking is the
/// conservative side of that looseness.
pub fn evidence_for(
    root: &str,
    graph: &LinkGraph,
    results: &ResultStore,
    max_depth: usize,
) -> Evidence {
    let mut ids = vec![root.to_string()];
    ids.extend(
        trace_test_results(root, graph, results, max_depth)
            .into_iter()
            .map(|n| n.artifact_id),
    );
    // One hit per (artifact, environment): a newer pass on one target must
    // not replace a failure on another (#1241).
    let hits: Vec<EvidenceHit> = ids
        .iter()
        .flat_map(|id| {
            results
                .latest_per_environment(id)
                .into_iter()
                .map(|(meta, r)| EvidenceHit {
                    artifact_id: id.clone(),
                    run_id: meta.id.clone(),
                    environment: meta.environment.clone(),
                    status: r.status.clone(),
                })
        })
        .collect();
    let state = if hits.iter().any(|h| h.status.is_fail()) {
        EvidenceState::Failing
    } else if hits.iter().any(|h| h.status.is_pass()) {
        EvidenceState::Passing
    } else if hits.is_empty() {
        EvidenceState::NoResults
    } else {
        EvidenceState::NotExercised
    };
    Evidence { state, hits }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Artifact, Link};
    use crate::results::{RunMetadata, TestResult, TestRun};
    use crate::schema::Schema;
    use crate::store::Store;

    fn artifact(id: &str, ty: &str, links: &[(&str, &str)]) -> Artifact {
        Artifact {
            id: id.to_string(),
            artifact_type: ty.to_string(),
            links: links.iter().map(|(lt, tgt)| Link::new(*lt, *tgt)).collect(),
            ..Default::default()
        }
    }

    fn run(results: &[(&str, TestStatus)]) -> TestRun {
        TestRun {
            run: RunMetadata {
                id: "r1".into(),
                timestamp: "2026-07-01".into(),
                source: None,
                environment: None,
                commit: None,
            },
            results: results
                .iter()
                .map(|(id, st)| TestResult {
                    artifact: id.to_string(),
                    status: st.clone(),
                    duration: None,
                    message: None,
                    links: Vec::new(),
                })
                .collect(),
            source_file: None,
        }
    }

    #[test]
    fn traces_multi_hop_aspice_chain_to_results() {
        // sw-req <- (satisfies) sw-detail-design <- (verifies) unit-verification
        let mut store = Store::new();
        store.insert(artifact("REQ-1", "sw-req", &[])).unwrap();
        store
            .insert(artifact(
                "DD-1",
                "sw-detail-design",
                &[("satisfies", "REQ-1")],
            ))
            .unwrap();
        store
            .insert(artifact(
                "UV-1",
                "unit-verification",
                &[("verifies", "DD-1")],
            ))
            .unwrap();
        let graph = LinkGraph::build(&store, &Schema::merge(&[]));

        let mut results = ResultStore::new();
        results.insert(run(&[("UV-1", TestStatus::Pass)]));

        let trace = trace_test_results("REQ-1", &graph, &results, 4);
        // Both DD-1 (depth 1, no result) and UV-1 (depth 2, pass) are reached.
        assert_eq!(trace.len(), 2);
        assert_eq!(trace[0].artifact_id, "DD-1");
        assert_eq!(trace[0].distance, 1);
        assert!(!trace[0].has_result());
        assert_eq!(trace[1].artifact_id, "UV-1");
        assert_eq!(trace[1].distance, 2);
        assert_eq!(trace[1].status, Some(TestStatus::Pass));
        assert_eq!(verdict(&trace), TraceVerdict::Passing);
    }

    #[test]
    fn a_failing_result_makes_the_verdict_failing() {
        let mut store = Store::new();
        store.insert(artifact("REQ-1", "requirement", &[])).unwrap();
        store
            .insert(artifact("T-1", "test", &[("verifies", "REQ-1")]))
            .unwrap();
        store
            .insert(artifact("T-2", "test", &[("verifies", "REQ-1")]))
            .unwrap();
        let graph = LinkGraph::build(&store, &Schema::merge(&[]));
        let mut results = ResultStore::new();
        results.insert(run(&[("T-1", TestStatus::Pass), ("T-2", TestStatus::Fail)]));

        let trace = trace_test_results("REQ-1", &graph, &results, 4);
        assert_eq!(trace.len(), 2);
        assert_eq!(verdict(&trace), TraceVerdict::Failing);
    }

    #[test]
    fn no_backlinks_or_no_results_is_no_evidence() {
        let mut store = Store::new();
        store.insert(artifact("REQ-1", "requirement", &[])).unwrap();
        store
            .insert(artifact(
                "DD-1",
                "design-decision",
                &[("satisfies", "REQ-1")],
            ))
            .unwrap();
        let graph = LinkGraph::build(&store, &Schema::merge(&[]));
        let results = ResultStore::new();

        let trace = trace_test_results("REQ-1", &graph, &results, 4);
        assert_eq!(trace.len(), 1); // DD-1 reached, but no result
        assert_eq!(verdict(&trace), TraceVerdict::NoEvidence);
    }

    #[test]
    fn depth_limit_is_respected() {
        let mut store = Store::new();
        store.insert(artifact("REQ-1", "requirement", &[])).unwrap();
        store
            .insert(artifact("A", "x", &[("satisfies", "REQ-1")]))
            .unwrap();
        store
            .insert(artifact("B", "x", &[("satisfies", "A")]))
            .unwrap();
        let graph = LinkGraph::build(&store, &Schema::merge(&[]));
        let results = ResultStore::new();

        let trace = trace_test_results("REQ-1", &graph, &results, 1);
        assert_eq!(trace.len(), 1); // only A (depth 1); B is at depth 2
        assert_eq!(trace[0].artifact_id, "A");
    }

    fn node(id: &str, via: &str, dist: usize) -> ResultTraceNode {
        ResultTraceNode {
            artifact_id: id.into(),
            via_target: via.into(),
            link_type: "verifies".into(),
            distance: dist,
            status: None,
        }
    }

    /// REQ-274: the flat trace is already a tree; `as_tree` restores the shape
    /// so deep chains can render folded instead of as a wall of hops.
    ///
    /// rivet: verifies REQ-274
    #[test]
    fn tree_nests_a_deep_chain() {
        // REQ-1 <- DD-1 <- UT-1 : the ASPICE-style chain from the issue.
        let flat = vec![node("DD-1", "REQ-1", 1), node("UT-1", "DD-1", 2)];
        let tree = as_tree("REQ-1", &flat);
        assert_eq!(tree.len(), 1, "only DD-1 hangs off the requirement");
        assert_eq!(tree[0].node.artifact_id, "DD-1");
        assert_eq!(tree[0].children.len(), 1);
        assert_eq!(tree[0].children[0].node.artifact_id, "UT-1");
        assert!(tree[0].children[0].children.is_empty());
    }

    /// Siblings at the same depth stay siblings, and input order is preserved
    /// so the rendered tree matches the deterministic order the walk produced.
    ///
    /// rivet: verifies REQ-274
    #[test]
    fn tree_keeps_siblings_and_input_order() {
        let flat = vec![
            node("A", "REQ-1", 1),
            node("B", "REQ-1", 1),
            node("A-child", "A", 2),
        ];
        let tree = as_tree("REQ-1", &flat);
        let ids: Vec<&str> = tree.iter().map(|t| t.node.artifact_id.as_str()).collect();
        assert_eq!(ids, vec!["A", "B"]);
        assert_eq!(tree[0].children.len(), 1);
        assert!(tree[1].children.is_empty());
    }

    /// The load-bearing invariant: a rendered tree must show every hop the
    /// flat trace contains. A view that silently omits nodes is worse than a
    /// flat one, because it looks complete.
    ///
    /// Covers the orphan case too — a node whose parent was never reached must
    /// surface at top level rather than vanish.
    ///
    /// rivet: verifies REQ-274
    #[test]
    fn tree_preserves_every_node() {
        let cases: Vec<Vec<ResultTraceNode>> = vec![
            vec![],
            vec![node("A", "REQ-1", 1)],
            vec![node("A", "REQ-1", 1), node("B", "A", 2), node("C", "B", 3)],
            vec![
                node("A", "REQ-1", 1),
                node("B", "REQ-1", 1),
                node("C", "A", 2),
            ],
            // orphan: parent "GHOST" is not in the set and is not the root
            vec![node("A", "REQ-1", 1), node("ORPHAN", "GHOST", 2)],
        ];
        for flat in cases {
            let tree = as_tree("REQ-1", &flat);
            let total: usize = tree.iter().map(TraceTreeNode::len).sum();
            assert_eq!(
                total,
                flat.len(),
                "tree dropped nodes: {} in, {} out — input {:?}",
                flat.len(),
                total,
                flat.iter().map(|n| &n.artifact_id).collect::<Vec<_>>()
            );
        }
    }

    /// An empty trace yields an empty tree rather than a phantom root.
    ///
    /// rivet: verifies REQ-274
    #[test]
    fn tree_of_empty_trace_is_empty() {
        assert!(as_tree("REQ-1", &[]).is_empty());
    }

    /// The rivet-core mutation gate found the depth guard untested — the `>`
    /// comparison survived mutation to both `==` and `>=`, meaning no test
    /// distinguished them. Writing the test exposed a real defect: the guard
    /// bailed out past depth 64 and silently dropped the whole subtree, which
    /// is the node loss `tree_preserves_every_node` exists to forbid.
    ///
    /// A legitimately deep chain must render in full.
    ///
    /// rivet: verifies REQ-274
    #[test]
    fn a_very_deep_chain_keeps_every_node() {
        const DEPTH: usize = 200;
        let mut flat = vec![node("N0", "REQ-1", 1)];
        for i in 1..DEPTH {
            flat.push(node(&format!("N{i}"), &format!("N{}", i - 1), i + 1));
        }
        let tree = as_tree("REQ-1", &flat);
        let total: usize = tree.iter().map(TraceTreeNode::len).sum();
        assert_eq!(total, DEPTH, "a {DEPTH}-deep chain lost nodes");

        // and it is genuinely nested, not flattened into siblings
        assert_eq!(tree.len(), 1);
        let mut n = &tree[0];
        let mut walked = 1;
        while let Some(child) = n.children.first() {
            n = child;
            walked += 1;
        }
        assert_eq!(walked, DEPTH, "chain is not nested to full depth");
    }

    /// A cyclic input cannot come from `trace_test_results`, but it must
    /// terminate rather than recurse forever if it ever arrives — and its
    /// nodes must still surface rather than vanish.
    ///
    /// rivet: verifies REQ-274
    #[test]
    fn a_cycle_terminates_and_keeps_its_nodes() {
        let flat = vec![node("A", "B", 1), node("B", "A", 2)];
        let tree = as_tree("REQ-1", &flat);
        let total: usize = tree.iter().map(TraceTreeNode::len).sum();
        assert_eq!(
            total,
            flat.len(),
            "a cycle unreachable from the root must still surface both nodes"
        );
    }

    /// `is_empty` exists because clippy requires it alongside `len`; a node
    /// always contains at least itself. Pinned so it cannot silently become
    /// `true` and make a populated subtree read as empty — the mutation gate
    /// flagged exactly that substitution as surviving.
    ///
    /// rivet: verifies REQ-274
    #[test]
    fn a_tree_node_is_never_empty() {
        let flat = vec![node("A", "REQ-1", 1), node("B", "A", 2)];
        let tree = as_tree("REQ-1", &flat);
        assert!(!tree[0].is_empty());
        assert!(!tree[0].children[0].is_empty());
        assert_eq!(tree[0].len(), 2);
        assert_eq!(tree[0].children[0].len(), 1);
    }

    fn run_at(id: &str, ts: &str, env: Option<&str>, results: &[(&str, TestStatus)]) -> TestRun {
        let mut r = run(results);
        r.run.id = id.into();
        r.run.timestamp = ts.into();
        r.run.environment = env.map(String::from);
        r
    }

    /// REQ-1 <- (verifies) TEST-1 and TEST-2.
    fn two_verifiers() -> LinkGraph {
        let mut store = Store::new();
        store.insert(artifact("REQ-1", "requirement", &[])).unwrap();
        for t in ["TEST-1", "TEST-2"] {
            store
                .insert(artifact(t, "verification", &[("verifies", "REQ-1")]))
                .unwrap();
        }
        LinkGraph::build(&store, &Schema::merge(&[]))
    }

    fn state(results: &[(&str, TestStatus)]) -> EvidenceState {
        let mut rs = ResultStore::new();
        if !results.is_empty() {
            rs.insert(run(results));
        }
        evidence_for("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH).state
    }

    // rivet: verifies REQ-414
    #[test]
    fn a_result_recorded_against_the_requirement_itself_is_its_evidence() {
        let mut rs = ResultStore::new();
        rs.insert(run_at(
            "bench-7",
            "2026-10-01",
            Some("hitl-pixhawk-6x"),
            &[("REQ-1", TestStatus::Pass)],
        ));
        let ev = evidence_for("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH);
        assert_eq!(ev.state, EvidenceState::Passing);
        assert_eq!(
            ev.hits,
            vec![EvidenceHit {
                artifact_id: "REQ-1".into(),
                run_id: "bench-7".into(),
                environment: Some("hitl-pixhawk-6x".into()),
                status: TestStatus::Pass,
            }]
        );
    }

    // rivet: verifies REQ-414
    #[test]
    fn evidence_states_follow_the_skip_is_not_exercised_rule() {
        use TestStatus::*;
        assert_eq!(state(&[]), EvidenceState::NoResults);
        assert_eq!(state(&[("TEST-1", Pass)]), EvidenceState::Passing);
        assert_eq!(
            state(&[("TEST-1", Pass), ("TEST-2", Skip)]),
            EvidenceState::Passing
        );
        assert_eq!(state(&[("TEST-1", Skip)]), EvidenceState::NotExercised);
        assert_eq!(state(&[("TEST-1", Blocked)]), EvidenceState::NotExercised);
        assert_eq!(
            state(&[("TEST-1", Pass), ("TEST-2", Fail)]),
            EvidenceState::Failing
        );
        assert_eq!(state(&[("TEST-1", Error)]), EvidenceState::Failing);
        assert_eq!(
            state(&[("TEST-1", Skip), ("REQ-1", Fail)]),
            EvidenceState::Failing
        );
    }

    // rivet: verifies REQ-414
    #[test]
    fn only_the_latest_result_of_each_artifact_counts() {
        let mut rs = ResultStore::new();
        rs.insert(run_at(
            "old",
            "2026-09-01",
            None,
            &[("TEST-1", TestStatus::Fail)],
        ));
        rs.insert(run_at(
            "new",
            "2026-10-01",
            None,
            &[("TEST-1", TestStatus::Pass)],
        ));
        let ev = evidence_for("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH);
        assert_eq!(ev.state, EvidenceState::Passing);
        assert_eq!(
            ev.passing().map(|h| h.run_id.as_str()).collect::<Vec<_>>(),
            ["new"]
        );
    }

    // rivet: verifies REQ-417
    #[test]
    fn a_newer_pass_on_one_environment_does_not_hide_a_failure_on_another() {
        let mut rs = ResultStore::new();
        rs.insert(run_at(
            "ci-rpi5",
            "2026-11-13T10:00:00Z",
            Some("rpi5"),
            &[("TEST-1", TestStatus::Fail)],
        ));
        rs.insert(run_at(
            "ci-macos",
            "2026-11-13T11:00:00Z",
            Some("macos-arm64"),
            &[("TEST-1", TestStatus::Pass)],
        ));
        let ev = evidence_for("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH);
        assert_eq!(ev.state, EvidenceState::Failing, "hits: {:?}", ev.hits);
        let mut runs: Vec<&str> = ev.hits.iter().map(|h| h.run_id.as_str()).collect();
        runs.sort_unstable();
        assert_eq!(runs, vec!["ci-macos", "ci-rpi5"]);

        // The trace shows the failure too, so its verdict agrees.
        let trace = trace_test_results("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH);
        let t1 = trace.iter().find(|n| n.artifact_id == "TEST-1").unwrap();
        assert_eq!(t1.status, Some(TestStatus::Fail));
        assert_eq!(verdict(&trace), TraceVerdict::Failing);

        // A newer pass on the failing environment itself clears it.
        rs.insert(run_at(
            "ci-rpi5-2",
            "2026-11-13T12:00:00Z",
            Some("rpi5"),
            &[("TEST-1", TestStatus::Pass)],
        ));
        let ev = evidence_for("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH);
        assert_eq!(ev.state, EvidenceState::Passing, "hits: {:?}", ev.hits);
        assert_eq!(ev.hits.len(), 2, "hits: {:?}", ev.hits);
    }

    /// `ev` after [`Evidence::require_environments`], with what it found
    /// missing.
    fn with_envs(mut ev: Evidence, required: &[RequiredEnvironment]) -> (Evidence, Vec<String>) {
        let missing = ev.require_environments(required);
        (ev, missing)
    }

    /// A requirement that declares `verify-on` needs a pass in each listed
    /// environment; one with no pass reads "not exercised on" it (#1241).
    // rivet: verifies REQ-429
    #[test]
    fn verify_on_needs_a_pass_in_every_listed_environment() {
        let envs = |l: &[&str]| l.iter().map(|e| e.to_string()).collect::<Vec<_>>();
        let req = |l: &[&str]| {
            l.iter()
                .map(|n| RequiredEnvironment {
                    name: n.to_string(),
                    is_text: true,
                })
                .collect::<Vec<_>>()
        };
        let required = req(&["macos-arm64", "rpi5"]);
        let mut rs = ResultStore::new();
        rs.insert(run_at(
            "ci-macos",
            "2026-11-13T11:00:00Z",
            Some("macos-arm64"),
            &[("TEST-1", TestStatus::Pass)],
        ));
        let ev = evidence_for("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH);
        assert_eq!(ev.state, EvidenceState::Passing);
        let (ev, missing) = with_envs(ev, &required);
        assert_eq!(ev.state, EvidenceState::NotExercised);
        assert_eq!(missing, envs(&["rpi5"]));

        // A pass with no environment is not a pass on rpi5.
        rs.insert(run_at(
            "local",
            "2026-11-13T11:30:00Z",
            None,
            &[("TEST-2", TestStatus::Pass)],
        ));
        let (ev, missing) = with_envs(
            evidence_for("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH),
            &required,
        );
        assert_eq!(ev.state, EvidenceState::NotExercised);
        assert_eq!(missing, envs(&["rpi5"]));

        // A skip on rpi5 does not exercise it either.
        rs.insert(run_at(
            "ci-rpi5",
            "2026-11-13T12:00:00Z",
            Some("rpi5"),
            &[("TEST-1", TestStatus::Skip)],
        ));
        let (ev, missing) = with_envs(
            evidence_for("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH),
            &required,
        );
        assert_eq!(ev.state, EvidenceState::NotExercised);
        assert_eq!(missing, envs(&["rpi5"]));

        // A pass on rpi5, through either verifier, completes it.
        rs.insert(run_at(
            "ci-rpi5-2",
            "2026-11-13T13:00:00Z",
            Some("rpi5"),
            &[("TEST-2", TestStatus::Pass)],
        ));
        let (ev, missing) = with_envs(
            evidence_for("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH),
            &required,
        );
        assert_eq!(ev.state, EvidenceState::Passing, "hits: {:?}", ev.hits);
        assert!(missing.is_empty());

        // An environment nobody ran on is still missing.
        let (ev, missing) = with_envs(
            evidence_for("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH),
            &req(&["rpi5", "renode-stm32f4"]),
        );
        assert_eq!(ev.state, EvidenceState::NotExercised);
        assert_eq!(missing, envs(&["renode-stm32f4"]));
        // Failing stays failing, and still names what is missing.
        let mut fail = ResultStore::new();
        fail.insert(run_at(
            "f",
            "2026-11-13T10:00:00Z",
            Some("rpi5"),
            &[("TEST-1", TestStatus::Fail)],
        ));
        let (ev, missing) = with_envs(
            evidence_for("REQ-1", &two_verifiers(), &fail, EVIDENCE_DEPTH),
            &required,
        );
        assert_eq!(ev.state, EvidenceState::Failing);
        assert_eq!(missing, envs(&["macos-arm64", "rpi5"]));
        // No results stays no results; nothing declared changes nothing.
        let (ev, missing) = with_envs(
            evidence_for(
                "REQ-1",
                &two_verifiers(),
                &ResultStore::new(),
                EVIDENCE_DEPTH,
            ),
            &required,
        );
        assert_eq!(ev.state, EvidenceState::NoResults);
        assert_eq!(missing, envs(&["macos-arm64", "rpi5"]));
        let (ev, missing) = with_envs(
            evidence_for("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH),
            &[],
        );
        assert_eq!(ev.state, EvidenceState::Passing);
        assert!(missing.is_empty());
    }

    /// `verify-on` reads a list or one name; a non-text entry is kept as
    /// text so it can never match, rather than being dropped (#1241).
    // rivet: verifies REQ-429
    #[test]
    fn verify_on_reads_a_list_or_one_name_and_fails_closed() {
        let with = |yaml: &str| {
            let mut a = artifact("REQ-1", "requirement", &[]);
            if !yaml.is_empty() {
                a.fields
                    .insert(VERIFY_ON.into(), rivet_yaml::from_str(yaml).unwrap());
            }
            verify_on(&a)
                .into_iter()
                .map(|e| (e.name, e.is_text))
                .collect::<Vec<_>>()
        };
        let t = |n: &str| (n.to_string(), true);
        let raw = |n: &str| (n.to_string(), false);
        assert_eq!(
            with("[macos-arm64, rpi5]"),
            vec![t("macos-arm64"), t("rpi5")]
        );
        assert_eq!(with("rpi5"), vec![t("rpi5")]);
        assert!(with("").is_empty());
        assert!(with("~").is_empty());
        assert_eq!(with("[rpi5, {board: x}]"), vec![t("rpi5"), raw("board: x")]);
        assert_eq!(with("[1]"), vec![raw("1")]);
        assert_eq!(with("true"), vec![raw("true")]);
        assert_eq!(with("['1']"), vec![t("1")]);
    }

    /// A non-text `verify-on` entry matches no environment, even one whose
    /// recorded name is the entry's YAML text: `verify-on: [1]` is not
    /// satisfied by a pass recorded as environment `"1"` (#1241 review).
    // rivet: verifies REQ-429
    #[test]
    fn a_non_text_verify_on_entry_never_matches_its_own_text() {
        let mut rs = ResultStore::new();
        rs.insert(run_at(
            "ci-one",
            "2026-11-13T11:00:00Z",
            Some("1"),
            &[("TEST-1", TestStatus::Pass)],
        ));
        let required = |yaml: &str| {
            let mut a = artifact("REQ-1", "requirement", &[]);
            a.fields
                .insert(VERIFY_ON.into(), rivet_yaml::from_str(yaml).unwrap());
            verify_on(&a)
        };
        let ev = || evidence_for("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH);
        assert_eq!(ev().state, EvidenceState::Passing);

        let (unquoted, missing) = with_envs(ev(), &required("[1]"));
        assert_eq!(unquoted.state, EvidenceState::NotExercised);
        assert_eq!(missing, vec!["1".to_string()]);

        // The same name written as text is matched.
        let (quoted, missing) = with_envs(ev(), &required("['1']"));
        assert_eq!(quoted.state, EvidenceState::Passing);
        assert!(missing.is_empty());
    }

    // rivet: verifies REQ-413
    /// One run that records the same artifact
    /// twice (JUnit: two testcases of class `TEST-1`, the second failing)
    /// must read as failing: a failure outweighs a pass.
    #[test]
    fn a_failure_recorded_after_a_pass_in_the_same_run_is_failing() {
        let mut rs = ResultStore::new();
        rs.insert(run_at(
            "junit",
            "2026-12-01T10:00:00Z",
            Some("enva"),
            &[("TEST-1", TestStatus::Pass), ("TEST-1", TestStatus::Fail)],
        ));
        let ev = evidence_for("REQ-1", &two_verifiers(), &rs, EVIDENCE_DEPTH);
        assert_eq!(ev.state, EvidenceState::Failing, "hits: {:?}", ev.hits);
    }
}
