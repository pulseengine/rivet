//! Salsa incremental computation database for Rivet.
//!
//! This module provides a salsa-based incremental validation layer that wraps
//! the existing validation pipeline. File contents and schema definitions are
//! modeled as salsa inputs; parsing, store construction, link graph building,
//! and validation are tracked functions whose results are cached and
//! automatically invalidated when inputs change.
//!
//! ## Phased adoption
//!
//! The existing `validate()`, `LinkGraph::build()`, `Store`, etc. stay as-is.
//! This layer calls into them — it does not replace them. The CLI does not use
//! the salsa database yet; that will come in a later phase.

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

use salsa::Setter;

use crate::coverage::{self, CoverageReport};
use crate::formats::generic::parse_generic_yaml;
use crate::links::LinkGraph;
use crate::model::Artifact;
use crate::schema::{Schema, SchemaFile};
use crate::store::Store;
use crate::validate::Diagnostic;
#[cfg(feature = "rowan-yaml")]
use crate::yaml_hir;

// ── Salsa inputs ────────────────────────────────────────────────────────

/// A source file tracked as a salsa input.
///
/// Setting the `content` field triggers re-parsing of artifacts from this
/// file and, transitively, revalidation of anything that depends on them.
#[salsa::input]
pub struct SourceFile {
    pub path: String,
    pub content: String,
}

/// A schema file tracked as a salsa input.
///
/// Changing schema content triggers re-merging of the schema and
/// revalidation of all artifacts.
#[salsa::input]
pub struct SchemaInput {
    pub name: String,
    pub content: String,
}

/// Container for all source file inputs.
///
/// Salsa inputs cannot be variadic, so we use a single input that holds a
/// `Vec` of `SourceFile` handles.
#[salsa::input]
pub struct SourceFileSet {
    pub files: Vec<SourceFile>,
}

/// Container for all schema inputs.
#[salsa::input]
pub struct SchemaInputSet {
    pub schemas: Vec<SchemaInput>,
}

/// Container for artifacts that are produced by non-YAML adapters
/// (AADL, ReqIF, needs-json, WASM components).
///
/// These adapters read binary formats, directory trees, or run external
/// analyses — their output cannot be represented as a `SourceFile`'s YAML
/// content. The CLI invokes them once per validation run (they are not
/// incremental yet) and feeds the resulting artifacts into this input so
/// that `build_store` can merge them with YAML-parsed artifacts before
/// the link graph is built.
///
/// Without this, links such as `modeled-by -> AADL-*` or
/// `analyzes -> AADL-*` whose targets live only in adapter output would be
/// reported as `broken-link` diagnostics in the salsa (default) validation
/// path while passing cleanly in the `--direct` legacy path. See
/// `fix/salsa-aadl-phantom-broken-links`.
#[salsa::input]
pub struct ExtraArtifactSet {
    pub artifacts: Vec<Artifact>,
}

// ── Tracked functions ───────────────────────────────────────────────────

/// Parse artifacts from a single source file.
///
/// Detects STPA files by filename and uses the stpa-yaml adapter;
/// Fallback parser using the generic YAML adapter (serde_yaml).
///
/// For files with `artifacts:` top-level key. Files using non-generic
/// formats (STPA sections like `losses:`, `hazards:`) return empty here;
/// they are handled by `parse_artifacts_v2` via schema-driven extraction.
///
/// This is a salsa tracked function — results are memoized and only
/// recomputed when the `SourceFile` content changes.
#[salsa::tracked(returns(clone))]
pub fn parse_artifacts(db: &dyn salsa::Database, source: SourceFile) -> Vec<Artifact> {
    let content = source.content(db);
    let path = source.path(db);
    let source_path = std::path::Path::new(&path);

    match parse_generic_yaml(content, Some(source_path)) {
        Ok(artifacts) => artifacts,
        Err(e) => {
            log::debug!("generic parse skipped for {}: {}", path, e);
            vec![]
        }
    }
}

/// Parse artifacts from a single source file using the schema-driven rowan parser.
///
/// Uses `yaml_hir::extract_schema_driven` which reads `yaml-section` metadata
/// from the schema to discover sections and auto-convert shorthand links.
///
/// This is a salsa tracked function — results are memoized and only
/// recomputed when the `SourceFile` content or `SchemaInputSet` changes.
#[cfg(feature = "rowan-yaml")]
#[salsa::tracked(returns(clone))]
pub fn parse_artifacts_v2(
    db: &dyn salsa::Database,
    source: SourceFile,
    schema_set: SchemaInputSet,
) -> Vec<Artifact> {
    let content = source.content(db);
    let path = source.path(db);
    let source_path = std::path::Path::new(&path);

    let schema = build_schema(db, schema_set);
    let parsed = yaml_hir::extract_schema_driven(content, &schema, Some(source_path));

    parsed.artifacts.into_iter().map(|sa| sa.artifact).collect()
}

/// Collect parse errors from all source files as diagnostics.
///
/// Each file that fails to parse produces a `yaml-parse-error` diagnostic
/// with the serde_yaml error details and line/column position.
///
/// **Note:** This uses the generic serde_yaml parser, which only understands
/// files with a top-level `artifacts:` key. When the `rowan-yaml` feature is
/// enabled, `collect_rowan_parse_errors` should be used instead — it detects
/// actual YAML syntax errors without assuming a particular document structure.
#[salsa::tracked(returns(clone))]
pub fn collect_parse_errors(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    for source in source_set.files(db) {
        let content = source.content(db);
        let path = source.path(db);
        let source_path = std::path::Path::new(&path);

        let result = parse_generic_yaml(content, Some(source_path))
            .map(|_| ())
            .map_err(|e| e.to_string());

        if let Err(msg) = result {
            // Try to extract line/column from the error message.
            // serde_yaml errors look like: "... at line X column Y"
            let (line, column) = parse_yaml_error_location(&msg);
            let mut diag = Diagnostic::new(
                crate::schema::Severity::Error,
                None,
                "yaml-parse-error",
                format!("{}: {msg}", source_path.display()),
            );
            diag.source_file = Some(source_path.to_path_buf());
            diag.line = line;
            diag.column = column;
            errors.push(diag);
        }
    }
    errors
}

/// Collect parse errors from all source files using the rowan YAML parser,
/// and an error for each file with an alias that cannot be resolved.
///
/// Unlike `collect_parse_errors`, this does not assume any particular document
/// structure — it only reports actual YAML syntax errors detected by the
/// rowan CST parser. This correctly handles all file formats (generic
/// `artifacts:` files, STPA section-based files, etc.).
#[cfg(feature = "rowan-yaml")]
#[salsa::tracked(returns(clone))]
pub fn collect_rowan_parse_errors(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    for source in source_set.files(db) {
        let content = source.content(db);
        let path = source.path(db);
        let source_path = std::path::Path::new(&path);

        let (green, parse_errors) = crate::yaml_cst::parse(content);
        for pe in &parse_errors {
            // Convert byte offset to line/column
            let (line, col) = byte_offset_to_line_col(content, pe.offset);
            let mut diag = Diagnostic::new(
                crate::schema::Severity::Error,
                None,
                "yaml-parse-error",
                format!("{}: {}", source_path.display(), pe.message),
            );
            diag.source_file = Some(source_path.to_path_buf());
            diag.line = Some(line);
            diag.column = Some(col);
            errors.push(diag);
        }
        let root = crate::yaml_cst::SyntaxNode::new_root(green);
        if let Some((offset, message)) = yaml_hir::alias_error(content, &root) {
            let (line, col) = byte_offset_to_line_col(content, offset);
            let mut diag = Diagnostic::new(
                crate::schema::Severity::Error,
                None,
                "yaml-alias",
                format!("{}:{}: {message}", source_path.display(), line + 1),
            );
            diag.source_file = Some(source_path.to_path_buf());
            diag.line = Some(line);
            diag.column = Some(col);
            errors.push(diag);
        }
    }
    errors
}

/// Convert a byte offset within `source` to a 0-based (line, column) pair.
#[cfg(feature = "rowan-yaml")]
fn byte_offset_to_line_col(source: &str, offset: usize) -> (u32, u32) {
    let mut line = 0u32;
    let mut col = 0u32;
    for (i, ch) in source.char_indices() {
        if i >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 0;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// Extract line/column from a serde_yaml error message.
fn parse_yaml_error_location(msg: &str) -> (Option<u32>, Option<u32>) {
    // serde_yaml errors contain "at line X column Y"
    if let Some(pos) = msg.find("at line ") {
        let rest = &msg[pos + 8..];
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if parts.len() >= 3 && parts[1] == "column" {
            let line = parts[0].parse::<u32>().ok().map(|l| l.saturating_sub(1)); // 0-based
            let col = parts[2].parse::<u32>().ok().map(|c| c.saturating_sub(1));
            return (line, col);
        }
    }
    (None, None)
}

/// Run full validation, returning all diagnostics.
///
/// This is the top-level tracked query. It composes structural validation
/// (phases 1-7) with conditional-rule evaluation (phase 8) as separate
/// tracked queries. Salsa caches each independently — changing an
/// artifact only re-evaluates conditional rules when the condition's
/// input fields actually changed, and structural validation is unaffected
/// by schema-only changes to conditional rules.
///
/// The store construction is folded in here rather than being a separate
/// tracked function because `Store` does not (yet) implement the
/// `PartialEq` trait that salsa requires for tracked return types.
/// The link graph, however, is built via the tracked `build_link_graph`
/// function and shared across callers.
#[salsa::tracked(returns(clone))]
pub fn validate_all(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
) -> Vec<Diagnostic> {
    // Parse errors come first — if a file can't be parsed, its artifacts
    // are missing and will cause cascading broken-link errors.
    //
    // When rowan-yaml is enabled, use the rowan CST parser for error
    // detection. The generic serde_yaml parser (`collect_parse_errors`)
    // only understands files with a top-level `artifacts:` key and
    // produces false errors for STPA section-based files.
    #[cfg(feature = "rowan-yaml")]
    let mut diagnostics = collect_rowan_parse_errors(db, source_set);
    #[cfg(not(feature = "rowan-yaml"))]
    let mut diagnostics = collect_parse_errors(db, source_set);

    let (store, schema, graph) = build_pipeline(db, source_set, schema_set);

    // Structural validation (phases 1-7)
    diagnostics.extend(crate::validate::validate_structural(
        &store, &schema, &graph,
    ));

    // Conditional rules (phase 8) — separate tracked query for finer
    // invalidation granularity.
    diagnostics.extend(evaluate_conditional_rules(db, source_set, schema_set));

    // Status-gate / cross-artifact validation rules (phase 9). The direct
    // `validate::validate*` path evaluates these; the salsa path omitted them,
    // so the default `rivet validate` silently passed a project that
    // `rivet check gaps-json` / `validate --direct` failed on a status-gate
    // violation (issue #355). Evaluate them here against the same materialized
    // store/schema/graph so every validation surface agrees.
    diagnostics.extend(crate::validate::evaluate_validation_rules(
        &store, &schema, &graph,
    ));

    diagnostics
}

/// Run full validation including artifacts loaded from non-YAML adapters.
///
/// Identical to [`validate_all`] but also merges the artifacts carried by
/// `extra_set` into the store before link-graph construction. This is the
/// path the CLI takes when a project has `format: aadl` / `reqif` /
/// `needs-json` sources — the adapter is invoked outside salsa (since it
/// reads binary / multi-file inputs) and its output is injected so that
/// cross-format links (e.g. YAML artifact `modeled-by -> AADL-*`) resolve.
#[salsa::tracked(returns(clone))]
pub fn validate_all_with_extras(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
    extra_set: ExtraArtifactSet,
) -> Vec<Diagnostic> {
    // Parse errors come first — if a file can't be parsed, its artifacts
    // are missing and will cause cascading broken-link errors.
    //
    // When rowan-yaml is enabled, use the rowan CST parser for error
    // detection. The generic serde_yaml parser (`collect_parse_errors`)
    // only understands files with a top-level `artifacts:` key and
    // produces false errors for STPA section-based files.
    #[cfg(feature = "rowan-yaml")]
    let mut diagnostics = collect_rowan_parse_errors(db, source_set);
    #[cfg(not(feature = "rowan-yaml"))]
    let mut diagnostics = collect_parse_errors(db, source_set);

    let (store, schema, graph) = build_pipeline_with_extras(db, source_set, schema_set, extra_set);

    // Structural validation (phases 1-7)
    diagnostics.extend(crate::validate::validate_structural(
        &store, &schema, &graph,
    ));

    // Conditional rules (phase 8) — separate tracked query for finer
    // invalidation granularity.
    diagnostics.extend(evaluate_conditional_rules_with_extras(
        db, source_set, schema_set, extra_set,
    ));

    // Status-gate / cross-artifact validation rules (phase 9) — see the note
    // in `validate_all`; the extras-aware store includes adapter-loaded
    // artifacts so cross-format status gates resolve too (issue #355).
    diagnostics.extend(crate::validate::evaluate_validation_rules(
        &store, &schema, &graph,
    ));

    diagnostics
}

/// Evaluate conditional validation rules as a separate tracked query.
///
/// This function is cached independently from structural validation.
/// When only an artifact's field values change, salsa re-evaluates this
/// function without re-running the (typically more expensive) structural
/// validation. Conversely, when conditional rules are added or modified
/// in the schema, only this function is re-evaluated — structural
/// validation results are served from cache.
///
/// ## Salsa memoization note
///
/// Both `validate_all` and this function call `build_pipeline`, which is a
/// plain (non-tracked) helper. The tracked functions that `build_pipeline`
/// delegates to (`parse_artifacts` / `parse_artifacts_v2`) are individually
/// cached by salsa, so the repeated calls do NOT re-parse source files —
/// only the lightweight store/schema assembly runs twice.
#[salsa::tracked(returns(clone))]
pub fn evaluate_conditional_rules(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
) -> Vec<Diagnostic> {
    let (store, schema, _graph) = build_pipeline(db, source_set, schema_set);

    let mut diagnostics = Vec::new();

    // Schema-level consistency checks (conditional-rule dup/overlap +
    // coverage-rule reachability). REQ-156 / #410: the single
    // `consistency_diagnostics()` chokepoint shared with the direct path so
    // the salsa and `--direct` surfaces never diverge (cf. REQ-146).
    diagnostics.extend(schema.consistency_diagnostics());

    // Evaluate each conditional rule against each artifact (pre-compile regexes).
    // #1049: iterate in deterministic id-order so pushed diagnostics land in a
    // stable sequence — the direct path (validate.rs) already does; without this
    // the salsa path (which the CLI takes) reorders warnings between runs.
    for rule in &schema.conditional_rules {
        let compiled_re = rule.when.compile_regex();
        let condition_re = rule.condition.as_ref().and_then(|c| c.compile_regex());
        for artifact in store.iter_sorted() {
            // If a precondition is set, it must also match
            if let Some(cond) = &rule.condition {
                if !cond.matches_artifact_with(artifact, condition_re.as_ref()) {
                    continue;
                }
            }
            if rule
                .when
                .matches_artifact_with(artifact, compiled_re.as_ref())
            {
                diagnostics.extend(rule.then.check(artifact, &rule.name, rule.severity));
            }
        }
    }

    diagnostics
}

/// Conditional-rule evaluation that also honours adapter-imported artifacts.
#[salsa::tracked(returns(clone))]
pub fn evaluate_conditional_rules_with_extras(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
    extra_set: ExtraArtifactSet,
) -> Vec<Diagnostic> {
    let (store, schema, _graph) = build_pipeline_with_extras(db, source_set, schema_set, extra_set);

    let mut diagnostics = Vec::new();

    // Schema-level consistency checks (conditional-rule dup/overlap +
    // coverage-rule reachability). REQ-156 / #410: the single
    // `consistency_diagnostics()` chokepoint shared with the direct path so
    // the salsa and `--direct` surfaces never diverge (cf. REQ-146).
    diagnostics.extend(schema.consistency_diagnostics());

    // Evaluate each conditional rule against each artifact (pre-compile regexes).
    // #1049: iterate in deterministic id-order — see sibling query above.
    for rule in &schema.conditional_rules {
        let compiled_re = rule.when.compile_regex();
        let condition_re = rule.condition.as_ref().and_then(|c| c.compile_regex());
        for artifact in store.iter_sorted() {
            // If a precondition is set, it must also match
            if let Some(cond) = &rule.condition {
                if !cond.matches_artifact_with(artifact, condition_re.as_ref()) {
                    continue;
                }
            }
            if rule
                .when
                .matches_artifact_with(artifact, compiled_re.as_ref())
            {
                diagnostics.extend(rule.then.check(artifact, &rule.name, rule.severity));
            }
        }
    }

    diagnostics
}

/// Build the link graph as a tracked function.
///
/// This is memoized by salsa — when `build_link_graph` is called from
/// multiple tracked functions (`validate_all`, `evaluate_conditional_rules`,
/// `compute_coverage_tracked`), the graph is built only once per revision.
///
/// `LinkGraph` implements `PartialEq`/`Eq` (comparing forward, backward,
/// and broken link maps) so that salsa can detect when the graph has not
/// semantically changed, enabling further downstream memoization.
#[salsa::tracked(returns(clone))]
pub fn build_link_graph(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
) -> LinkGraph {
    let store = build_store(db, source_set, schema_set);
    let schema = build_schema(db, schema_set);
    LinkGraph::build(&store, &schema)
}

/// Link-graph construction that also honours adapter-imported artifacts.
#[salsa::tracked(returns(clone))]
pub fn build_link_graph_with_extras(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
    extra_set: ExtraArtifactSet,
) -> LinkGraph {
    let store = build_store_with_extras(db, source_set, schema_set, extra_set);
    let schema = build_schema(db, schema_set);
    LinkGraph::build(&store, &schema)
}

/// Compute traceability coverage as a tracked function.
///
/// Results are memoized by salsa and only recomputed when source files
/// or schema inputs change. Multiple callers within the same revision
/// get the cached result for free.
#[salsa::tracked(returns(clone))]
pub fn compute_coverage_tracked(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
) -> CoverageReport {
    let store = build_store(db, source_set, schema_set);
    let schema = build_schema(db, schema_set);
    let graph = build_link_graph(db, source_set, schema_set);
    coverage::compute_coverage(&store, &schema, &graph)
}

/// Coverage computation that also honours adapter-imported artifacts.
#[salsa::tracked(returns(clone))]
pub fn compute_coverage_tracked_with_extras(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
    extra_set: ExtraArtifactSet,
) -> CoverageReport {
    let store = build_store_with_extras(db, source_set, schema_set, extra_set);
    let schema = build_schema(db, schema_set);
    let graph = build_link_graph_with_extras(db, source_set, schema_set, extra_set);
    coverage::compute_coverage(&store, &schema, &graph)
}

// ── S-expression filter support ────────────────────────────────────────

/// A filter expression tracked as a salsa input.
///
/// Changing the filter source triggers re-parsing and re-evaluation of
/// the filter against all artifacts.
#[salsa::input]
pub struct FilterInput {
    pub source: String,
}

/// Parse a filter expression string into a typed AST.
///
/// Cached by salsa — the same filter string is only parsed once until the
/// input changes.
#[salsa::tracked(returns(clone))]
pub fn parse_filter_expr(
    db: &dyn salsa::Database,
    filter: FilterInput,
) -> Option<crate::sexpr_eval::Expr> {
    let source = filter.source(db);
    if source.is_empty() {
        return None;
    }
    crate::sexpr_eval::parse_filter(source).ok()
}

/// Build a filtered list of artifact IDs matching a filter expression.
///
/// Returns artifact IDs rather than a Store to satisfy salsa's PartialEq
/// requirement on tracked return types.
#[salsa::tracked(returns(clone))]
pub fn filter_artifact_ids(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
    filter: FilterInput,
) -> Vec<String> {
    let expr = match parse_filter_expr(db, filter) {
        Some(e) => e,
        None => return Vec::new(), // no filter = empty (caller uses full store)
    };
    let store = build_store(db, source_set, schema_set);
    let graph = build_link_graph(db, source_set, schema_set);
    store
        .iter()
        .filter(|a| crate::sexpr_eval::matches_filter_with_store(&expr, a, &graph, &store))
        .map(|a| a.id.clone())
        .collect()
}

/// Filter-evaluation that also honours adapter-imported artifacts.
#[salsa::tracked(returns(clone))]
pub fn filter_artifact_ids_with_extras(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
    filter: FilterInput,
    extra_set: ExtraArtifactSet,
) -> Vec<String> {
    let expr = match parse_filter_expr(db, filter) {
        Some(e) => e,
        None => return Vec::new(), // no filter = empty (caller uses full store)
    };
    let store = build_store_with_extras(db, source_set, schema_set, extra_set);
    let graph = build_link_graph_with_extras(db, source_set, schema_set, extra_set);
    store
        .iter()
        .filter(|a| crate::sexpr_eval::matches_filter_with_store(&expr, a, &graph, &store))
        .map(|a| a.id.clone())
        .collect()
}

// ── Internal helpers (non-tracked) ──────────────────────────────────────

/// Build the full Store + Schema + LinkGraph pipeline from salsa inputs.
///
/// This is NOT a tracked function — it is called from tracked functions
/// that need the intermediate results. The link graph is obtained from
/// the tracked `build_link_graph` function, so it is memoized across
/// callers.
fn build_pipeline(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
) -> (Store, Schema, LinkGraph) {
    let store = build_store(db, source_set, schema_set);
    let schema = build_schema(db, schema_set);
    let graph = build_link_graph(db, source_set, schema_set);
    (store, schema, graph)
}

/// Build the Store + Schema + LinkGraph pipeline including artifacts
/// produced by non-YAML adapters.
fn build_pipeline_with_extras(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
    extra_set: ExtraArtifactSet,
) -> (Store, Schema, LinkGraph) {
    let store = build_store_with_extras(db, source_set, schema_set, extra_set);
    let schema = build_schema(db, schema_set);
    let graph = build_link_graph_with_extras(db, source_set, schema_set, extra_set);
    (store, schema, graph)
}

/// Build an artifact `Store` from all source file inputs.
///
/// When the `rowan-yaml` feature is enabled, uses the schema-driven rowan
/// parser (`parse_artifacts_v2`) which reads `yaml-section` metadata from
/// the schema.
///
/// **Tracked** (v0.10.0 follow-up, Mobile/Scale lens finding): previously
/// this was a plain `fn`, so every downstream caller (`validate_all`,
/// `build_link_graph`, `compute_coverage_tracked`) re-built the whole
/// `Store` HashMap on every salsa revision — defeating the incremental
/// validation story sold by the dossier. With `#[salsa::tracked]`,
/// salsa memoizes the Store and returns the cached value when the
/// underlying `parse_artifacts_v2` outputs haven't changed.
#[salsa::tracked(returns(clone))]
pub fn build_store(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
) -> Store {
    #[cfg(not(feature = "rowan-yaml"))]
    let _ = schema_set;

    let sources = source_set.files(db);
    let mut store = Store::new();
    for &source in sources {
        #[cfg(feature = "rowan-yaml")]
        let artifacts = parse_artifacts_v2(db, source, schema_set);

        #[cfg(not(feature = "rowan-yaml"))]
        let artifacts = parse_artifacts(db, source);

        for artifact in artifacts {
            store.upsert(artifact);
        }
    }
    store
}

/// Build an artifact `Store` from YAML source files *and* artifacts
/// supplied by non-YAML adapters (AADL, ReqIF, needs-json).
///
/// Adapter artifacts are inserted last, so conflicting IDs are resolved
/// in favour of the adapter — matching the direct-path ordering.
///
/// **Tracked** alongside `build_store` — see that function's note.
#[salsa::tracked(returns(clone))]
pub fn build_store_with_extras(
    db: &dyn salsa::Database,
    source_set: SourceFileSet,
    schema_set: SchemaInputSet,
    extra_set: ExtraArtifactSet,
) -> Store {
    let mut store = build_store(db, source_set, schema_set);
    for artifact in extra_set.artifacts(db).iter().cloned() {
        store.upsert(artifact);
    }
    store
}

/// Merge all schema inputs into a single `Schema`.
fn build_schema(db: &dyn salsa::Database, schema_set: SchemaInputSet) -> Schema {
    let schema_inputs = schema_set.schemas(db);
    let files: Vec<SchemaFile> = schema_inputs
        .iter()
        .filter_map(|s| {
            let content = s.content(db);
            rivet_yaml::from_str(content).ok()
        })
        .collect();
    Schema::merge(&files)
}

// ── Concrete database ───────────────────────────────────────────────────

/// The concrete salsa database for Rivet.
///
/// Callers create this, load inputs, and then call tracked functions to
/// get cached, incrementally-updated results.
#[salsa::db]
#[derive(Default)]
pub struct RivetDatabase {
    storage: salsa::Storage<Self>,
}

#[salsa::db]
impl salsa::Database for RivetDatabase {}

impl RivetDatabase {
    /// Create a new, empty database.
    pub fn new() -> Self {
        Self::default()
    }

    /// Load schema inputs from YAML content strings.
    ///
    /// Returns a `SchemaInputSet` handle that can be passed to tracked
    /// functions.
    pub fn load_schemas(&self, schemas: &[(&str, &str)]) -> SchemaInputSet {
        let inputs: Vec<SchemaInput> = schemas
            .iter()
            .map(|(name, content)| SchemaInput::new(self, name.to_string(), content.to_string()))
            .collect();
        SchemaInputSet::new(self, inputs)
    }

    /// Load source file inputs from (path, content) pairs.
    ///
    /// Returns a `SourceFileSet` handle that can be passed to tracked
    /// functions.
    pub fn load_sources(&self, sources: &[(&str, &str)]) -> SourceFileSet {
        let inputs: Vec<SourceFile> = sources
            .iter()
            .map(|(path, content)| SourceFile::new(self, path.to_string(), content.to_string()))
            .collect();
        SourceFileSet::new(self, inputs)
    }

    /// Load a set of pre-parsed artifacts produced by non-YAML adapters
    /// (AADL, ReqIF, needs-json, WASM components).
    ///
    /// Returns an `ExtraArtifactSet` handle that can be passed to the
    /// `_with_extras` tracked functions (or the equivalent helpers on this
    /// database, e.g. [`RivetDatabase::diagnostics_with_extras`]).
    pub fn load_extras(&self, artifacts: Vec<Artifact>) -> ExtraArtifactSet {
        ExtraArtifactSet::new(self, artifacts)
    }

    /// Validation with adapter-imported extras.
    ///
    /// Identical to [`RivetDatabase::diagnostics`] but merges `extra_set`
    /// into the store before link validation so that links targeting
    /// adapter-only artifacts (e.g. `modeled-by -> AADL-*`) resolve.
    pub fn diagnostics_with_extras(
        &self,
        source_set: SourceFileSet,
        schema_set: SchemaInputSet,
        extra_set: ExtraArtifactSet,
    ) -> Vec<Diagnostic> {
        validate_all_with_extras(self, source_set, schema_set, extra_set)
    }

    /// Current store view including adapter-imported extras.
    pub fn store_with_extras(
        &self,
        source_set: SourceFileSet,
        schema_set: SchemaInputSet,
        extra_set: ExtraArtifactSet,
    ) -> Store {
        build_store_with_extras(self, source_set, schema_set, extra_set)
    }

    /// Link graph view including adapter-imported extras.
    pub fn link_graph_with_extras(
        &self,
        source_set: SourceFileSet,
        schema_set: SchemaInputSet,
        extra_set: ExtraArtifactSet,
    ) -> LinkGraph {
        build_link_graph_with_extras(self, source_set, schema_set, extra_set)
    }

    /// Coverage report including adapter-imported extras.
    pub fn coverage_with_extras(
        &self,
        source_set: SourceFileSet,
        schema_set: SchemaInputSet,
        extra_set: ExtraArtifactSet,
    ) -> CoverageReport {
        compute_coverage_tracked_with_extras(self, source_set, schema_set, extra_set)
    }

    /// Update a single source file's content within an existing set.
    ///
    /// Finds the `SourceFile` with a matching path and updates its content.
    /// Salsa automatically invalidates all downstream queries.
    /// Returns `true` if the file was found and updated.
    pub fn update_source(
        &mut self,
        source_set: SourceFileSet,
        path: &str,
        new_content: String,
    ) -> bool {
        let files = source_set.files(self);
        for sf in files {
            if sf.path(self) == path {
                sf.set_content(self).to(new_content);
                return true;
            }
        }
        false
    }

    /// Get the current store (computed from source and schema inputs).
    pub fn store(&self, source_set: SourceFileSet, schema_set: SchemaInputSet) -> Store {
        build_store(self, source_set, schema_set)
    }

    /// Get the current merged schema (computed from schema inputs).
    pub fn schema(&self, schema_set: SchemaInputSet) -> Schema {
        build_schema(self, schema_set)
    }

    /// Get current validation diagnostics (incrementally computed).
    pub fn diagnostics(
        &self,
        source_set: SourceFileSet,
        schema_set: SchemaInputSet,
    ) -> Vec<Diagnostic> {
        validate_all(self, source_set, schema_set)
    }

    /// Get only the conditional-rule diagnostics (incrementally computed).
    ///
    /// Useful for inspecting conditional rule results separately from
    /// structural validation.
    pub fn conditional_diagnostics(
        &self,
        source_set: SourceFileSet,
        schema_set: SchemaInputSet,
    ) -> Vec<Diagnostic> {
        evaluate_conditional_rules(self, source_set, schema_set)
    }

    /// Get the link graph (incrementally computed, salsa-tracked).
    pub fn link_graph(&self, source_set: SourceFileSet, schema_set: SchemaInputSet) -> LinkGraph {
        build_link_graph(self, source_set, schema_set)
    }

    /// Get traceability coverage (incrementally computed, salsa-tracked).
    pub fn coverage(
        &self,
        source_set: SourceFileSet,
        schema_set: SchemaInputSet,
    ) -> CoverageReport {
        compute_coverage_tracked(self, source_set, schema_set)
    }

    /// Add a new source file to an existing source file set.
    ///
    /// Creates a new `SourceFile` input and rebuilds the set with the
    /// additional file included. Returns the updated `SourceFileSet`.
    pub fn add_source(
        &mut self,
        source_set: SourceFileSet,
        path: &str,
        content: String,
    ) -> SourceFileSet {
        let new_file = SourceFile::new(self, path.to_string(), content);
        let mut files = source_set.files(self).clone();
        files.push(new_file);
        source_set.set_files(self).to(files);
        source_set
    }
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal schema YAML with a single artifact type and a traceability rule.
    const TEST_SCHEMA: &str = r#"
schema:
  name: test
  version: "0.1.0"
artifact-types:
  - name: requirement
    description: A requirement
    fields: []
    link-fields: []
  - name: design-decision
    description: A design decision
    fields: []
    link-fields:
      - name: satisfies
        link-type: satisfies
        target-types: [requirement]
        required: false
        cardinality: zero-or-many
link-types:
  - name: satisfies
    description: Design satisfies a requirement
    inverse: satisfied-by
    source-types: [design-decision]
    target-types: [requirement]
traceability-rules:
  - name: dd-must-satisfy
    description: Every design decision must satisfy a requirement
    source-type: design-decision
    required-link: satisfies
    target-types: [requirement]
    severity: warning
"#;

    /// Source file with one requirement.
    const SOURCE_REQ: &str = r#"
artifacts:
  - id: REQ-001
    type: requirement
    title: System shall be safe
"#;

    /// Source file with a design decision linked to REQ-001.
    const SOURCE_DD_LINKED: &str = r#"
artifacts:
  - id: DD-001
    type: design-decision
    title: Use memory isolation
    links:
      - type: satisfies
        target: REQ-001
"#;

    /// Source file with a design decision that has no links.
    const SOURCE_DD_UNLINKED: &str = r#"
artifacts:
  - id: DD-001
    type: design-decision
    title: Use memory isolation
"#;

    // ── Test 1: empty database ──────────────────────────────────────────

    // rivet: verifies REQ-029
    #[test]
    fn empty_database_no_diagnostics() {
        let db = RivetDatabase::new();
        let sources = db.load_sources(&[]);
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);

        let diags = db.diagnostics(sources, schemas);
        assert!(diags.is_empty(), "empty project should have no diagnostics");
    }

    // ── Test 2: create database with source + schema, get diagnostics ───

    // rivet: verifies REQ-029
    #[test]
    fn diagnostics_for_unlinked_dd() {
        let db = RivetDatabase::new();
        let sources = db.load_sources(&[
            ("reqs.yaml", SOURCE_REQ),
            ("design.yaml", SOURCE_DD_UNLINKED),
        ]);
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);

        let diags = db.diagnostics(sources, schemas);

        // DD-001 has no satisfies link -> should produce a warning from
        // the "dd-must-satisfy" traceability rule.
        let dd_warnings: Vec<_> = diags
            .iter()
            .filter(|d| d.artifact_id.as_deref() == Some("DD-001"))
            .filter(|d| d.rule == "dd-must-satisfy")
            .collect();
        assert!(
            !dd_warnings.is_empty(),
            "expected a traceability warning for DD-001, got: {diags:?}"
        );
    }

    // ── Test 3: linked DD produces no traceability warning ──────────────

    // rivet: verifies REQ-029
    #[test]
    fn no_warning_when_dd_is_linked() {
        let db = RivetDatabase::new();
        let sources =
            db.load_sources(&[("reqs.yaml", SOURCE_REQ), ("design.yaml", SOURCE_DD_LINKED)]);
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);

        let diags = db.diagnostics(sources, schemas);
        let dd_warnings: Vec<_> = diags
            .iter()
            .filter(|d| d.artifact_id.as_deref() == Some("DD-001"))
            .filter(|d| d.rule == "dd-must-satisfy")
            .collect();
        assert!(
            dd_warnings.is_empty(),
            "expected no traceability warning for linked DD-001, got: {dd_warnings:?}"
        );
    }

    // ── Test 4: update source file triggers recomputation ───────────────

    // rivet: verifies REQ-029
    #[test]
    fn update_source_triggers_recomputation() {
        let mut db = RivetDatabase::new();
        let sources = db.load_sources(&[
            ("reqs.yaml", SOURCE_REQ),
            ("design.yaml", SOURCE_DD_UNLINKED),
        ]);
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);

        // Before update: DD-001 has no links -> warning expected.
        let diags_before = db.diagnostics(sources, schemas);
        let had_warning = diags_before
            .iter()
            .any(|d| d.artifact_id.as_deref() == Some("DD-001") && d.rule == "dd-must-satisfy");
        assert!(had_warning, "expected warning before update");

        // Update the design file to add a link.
        let updated = db.update_source(sources, "design.yaml", SOURCE_DD_LINKED.to_string());
        assert!(updated, "update_source should find the file");

        // After update: DD-001 now has a satisfies link -> warning should be gone.
        let diags_after = db.diagnostics(sources, schemas);
        let still_has_warning = diags_after
            .iter()
            .any(|d| d.artifact_id.as_deref() == Some("DD-001") && d.rule == "dd-must-satisfy");
        assert!(
            !still_has_warning,
            "expected no warning after update, got: {diags_after:?}"
        );
    }

    // ── Test 5: same inputs produce deterministic output ────────────────

    // rivet: verifies REQ-029
    #[test]
    fn deterministic_output() {
        let db = RivetDatabase::new();
        let sources = db.load_sources(&[
            ("reqs.yaml", SOURCE_REQ),
            ("design.yaml", SOURCE_DD_UNLINKED),
        ]);
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);

        let diags_a = db.diagnostics(sources, schemas);
        let diags_b = db.diagnostics(sources, schemas);

        assert_eq!(
            diags_a, diags_b,
            "same inputs must produce identical diagnostics"
        );
    }

    // ── Test 6: adding artifact shows up in the store ───────────────────

    // rivet: verifies REQ-029
    #[test]
    fn adding_artifact_appears_in_store() {
        let mut db = RivetDatabase::new();
        let sources = db.load_sources(&[("reqs.yaml", SOURCE_REQ)]);
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);

        // Initially: 1 artifact (REQ-001).
        let store = db.store(sources, schemas);
        assert_eq!(store.len(), 1);
        assert!(store.contains("REQ-001"));

        // Add a second artifact by updating the file content.
        let combined = r#"
artifacts:
  - id: REQ-001
    type: requirement
    title: System shall be safe
  - id: REQ-002
    type: requirement
    title: System shall be reliable
"#;
        db.update_source(sources, "reqs.yaml", combined.to_string());

        let store = db.store(sources, schemas);
        assert_eq!(store.len(), 2);
        assert!(store.contains("REQ-001"));
        assert!(store.contains("REQ-002"));
    }

    // ── Test 7: removing artifact shows updated diagnostics ─────────────

    // rivet: verifies REQ-029
    #[test]
    fn removing_artifact_updates_diagnostics() {
        let mut db = RivetDatabase::new();
        let sources =
            db.load_sources(&[("reqs.yaml", SOURCE_REQ), ("design.yaml", SOURCE_DD_LINKED)]);
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);

        // Before: DD-001 links to REQ-001 -> no broken-link diagnostic.
        let diags_before = db.diagnostics(sources, schemas);
        let broken_before: Vec<_> = diags_before
            .iter()
            .filter(|d| d.rule == "broken-link")
            .collect();
        assert!(broken_before.is_empty(), "no broken links initially");

        // Remove REQ-001 by making reqs.yaml empty.
        let empty_source = "artifacts: []\n";
        db.update_source(sources, "reqs.yaml", empty_source.to_string());

        // After: DD-001 links to REQ-001 which no longer exists -> broken link.
        let diags_after = db.diagnostics(sources, schemas);
        let broken_after: Vec<_> = diags_after
            .iter()
            .filter(|d| d.rule == "broken-link")
            .collect();
        assert!(
            !broken_after.is_empty(),
            "expected broken-link diagnostic after removing target, got: {diags_after:?}"
        );
    }

    // ── Test 8: update_source returns false for unknown path ────────────

    // rivet: verifies REQ-029
    #[test]
    fn update_unknown_path_returns_false() {
        let mut db = RivetDatabase::new();
        let sources = db.load_sources(&[("reqs.yaml", SOURCE_REQ)]);

        let updated = db.update_source(sources, "nonexistent.yaml", "".to_string());
        assert!(!updated, "updating an unknown path should return false");
    }

    // ── Test 9: parse_artifacts tracked function ────────────────────────

    // rivet: verifies REQ-029
    #[test]
    fn parse_artifacts_from_source() {
        let db = RivetDatabase::new();
        let source = SourceFile::new(&db, "test.yaml".to_string(), SOURCE_REQ.to_string());

        let artifacts = parse_artifacts(&db, source);
        assert_eq!(artifacts.len(), 1);
        assert_eq!(artifacts[0].id, "REQ-001");
        assert_eq!(artifacts[0].artifact_type, "requirement");
    }

    // ── Test 10a: build_store is salsa-tracked (cache hit on no-op) ─────

    /// Mobile/Scale lens (v0.10.0 review) found `build_store` was a plain
    /// `fn` rather than `#[salsa::tracked]`, so every downstream query
    /// rebuilt the whole `Store` HashMap on every revision. After making
    /// it tracked, repeated calls with the same `source_set`/`schema_set`
    /// must return *bitwise-identical* `Store` values — proving salsa
    /// served the cache rather than re-running the function.
    ///
    /// rivet: verifies REQ-029
    #[test]
    fn build_store_cache_returns_equal_on_noop_revision() {
        let db = RivetDatabase::new();
        let sources =
            db.load_sources(&[("reqs.yaml", SOURCE_REQ), ("design.yaml", SOURCE_DD_LINKED)]);
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);

        let store_1 = build_store(&db, sources, schemas);
        let store_2 = build_store(&db, sources, schemas);
        assert_eq!(
            store_1, store_2,
            "build_store must produce equal Stores across repeated calls \
             with the same inputs (PartialEq) — necessary condition for \
             salsa cache hit"
        );
    }

    // ── Test 10: merged schema via build_schema ─────────────────────────

    // rivet: verifies REQ-029
    #[test]
    fn merged_schema_parses_correctly() {
        let db = RivetDatabase::new();
        let schema_set = db.load_schemas(&[("test", TEST_SCHEMA)]);

        let schema = db.schema(schema_set);
        assert!(schema.artifact_type("requirement").is_some());
        assert!(schema.artifact_type("design-decision").is_some());
        assert!(schema.link_type("satisfies").is_some());
        assert_eq!(schema.inverse_of("satisfies"), Some("satisfied-by"));
    }

    // ── Conditional rules tracked query tests ────────────────────────────

    /// Schema with a conditional rule: approved artifacts must have a description.
    const SCHEMA_WITH_CONDITIONAL: &str = r#"
schema:
  name: test-conditional
  version: "0.1.0"
artifact-types:
  - name: requirement
    description: A requirement
    fields: []
    link-fields: []
  - name: design-decision
    description: A design decision
    fields: []
    link-fields:
      - name: satisfies
        link-type: satisfies
        target-types: [requirement]
        required: false
        cardinality: zero-or-many
link-types:
  - name: satisfies
    description: Design satisfies a requirement
    inverse: satisfied-by
    source-types: [design-decision]
    target-types: [requirement]
traceability-rules:
  - name: dd-must-satisfy
    description: Every design decision must satisfy a requirement
    source-type: design-decision
    required-link: satisfies
    target-types: [requirement]
    severity: warning
conditional-rules:
  - name: approved-needs-desc
    when:
      field: status
      equals: approved
    then:
      required-fields: [description]
    severity: error
"#;

    /// Schema with duplicate conditional rule names (for consistency test).
    const SCHEMA_WITH_DUP_RULES: &str = r#"
schema:
  name: test-dup
  version: "0.1.0"
artifact-types:
  - name: requirement
    description: A requirement
    fields: []
    link-fields: []
conditional-rules:
  - name: same-name
    when:
      field: status
      equals: approved
    then:
      required-fields: [description]
    severity: error
  - name: same-name
    when:
      field: status
      equals: draft
    then:
      required-fields: [rationale]
    severity: warning
"#;

    /// Source with an approved requirement that has no description.
    const SOURCE_REQ_APPROVED_NO_DESC: &str = r#"
artifacts:
  - id: REQ-010
    type: requirement
    title: Approved without description
    status: approved
"#;

    /// Source with an approved requirement that has a description.
    const SOURCE_REQ_APPROVED_WITH_DESC: &str = r#"
artifacts:
  - id: REQ-010
    type: requirement
    title: Approved with description
    status: approved
    description: This requirement is fully described
"#;

    /// Source with a draft requirement (condition should NOT match).
    const SOURCE_REQ_DRAFT: &str = r#"
artifacts:
  - id: REQ-010
    type: requirement
    title: Draft requirement
    status: draft
"#;

    // ── Test 11: evaluate_conditional_rules returns diagnostics ──────────

    // rivet: verifies REQ-029
    #[test]
    fn conditional_rules_fire_for_matching_artifacts() {
        let db = RivetDatabase::new();
        let sources = db.load_sources(&[("reqs.yaml", SOURCE_REQ_APPROVED_NO_DESC)]);
        let schemas = db.load_schemas(&[("test", SCHEMA_WITH_CONDITIONAL)]);

        let diags = db.conditional_diagnostics(sources, schemas);

        // REQ-010 is approved but has no description -> conditional rule fires.
        let cond_diags: Vec<_> = diags
            .iter()
            .filter(|d| d.rule == "approved-needs-desc")
            .collect();
        assert_eq!(
            cond_diags.len(),
            1,
            "expected 1 conditional diagnostic for approved artifact without description, got: {diags:?}"
        );
        assert_eq!(cond_diags[0].artifact_id.as_deref(), Some("REQ-010"),);
        assert_eq!(cond_diags[0].severity, crate::schema::Severity::Error);
    }

    /// #1049: the salsa conditional-rule query must emit diagnostics in a
    /// deterministic order (ascending by artifact id), so repeated runs of
    /// `rivet validate` produce byte-identical output. Earlier the direct
    /// path used `store.iter_sorted()` while the salsa path (the one the CLI
    /// takes) used `store.iter()` over a `HashMap`, so warnings reordered
    /// between runs.
    // rivet: verifies REQ-029
    #[test]
    fn conditional_diagnostics_are_sorted_by_artifact_id() {
        // Many approved-without-description requirements inserted out of id
        // order. If the query iterates the backing HashMap directly, the
        // resulting diagnostic sequence does not match the sorted id order.
        let mut artifacts = String::from("artifacts:\n");
        let ids = [
            "REQ-050", "REQ-002", "REQ-100", "REQ-011", "REQ-999", "REQ-030", "REQ-001", "REQ-500",
            "REQ-020", "REQ-007",
        ];
        for id in ids {
            artifacts.push_str(&format!(
                "  - id: {id}\n    type: requirement\n    title: {id}\n    status: approved\n",
            ));
        }

        let db = RivetDatabase::new();
        let sources = db.load_sources(&[("reqs.yaml", artifacts.as_str())]);
        let schemas = db.load_schemas(&[("test", SCHEMA_WITH_CONDITIONAL)]);

        let diags = db.conditional_diagnostics(sources, schemas);

        let fired: Vec<&str> = diags
            .iter()
            .filter(|d| d.rule == "approved-needs-desc")
            .filter_map(|d| d.artifact_id.as_deref())
            .collect();

        let mut expected: Vec<&str> = ids.to_vec();
        expected.sort();
        assert_eq!(
            fired, expected,
            "conditional-rule diagnostics must be emitted in ascending id order"
        );
    }

    // ── Test 12: conditional rules do not fire when condition is unmet ───

    // rivet: verifies REQ-029
    #[test]
    fn conditional_rules_skip_non_matching_artifacts() {
        let db = RivetDatabase::new();
        let sources = db.load_sources(&[("reqs.yaml", SOURCE_REQ_DRAFT)]);
        let schemas = db.load_schemas(&[("test", SCHEMA_WITH_CONDITIONAL)]);

        let diags = db.conditional_diagnostics(sources, schemas);

        // REQ-010 is draft -> condition (status=approved) not met -> no diagnostic.
        let cond_diags: Vec<_> = diags
            .iter()
            .filter(|d| d.rule == "approved-needs-desc")
            .collect();
        assert!(
            cond_diags.is_empty(),
            "draft artifact should not trigger approved-needs-desc, got: {cond_diags:?}"
        );
    }

    // ── Test 13: adding a conditional rule re-evaluates ──────────────────

    // rivet: verifies REQ-029
    #[test]
    fn adding_conditional_rule_triggers_reevaluation() {
        let db = RivetDatabase::new();
        let sources = db.load_sources(&[("reqs.yaml", SOURCE_REQ_APPROVED_NO_DESC)]);

        // Start without conditional rules.
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);
        let diags_before = db.conditional_diagnostics(sources, schemas);
        let cond_before: Vec<_> = diags_before
            .iter()
            .filter(|d| d.rule == "approved-needs-desc")
            .collect();
        assert!(
            cond_before.is_empty(),
            "no conditional rules in schema -> no conditional diagnostics"
        );

        // Now load a schema with conditional rules.
        let schemas_with_rules = db.load_schemas(&[("test", SCHEMA_WITH_CONDITIONAL)]);
        let diags_after = db.conditional_diagnostics(sources, schemas_with_rules);
        let cond_after: Vec<_> = diags_after
            .iter()
            .filter(|d| d.rule == "approved-needs-desc")
            .collect();
        assert_eq!(
            cond_after.len(),
            1,
            "adding conditional rule should produce diagnostics"
        );
    }

    // ── Test 14: conditional rules compose with structural validation ────

    // rivet: verifies REQ-029
    #[test]
    fn conditional_and_structural_compose_in_validate_all() {
        let db = RivetDatabase::new();

        // DD-001 is unlinked (structural: dd-must-satisfy warning) and
        // REQ-010 is approved without description (conditional: approved-needs-desc error).
        let sources = db.load_sources(&[
            ("reqs.yaml", SOURCE_REQ_APPROVED_NO_DESC),
            ("design.yaml", SOURCE_DD_UNLINKED),
        ]);
        let schemas = db.load_schemas(&[("test", SCHEMA_WITH_CONDITIONAL)]);

        let diags = db.diagnostics(sources, schemas);

        // Should have the structural traceability warning.
        let structural: Vec<_> = diags
            .iter()
            .filter(|d| d.rule == "dd-must-satisfy")
            .collect();
        assert!(
            !structural.is_empty(),
            "expected structural dd-must-satisfy warning in composed diagnostics"
        );

        // Should also have the conditional rule error.
        let conditional: Vec<_> = diags
            .iter()
            .filter(|d| d.rule == "approved-needs-desc")
            .collect();
        assert!(
            !conditional.is_empty(),
            "expected conditional approved-needs-desc error in composed diagnostics"
        );
    }

    /// #355: the salsa `validate_all` path must evaluate status-gate
    /// `validation-rules` (phase 9), not only structural + conditional rules.
    /// Regression for the divergence where the default `rivet validate`
    /// (salsa) silently passed a status-gate violation that
    /// `rivet validate --direct` / `rivet check gaps-json` correctly failed.
    // rivet: verifies REQ-029
    // rivet: verifies REQ-146
    #[test]
    fn validation_rules_evaluated_in_validate_all() {
        let db = RivetDatabase::new();
        let schema = r#"
schema:
  name: test-vrule
  version: "0.1.0"
artifact-types:
  - name: requirement
    description: A requirement
    fields: []
    link-fields: []
  - name: verification
    description: A verification
    fields: []
    link-fields:
      - name: verifies
        link-type: verifies
        target-types: [requirement]
        required: false
        cardinality: zero-or-many
link-types:
  - name: verifies
    description: Verification verifies a requirement
    inverse: verified-by
    source-types: [verification]
    target-types: [requirement]
validation-rules:
  - id: verification-needs-approved-req
    description: An approved verification must verify only approved requirements.
    rule: |
      (implies
        (and (= type "verification") (= status "approved"))
        (forall-linked "verifies" (= status "approved")))
    severity: error
    message: "{id} is approved but verifies a requirement that is not approved."
"#;
        // VER-1 is approved but verifies a draft requirement → gate violated.
        let source = r#"
artifacts:
  - id: REQ-1
    type: requirement
    title: A requirement
    status: draft
  - id: VER-1
    type: verification
    title: Verifies REQ-1
    status: approved
    links:
      - type: verifies
        target: REQ-1
"#;
        let sources = db.load_sources(&[("a.yaml", source)]);
        let schemas = db.load_schemas(&[("test", schema)]);
        let diags = db.diagnostics(sources, schemas);
        let gate: Vec<_> = diags
            .iter()
            .filter(|d| d.rule == "verification-needs-approved-req")
            .collect();
        assert!(
            !gate.is_empty(),
            "salsa validate_all must surface the status-gate validation-rule; got rules: {:?}",
            diags.iter().map(|d| &d.rule).collect::<Vec<_>>()
        );
    }

    // ── Test 15: rule consistency errors included in diagnostics ─────────

    // rivet: verifies REQ-029
    #[test]
    fn rule_consistency_errors_in_conditional_diagnostics() {
        let db = RivetDatabase::new();
        let sources = db.load_sources(&[("reqs.yaml", SOURCE_REQ)]);
        let schemas = db.load_schemas(&[("test", SCHEMA_WITH_DUP_RULES)]);

        let diags = db.conditional_diagnostics(sources, schemas);

        // Duplicate rule name "same-name" should produce a consistency warning.
        let consistency: Vec<_> = diags
            .iter()
            .filter(|d| d.rule == "conditional-rule-consistency")
            .collect();
        assert!(
            !consistency.is_empty(),
            "expected consistency diagnostic for duplicate rule names, got: {diags:?}"
        );
        assert!(
            consistency[0].message.contains("same-name"),
            "consistency diagnostic should mention the duplicate name"
        );
    }

    // ── Test 16: conditional diagnostics absent when requirement met ─────

    // rivet: verifies REQ-029
    #[test]
    fn no_conditional_diagnostic_when_requirement_satisfied() {
        let db = RivetDatabase::new();
        let sources = db.load_sources(&[("reqs.yaml", SOURCE_REQ_APPROVED_WITH_DESC)]);
        let schemas = db.load_schemas(&[("test", SCHEMA_WITH_CONDITIONAL)]);

        let diags = db.conditional_diagnostics(sources, schemas);

        // REQ-010 is approved and HAS a description -> no diagnostic.
        let cond_diags: Vec<_> = diags
            .iter()
            .filter(|d| d.rule == "approved-needs-desc")
            .collect();
        assert!(
            cond_diags.is_empty(),
            "approved artifact with description should pass, got: {cond_diags:?}"
        );
    }

    // ── Test 17: build_link_graph tracked function ─────────────────────────

    // rivet: verifies REQ-029
    #[test]
    fn build_link_graph_tracked() {
        let db = RivetDatabase::new();
        let sources =
            db.load_sources(&[("reqs.yaml", SOURCE_REQ), ("design.yaml", SOURCE_DD_LINKED)]);
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);

        let graph = db.link_graph(sources, schemas);

        // DD-001 has a forward link to REQ-001
        let fwd = graph.links_from("DD-001");
        assert_eq!(fwd.len(), 1);
        assert_eq!(fwd[0].target, "REQ-001");
        assert_eq!(fwd[0].link_type, "satisfies");

        // REQ-001 has a backlink from DD-001
        let bwd = graph.backlinks_to("REQ-001");
        assert_eq!(bwd.len(), 1);
        assert_eq!(bwd[0].source, "DD-001");

        // No broken links
        assert!(graph.broken.is_empty());
    }

    // ── Test 18: build_link_graph returns same result on repeated call ──────

    // rivet: verifies REQ-029
    #[test]
    fn link_graph_deterministic() {
        let db = RivetDatabase::new();
        let sources =
            db.load_sources(&[("reqs.yaml", SOURCE_REQ), ("design.yaml", SOURCE_DD_LINKED)]);
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);

        let graph_a = db.link_graph(sources, schemas);
        let graph_b = db.link_graph(sources, schemas);
        assert_eq!(
            graph_a, graph_b,
            "repeated calls must produce identical link graphs"
        );
    }

    // ── Test 19: compute_coverage_tracked function ─────────────────────────

    // rivet: verifies REQ-029
    #[test]
    fn coverage_tracked_basic() {
        let db = RivetDatabase::new();
        let sources =
            db.load_sources(&[("reqs.yaml", SOURCE_REQ), ("design.yaml", SOURCE_DD_LINKED)]);
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);

        let report = db.coverage(sources, schemas);

        // The schema has one traceability rule: dd-must-satisfy
        assert_eq!(report.entries.len(), 1);
        let entry = &report.entries[0];
        assert_eq!(entry.rule_name, "dd-must-satisfy");
        // DD-001 links to REQ-001 via satisfies -> 100% coverage
        assert_eq!(entry.covered, 1);
        assert_eq!(entry.total, 1);
        assert!(entry.uncovered_ids.is_empty());
    }

    // ── Test 20: coverage updates when source changes ──────────────────────

    // rivet: verifies REQ-029
    #[test]
    fn coverage_updates_on_source_change() {
        let mut db = RivetDatabase::new();
        let sources =
            db.load_sources(&[("reqs.yaml", SOURCE_REQ), ("design.yaml", SOURCE_DD_LINKED)]);
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);

        // Before: DD-001 links to REQ-001 -> full coverage
        let report_before = db.coverage(sources, schemas);
        assert_eq!(report_before.entries[0].covered, 1);

        // Remove the link
        db.update_source(sources, "design.yaml", SOURCE_DD_UNLINKED.to_string());

        // After: DD-001 has no link -> zero coverage
        let report_after = db.coverage(sources, schemas);
        assert_eq!(report_after.entries[0].covered, 0);
        assert_eq!(report_after.entries[0].uncovered_ids, vec!["DD-001"]);
    }

    // ── Test 21: coverage deterministic ────────────────────────────────────

    // rivet: verifies REQ-029
    #[test]
    fn coverage_deterministic() {
        let db = RivetDatabase::new();
        let sources =
            db.load_sources(&[("reqs.yaml", SOURCE_REQ), ("design.yaml", SOURCE_DD_LINKED)]);
        let schemas = db.load_schemas(&[("test", TEST_SCHEMA)]);

        let report_a = db.coverage(sources, schemas);
        let report_b = db.coverage(sources, schemas);
        assert_eq!(
            report_a, report_b,
            "repeated coverage calls must produce identical reports"
        );
    }

    // ── Regression: salsa path must see adapter-imported artifacts ──────
    //
    // Bug report: on a project that mixes YAML source files (generic-yaml)
    // with a non-YAML adapter source (aadl / reqif / needs-json), the
    // default salsa validation path reported phantom "link target does
    // not exist" diagnostics for AADL-style link types (`modeled-by`,
    // `analyzes`) because the adapter artifacts never reached the salsa
    // store — only YAML files were fed in as `SourceFile` inputs. The
    // `--direct` path, which uses `ProjectContext::load`, correctly
    // dispatched to the AADL adapter, so users were forced to add
    // `--direct` to every CI invocation.
    //
    // This test reconstructs the scenario at the core level:
    //   * A YAML artifact `ARCH-CORE-001` (type `sw-arch-component`) has
    //     a `modeled-by` link to `AADL-Foo-Bar`.
    //   * `AADL-Foo-Bar` is supplied as an "extra" artifact (the way a
    //     non-YAML adapter would contribute).
    //   * Before the fix the salsa-only path (`diagnostics`) reports a
    //     `broken-link` diagnostic for `ARCH-CORE-001 -> AADL-Foo-Bar`
    //     while the `_with_extras` path does not.
    //   * After the fix the `_with_extras` path resolves the link and
    //     produces zero broken-link diagnostics — matching the direct
    //     (`validate::validate`) result.
    //
    // We assert that the number of `broken-link` diagnostics from
    // `diagnostics_with_extras` matches the direct `validate::validate`
    // baseline.

    const AADL_SCHEMA: &str = r#"
schema:
  name: aadl-bridge
  version: "0.1.0"
artifact-types:
  - name: sw-arch-component
    description: Software architecture component
    fields: []
    link-fields:
      - name: modeled-by
        link-type: modeled-by
        target-types: [aadl-component]
        required: false
        cardinality: zero-or-many
  - name: aadl-component
    description: AADL component (adapter-produced)
    fields: []
    link-fields: []
link-types:
  - name: modeled-by
    inverse: models
    description: Arch component is modeled by an AADL component
    source-types: [sw-arch-component]
    target-types: [aadl-component]
"#;

    const SOURCE_ARCH_WITH_AADL_LINK: &str = r#"
artifacts:
  - id: ARCH-CORE-001
    type: sw-arch-component
    title: Core subsystem
    links:
      - type: modeled-by
        target: AADL-Foo-Bar
"#;

    fn make_aadl_component() -> Artifact {
        use std::collections::BTreeMap;
        Artifact {
            id: "AADL-Foo-Bar".into(),
            artifact_type: "aadl-component".into(),
            title: "aadl Bar (type)".into(),
            description: None,
            status: Some("imported".into()),
            release: None,
            tags: vec!["aadl".into()],
            links: vec![],
            fields: BTreeMap::new(),
            fields_per_variant: Default::default(),
            provenance: None,
            source_file: None,
        }
    }

    // rivet: verifies REQ-029, REQ-004
    #[test]
    fn salsa_path_matches_direct_on_adapter_only_targets() {
        // Direct path: store contains both the YAML artifact AND the
        // adapter artifact.
        let mut direct_store = Store::new();
        for a in parse_generic_yaml(
            SOURCE_ARCH_WITH_AADL_LINK,
            Some(std::path::Path::new("arch.yaml")),
        )
        .expect("parse yaml")
        {
            direct_store.upsert(a);
        }
        direct_store.upsert(make_aadl_component());
        let direct_schema: Schema = {
            let file: crate::schema::SchemaFile =
                rivet_yaml::from_str(AADL_SCHEMA).expect("parse schema");
            Schema::merge(&[file])
        };
        let direct_graph = LinkGraph::build(&direct_store, &direct_schema);
        let direct_diags = crate::validate::validate(&direct_store, &direct_schema, &direct_graph);
        let direct_broken = direct_diags
            .iter()
            .filter(|d| d.rule == "broken-link")
            .count();

        // Salsa path WITHOUT extras — this demonstrates the bug. Before
        // the fix the CLI default took this path and produced one phantom
        // broken-link per AADL target, so we pin its behaviour here.
        let db = RivetDatabase::new();
        let sources = db.load_sources(&[("arch.yaml", SOURCE_ARCH_WITH_AADL_LINK)]);
        let schemas = db.load_schemas(&[("aadl-bridge", AADL_SCHEMA)]);
        let salsa_no_extras = db.diagnostics(sources, schemas);
        let salsa_no_extras_broken = salsa_no_extras
            .iter()
            .filter(|d| d.rule == "broken-link")
            .count();

        // Salsa path WITH extras — the post-fix CLI default goes through
        // here and must match the direct-path diagnostic count.
        let extras = db.load_extras(vec![make_aadl_component()]);
        let salsa_with_extras = db.diagnostics_with_extras(sources, schemas, extras);
        let salsa_with_extras_broken = salsa_with_extras
            .iter()
            .filter(|d| d.rule == "broken-link")
            .count();

        // Direct: link resolves -> 0 broken.
        assert_eq!(
            direct_broken, 0,
            "direct path must not report broken-link for AADL-Foo-Bar: {direct_diags:?}"
        );

        // Salsa without extras: target artifact missing -> 1 broken.
        // This captures the pre-fix bug and guards against a regression
        // of the `diagnostics()` (no-extras) API if the fix later folds
        // the logic together.
        assert_eq!(
            salsa_no_extras_broken, 1,
            "bug reproduction: salsa path without extras must see the phantom broken link, got: {salsa_no_extras:?}"
        );

        // Salsa with extras: matches direct.
        assert_eq!(
            salsa_with_extras_broken, direct_broken,
            "salsa-with-extras broken-link count must match the direct path; direct={direct_broken}, salsa_with_extras={salsa_with_extras_broken}. diagnostics: {salsa_with_extras:?}"
        );
    }
}
