//! Documentation invariant engine.
//!
//! `rivet docs check` runs a set of invariants over `docs/**`, `README.md`,
//! and `CHANGELOG.md` to catch drift between documentation claims and the
//! state of the code/artifacts.  The goal is to make documentation a first-
//! class CI gate: stale claims fail the build the same way lint errors do.
//!
//! ## Invariants (MVP, see docs/design for rationale)
//!
//! 1. **SubcommandReferences** — every `rivet <word>` in prose refers to a
//!    real subcommand (unless the doc is an acknowledged design doc).
//! 2. **EmbedTokenReferences** — every `{{name:...}}` embed token refers to
//!    a registered embed kind.
//! 3. **VersionConsistency** — workspace version matches all ancillary
//!    package manifests (vscode, npm) and every `v0.X.Y` / `version 0.X.Y`
//!    that appears in prose.
//! 4. **ArtifactCounts** — "N <noun>" claims require either an `{{stats:}}`
//!    embed or an `<!-- AUDIT: verified YYYY-MM-DD -->` marker on the line.
//! 5. **SchemaReferences** — `schemas/foo.yaml` references must resolve to
//!    a real file.
//! 6. **SoftGateHonesty** — "runs in CI" / "enforced" claims must not point
//!    to a job with `continue-on-error: true`.
//! 7. **ConfigExampleFreshness** — ```yaml / ```toml fenced blocks must
//!    parse with the corresponding parser.
//! 8. **ArtifactIdValidity** — `REQ-NNN`, `FEAT-NNN`, etc. in prose must
//!    resolve to artifacts in the store (unless the doc is a design doc).
//!
//! A doc may opt out of subcommand/embed/artifact-ID existence checks with
//! an HTML comment near the top:
//!   <!-- rivet-docs-check: design-doc-aspirational-ok -->
//! Such docs are still subject to version consistency, schema refs,
//! soft-gate honesty, and config example freshness.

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
//   * regex_creation_in_loops: version sanity-check regex runs per doc
//     file; pre-existing, intentional (per-file pattern binding).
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
    clippy::print_stderr,
    clippy::regex_creation_in_loops
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::store::Store;

// ────────────────────────────────────────────────────────────────────────
// Types
// ────────────────────────────────────────────────────────────────────────

/// A single violation reported by one invariant against one file/line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Violation {
    /// Path relative to the project root.
    pub file: PathBuf,
    /// 1-based line number where the violation occurs.
    pub line: usize,
    /// Short name of the invariant that fired.
    pub invariant: String,
    /// What the doc claims.
    pub claim: String,
    /// Reality (what the code/artifacts say).
    pub reality: String,
    /// Whether `--fix` can auto-correct this violation.
    pub auto_fixable: bool,
}

/// Result of running all invariants.
#[derive(Debug, Clone, Default)]
pub struct CheckReport {
    pub violations: Vec<Violation>,
    /// Files that were scanned (for diagnostics / --verbose).
    pub scanned_files: Vec<PathBuf>,
}

impl CheckReport {
    pub fn has_violations(&self) -> bool {
        !self.violations.is_empty()
    }

    pub fn by_invariant(&self) -> BTreeMap<String, usize> {
        let mut map: BTreeMap<String, usize> = BTreeMap::new();
        for v in &self.violations {
            *map.entry(v.invariant.clone()).or_insert(0) += 1;
        }
        map
    }
}

/// A single scanned doc file together with pre-parsed metadata.
#[derive(Debug, Clone)]
pub struct DocFile {
    /// Path relative to the project root.
    pub rel_path: PathBuf,
    /// Full raw file content.
    pub content: String,
    /// True when the file opts out of existence-based invariants via the
    /// `design-doc-aspirational-ok` marker.
    pub is_design_doc: bool,
}

impl DocFile {
    pub fn new(rel_path: PathBuf, content: String) -> Self {
        // `plans/` and `design/` are forward-looking; `historical/` is
        // frozen archive (REQ-073/074). All three legitimately reference
        // subcommands / artifact counts / IDs that have since changed,
        // so they opt out of the existence-based invariants.
        let is_design_doc = content.contains("rivet-docs-check: design-doc-aspirational-ok")
            || rel_path.components().any(|c| {
                let s = c.as_os_str();
                s == "plans" || s == "design" || s == "historical"
            });
        Self {
            rel_path,
            content,
            is_design_doc,
        }
    }
}

/// One embedded `rivet docs <topic>` body, presented to the invariants
/// that scan the embedded set (as opposed to markdown files in the
/// workspace). The `slug` is reported as the violation `file` so the
/// user sees `quickstart:47 [EmbeddedVersionLiterals] ...` rather than
/// a synthetic path.
#[derive(Debug, Clone)]
pub struct EmbeddedTopic {
    /// Topic slug (e.g. `quickstart`, `mcp`, `schema/dev`).
    pub slug: String,
    /// Full topic body as printed by `rivet docs <slug>`.
    pub body: String,
}

/// Context passed to every invariant.
pub struct DocCheckContext<'a> {
    /// Project root (absolute).
    pub project_root: &'a Path,
    /// All doc files under consideration.
    pub docs: &'a [DocFile],
    /// Known subcommands (from the CLI).  Including top-level names only.
    pub known_subcommands: &'a BTreeSet<String>,
    /// Known embed kinds (e.g., "stats", "coverage", "artifact", "links",
    /// "table", "matrix", "diagnostics").
    pub known_embeds: &'a BTreeSet<String>,
    /// Workspace version string (e.g., "0.4.0").
    pub workspace_version: &'a str,
    /// Store of artifacts, if loaded.  Invariants that need it will skip
    /// themselves when this is `None`.
    pub store: Option<&'a Store>,
    /// Contents of `.github/workflows/ci.yml` if present.
    pub ci_yaml: Option<&'a str>,
    /// External-namespace prefixes (e.g. "GNV", "JIRA") that exempt
    /// matching IDs from the ArtifactIdValidity invariant. Sourced from
    /// `rivet.yaml: docs-check.external-namespaces`.
    pub external_namespaces: &'a [String],
    /// Pre-compiled regex patterns from `docs-check.ignore-patterns`.
    /// Any ID match that satisfies one of these is skipped.
    pub ignore_patterns: &'a [regex::Regex],
    /// Embedded `rivet docs <topic>` bodies — drives the
    /// `Embedded*` invariant family. Empty when the caller does not
    /// provide them (e.g. external embedders of the engine).
    pub embedded_topics: &'a [EmbeddedTopic],
    /// Map from subcommand path (slash-separated, e.g. `schema/show`)
    /// to the long-flag set declared for it in clap (e.g. `--format`,
    /// `--type`). Drives [`EmbeddedFlagReferences`]; empty disables it.
    pub subcommand_flags: &'a BTreeMap<String, BTreeSet<String>>,
    /// Versions in [`EmbeddedVersionLiterals`] that are intentionally
    /// pinned (e.g. CHANGELOG sections, third-party crate version
    /// pins, MCP protocol revisions). Matches against the literal as
    /// captured (with or without leading `v`).
    pub allowed_version_literals: &'a BTreeSet<String>,
}

/// One invariant.
pub trait DocInvariant {
    fn name(&self) -> &'static str;
    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation>;
}

// ────────────────────────────────────────────────────────────────────────
// Scanning
// ────────────────────────────────────────────────────────────────────────

/// One docs-root entry to scan, plus an optional allowlist of glob
/// patterns whose matching files are silently skipped (no warning, no
/// link-graph participation).
///
/// Constructed from the project's `rivet.yaml` `docs:` list — see
/// [`crate::model::DocsEntry`] for the surface forms and the glob dialect.
#[derive(Debug, Clone, Default)]
pub struct DocScanRoot {
    /// Filesystem path of the docs root (absolute or relative to the
    /// project root).
    pub path: PathBuf,
    /// Glob patterns matched against the path *relative to `path`*.
    pub exclude: Vec<String>,
}

impl DocScanRoot {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            exclude: Vec::new(),
        }
    }

    pub fn with_exclude(path: impl Into<PathBuf>, exclude: Vec<String>) -> Self {
        Self {
            path: path.into(),
            exclude,
        }
    }
}

/// Aggregate counts of files that the doc-check scanner declined or
/// silently allowlisted, broken out per docs root. Surfaced by `rivet
/// docs check` and `rivet validate` so the user can see what's hidden.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanSummary {
    pub roots: Vec<RootSummary>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RootSummary {
    /// The docs root that was walked (path component of the entry).
    pub path: PathBuf,
    /// Files included in the scan (had no exclude match).
    pub included: usize,
    /// Files matched by an `exclude:` glob — silent allowlist hits.
    pub excluded: usize,
}

/// Collect candidate doc files: `README.md`, `CHANGELOG.md`, `AGENTS.md`,
/// `CLAUDE.md` at the project root, every `*.md` under `docs/`, and every
/// `*.md` under the `extra_dirs` passed by the caller (typically the
/// project's `rivet.yaml` `docs:` list — e.g. `rivet/docs`, `crates/*/docs`).
/// Paths in `extra_dirs` may be absolute or relative to `project_root`.
///
/// De-dupes by relative path so overlapping roots don't add a doc twice.
///
/// Convenience wrapper around [`collect_docs_with_summary`] for callers
/// that don't care about the per-root counts.
pub fn collect_docs(project_root: &Path, extra_dirs: &[PathBuf]) -> std::io::Result<Vec<DocFile>> {
    let roots: Vec<DocScanRoot> = extra_dirs.iter().cloned().map(DocScanRoot::new).collect();
    let (docs, _) = collect_docs_with_summary(project_root, &roots)?;
    Ok(docs)
}

/// Collect candidate doc files honouring per-root allowlists, returning
/// the `DocFile`s plus a per-root [`ScanSummary`].
///
/// Each [`DocScanRoot`] supplies an `exclude` list of glob patterns that
/// are matched against the file path *relative to the root* using the
/// dialect documented on [`crate::model::DocsEntry`]. Excluded files are
/// dropped silently (no warning); included files are returned for the
/// invariant engine to evaluate.
pub fn collect_docs_with_summary(
    project_root: &Path,
    roots: &[DocScanRoot],
) -> std::io::Result<(Vec<DocFile>, ScanSummary)> {
    let mut out = Vec::new();
    let mut summary = ScanSummary::default();

    for top in ["README.md", "CHANGELOG.md", "AGENTS.md", "CLAUDE.md"] {
        let p = project_root.join(top);
        if p.is_file() {
            let content = std::fs::read_to_string(&p)?;
            out.push(DocFile::new(PathBuf::from(top), content));
        }
    }

    let mut walked: std::collections::BTreeSet<PathBuf> = std::collections::BTreeSet::new();

    let walk_root = |root: &DocScanRoot,
                     walked: &mut std::collections::BTreeSet<PathBuf>,
                     out: &mut Vec<DocFile>|
     -> std::io::Result<RootSummary> {
        let dir = if root.path.is_absolute() {
            root.path.clone()
        } else {
            project_root.join(&root.path)
        };
        let mut rs = RootSummary {
            path: root.path.clone(),
            ..Default::default()
        };
        if !dir.is_dir() {
            return Ok(rs);
        }
        let canonical = dir.canonicalize().unwrap_or_else(|_| dir.clone());
        if !walked.insert(canonical) {
            return Ok(rs);
        }
        let compiled: Vec<regex::Regex> = root
            .exclude
            .iter()
            .filter_map(|pat| match crate::document::glob_to_regex(pat) {
                Ok(re) => Some(re),
                Err(e) => {
                    eprintln!(
                        "warning: invalid docs exclude pattern {pat:?} on {}: {e}",
                        root.path.display(),
                    );
                    None
                }
            })
            .collect();
        walk_md(&dir, project_root, &dir, &compiled, out, &mut rs)?;
        Ok(rs)
    };

    // Implicit `docs/` root (with no exclude list).
    let default_root = DocScanRoot::new("docs");
    let rs = walk_root(&default_root, &mut walked, &mut out)?;
    if rs.included + rs.excluded > 0 {
        summary.roots.push(rs);
    }

    for root in roots {
        let rs = walk_root(root, &mut walked, &mut out)?;
        if rs.included + rs.excluded > 0 {
            summary.roots.push(rs);
        }
    }

    // Final de-dupe by rel_path in case a doc was reachable via both the
    // default `docs/` and a configured extra that points at the same tree.
    out.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    out.dedup_by(|a, b| a.rel_path == b.rel_path);

    Ok((out, summary))
}

fn walk_md(
    dir: &Path,
    project_root: &Path,
    root_base: &Path,
    exclude: &[regex::Regex],
    out: &mut Vec<DocFile>,
    rs: &mut RootSummary,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            walk_md(&path, project_root, root_base, exclude, out, rs)?;
        } else if path.extension().is_some_and(|e| e == "md") {
            // Match the path *relative to the root* against the
            // exclude globs — that's the contract the user wires up
            // in rivet.yaml.
            let rel_to_root = path
                .strip_prefix(root_base)
                .unwrap_or(&path)
                .to_string_lossy()
                .to_string();
            if exclude.iter().any(|re| re.is_match(&rel_to_root)) {
                rs.excluded += 1;
                continue;
            }
            let content = std::fs::read_to_string(&path)?;
            let rel = path
                .strip_prefix(project_root)
                .unwrap_or(&path)
                .to_path_buf();
            out.push(DocFile::new(rel, content));
            rs.included += 1;
        }
    }
    Ok(())
}

// ────────────────────────────────────────────────────────────────────────
// Engine
// ────────────────────────────────────────────────────────────────────────

/// Run every provided invariant against `ctx` and return the merged report.
pub fn run_all(ctx: &DocCheckContext<'_>, invariants: &[Box<dyn DocInvariant>]) -> CheckReport {
    let mut violations = Vec::new();
    for inv in invariants {
        let mut v = inv.check(ctx);
        violations.append(&mut v);
    }
    violations.sort();
    CheckReport {
        violations,
        scanned_files: ctx.docs.iter().map(|d| d.rel_path.clone()).collect(),
    }
}

/// The default invariant set.
pub fn default_invariants() -> Vec<Box<dyn DocInvariant>> {
    vec![
        Box::new(SubcommandReferences),
        Box::new(EmbedTokenReferences),
        Box::new(VersionConsistency),
        Box::new(ArtifactCounts),
        Box::new(SchemaReferences),
        Box::new(SoftGateHonesty),
        Box::new(ConfigExampleFreshness),
        Box::new(ArtifactIdValidity),
        Box::new(MigrationConflict),
        Box::new(EmbeddedVersionLiterals),
        Box::new(EmbeddedFlagReferences),
        Box::new(EmbeddedTodoMarkers),
        Box::new(ChangelogStructure),
    ]
}

// ────────────────────────────────────────────────────────────────────────
// Line helpers
// ────────────────────────────────────────────────────────────────────────

/// Compute the 1-based line number for a byte offset in `content`.
fn line_for_offset(content: &str, offset: usize) -> usize {
    let mut line = 1usize;
    for (i, ch) in content.char_indices() {
        if i >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
        }
    }
    line
}

/// Return the line (without newline) that contains `offset`.
fn line_text(content: &str, offset: usize) -> String {
    let start = content[..offset.min(content.len())]
        .rfind('\n')
        .map(|i| i + 1)
        .unwrap_or(0);
    let end = content[offset.min(content.len())..]
        .find('\n')
        .map(|i| offset + i)
        .unwrap_or(content.len());
    content[start..end].to_string()
}

/// Iterate code-fenced regions `(start, end)` in a markdown document,
/// where `start..end` covers only the *content* between the fences
/// (exclusive of the fence lines themselves).  Returns the info string
/// (e.g., "yaml", "toml", "rust") for each block.
fn iter_code_blocks(content: &str) -> Vec<(String, usize, usize)> {
    let mut out = Vec::new();
    let mut in_block = false;
    let mut fence: Option<(String, usize)> = None; // (info, start_offset)
    let mut offset = 0usize;
    for line in content.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            if !in_block {
                let info = trimmed
                    .trim_start_matches('`')
                    .trim_end_matches('\n')
                    .trim()
                    .to_string();
                // content of the block begins after this line
                fence = Some((info, offset + line.len()));
                in_block = true;
            } else {
                if let Some((info, start)) = fence.take() {
                    out.push((info, start, offset));
                }
                in_block = false;
            }
        }
        offset += line.len();
    }
    out
}

/// True if `offset` lies inside any code-fenced block.
fn inside_code_block(blocks: &[(String, usize, usize)], offset: usize) -> bool {
    blocks.iter().any(|(_, s, e)| offset >= *s && offset < *e)
}

// ────────────────────────────────────────────────────────────────────────
// Invariant: SubcommandReferences
// ────────────────────────────────────────────────────────────────────────

pub struct SubcommandReferences;

impl DocInvariant for SubcommandReferences {
    fn name(&self) -> &'static str {
        "SubcommandReferences"
    }

    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation> {
        let mut out = Vec::new();
        // Match literal `rivet <word>` where <word> is lowercase letters/dashes.
        // Require the match to be in a "code" context (inline backticks OR
        // leading `$` shell prompt OR preceded by `|` in a table) — plain
        // prose like "rivet never touches …" is a false positive otherwise.
        let re = regex::Regex::new(r"\brivet[ \t]+([a-z][a-z0-9\-]*)").unwrap();

        for doc in ctx.docs {
            if doc.is_design_doc {
                continue;
            }
            let blocks = iter_code_blocks(&doc.content);
            for cap in re.captures_iter(&doc.content) {
                let m = cap.get(0).unwrap();
                let offset = m.start();
                // Skip matches inside fenced code blocks — those are literal
                // examples, we verify them via ConfigExampleFreshness and
                // through the code blocks themselves (tests).
                if inside_code_block(&blocks, offset) {
                    continue;
                }
                // Require "code-flavored" context to avoid matching English
                // prose ("rivet models itself", "rivet never touches X").
                if !is_code_context(&doc.content, offset) {
                    continue;
                }
                let word = cap.get(1).unwrap().as_str();
                if ctx.known_subcommands.contains(word) {
                    continue;
                }
                let line = line_for_offset(&doc.content, offset);
                out.push(Violation {
                    file: doc.rel_path.clone(),
                    line,
                    invariant: self.name().to_string(),
                    claim: format!("rivet {word}"),
                    reality: format!(
                        "no such subcommand; known: {}",
                        ctx.known_subcommands
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    auto_fixable: false,
                });
            }
        }
        out
    }
}

/// Heuristic: consider the match "code-flavored" if it is preceded, on the
/// same line, by an unclosed backtick OR a `$ ` shell prompt.
fn is_code_context(content: &str, offset: usize) -> bool {
    let line_start = content[..offset.min(content.len())]
        .rfind('\n')
        .map(|i| i + 1)
        .unwrap_or(0);
    let prefix = &content[line_start..offset];
    // Count unescaped backticks before the match on this line.  Odd count
    // means we're inside an inline-code span.
    let tick_count = prefix.chars().filter(|c| *c == '`').count();
    if tick_count % 2 == 1 {
        return true;
    }
    // Shell prompt at line start.
    if prefix.trim_start().starts_with("$ ") {
        return true;
    }
    false
}

// ────────────────────────────────────────────────────────────────────────
// Invariant: EmbedTokenReferences
// ────────────────────────────────────────────────────────────────────────

pub struct EmbedTokenReferences;

impl DocInvariant for EmbedTokenReferences {
    fn name(&self) -> &'static str {
        "EmbedTokenReferences"
    }

    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation> {
        let mut out = Vec::new();
        // Match `{{name:...}}` or `{{name}}` — require a leading non-alnum
        // so we don't match tera-style `{{ foo }}` with whitespace.
        // We allow both forms but require the name portion to have no space.
        let re = regex::Regex::new(r"\{\{\s*([A-Za-z][A-Za-z0-9_]*)\s*[:}\s]").unwrap();

        for doc in ctx.docs {
            if doc.is_design_doc {
                continue;
            }
            let blocks = iter_code_blocks(&doc.content);
            for cap in re.captures_iter(&doc.content) {
                let m = cap.get(0).unwrap();
                let offset = m.start();
                if inside_code_block(&blocks, offset) {
                    continue;
                }
                let name = cap.get(1).unwrap().as_str();
                // Tera-style shortcode calls (e.g. `rivet_artifact(...)`)
                // are not rivet embeds — skip anything with snake_case.
                if name.contains('_') {
                    continue;
                }
                if ctx.known_embeds.contains(name) {
                    continue;
                }
                let line = line_for_offset(&doc.content, offset);
                out.push(Violation {
                    file: doc.rel_path.clone(),
                    line,
                    invariant: self.name().to_string(),
                    claim: format!("{{{{{name}:…}}}}"),
                    reality: format!(
                        "unknown embed; known: {}",
                        ctx.known_embeds
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    auto_fixable: false,
                });
            }
        }
        out
    }
}

// ────────────────────────────────────────────────────────────────────────
// Invariant: VersionConsistency
// ────────────────────────────────────────────────────────────────────────

pub struct VersionConsistency;

impl DocInvariant for VersionConsistency {
    fn name(&self) -> &'static str {
        "VersionConsistency"
    }

    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation> {
        let mut out = Vec::new();
        let expected = ctx.workspace_version;

        // (a) Check ancillary package manifests.
        for (rel, pattern, label) in [
            (
                "vscode-rivet/package.json",
                r#""version"\s*:\s*"([0-9]+\.[0-9]+\.[0-9]+)""#,
                "vscode-rivet package.json",
            ),
            (
                "package.json",
                r#""version"\s*:\s*"([0-9]+\.[0-9]+\.[0-9]+)""#,
                "npm package.json",
            ),
        ] {
            let path = ctx.project_root.join(rel);
            if !path.is_file() {
                continue;
            }
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            let re = regex::Regex::new(pattern).unwrap();
            if let Some(cap) = re.captures(&content) {
                let found = cap.get(1).unwrap().as_str();
                if found != expected {
                    let offset = cap.get(0).unwrap().start();
                    let line = line_for_offset(&content, offset);
                    out.push(Violation {
                        file: PathBuf::from(rel),
                        line,
                        invariant: self.name().to_string(),
                        claim: format!("{label} version {found}"),
                        reality: format!("workspace version is {expected}"),
                        auto_fixable: true,
                    });
                }
            }
        }

        // (b) Check prose `v0.X.Y` and `version 0.X.Y` mentions.
        // Only flag mentions that deviate from workspace by minor/patch —
        // historical mentions (e.g. older CHANGELOG sections) are OK
        // provided they are older than the current workspace version.
        //
        // Heuristic: if a doc mentions a version strictly *greater* than
        // the workspace version, that's drift worth flagging.
        let re = regex::Regex::new(r"\bv?(\d+)\.(\d+)\.(\d+)\b").unwrap();
        let expected_parts: Vec<u32> = expected.split('.').filter_map(|s| s.parse().ok()).collect();
        if expected_parts.len() == 3 {
            for doc in ctx.docs {
                // Design / roadmap docs legitimately reference planned
                // future versions ("v0.5.0 will add X").
                if doc.is_design_doc {
                    continue;
                }
                let blocks = iter_code_blocks(&doc.content);
                for cap in re.captures_iter(&doc.content) {
                    let m = cap.get(0).unwrap();
                    if inside_code_block(&blocks, m.start()) {
                        continue;
                    }
                    // Skip mentions inside inline `backticks` (often version
                    // pins for third-party deps, not the rivet release).
                    if is_code_context(&doc.content, m.start()) {
                        continue;
                    }
                    let maj: u32 = cap.get(1).unwrap().as_str().parse().unwrap_or(0);
                    let min: u32 = cap.get(2).unwrap().as_str().parse().unwrap_or(0);
                    let pat: u32 = cap.get(3).unwrap().as_str().parse().unwrap_or(0);
                    // Only treat as a rivet-version reference when preceded
                    // by 'v' OR when the surrounding text mentions "version"
                    // within 32 chars.  This filters out things like dates
                    // and unrelated semver (e.g. dependency numbers).
                    let raw = m.as_str();
                    let is_v_prefixed = raw.starts_with('v');
                    // Walk backwards to a char boundary to avoid panicking
                    // when the 32-byte window lands inside a multibyte
                    // character (e.g. an em-dash in a heading).
                    let mut ctx_start = m.start().saturating_sub(32);
                    while ctx_start > 0 && !doc.content.is_char_boundary(ctx_start) {
                        ctx_start -= 1;
                    }
                    let window = &doc.content[ctx_start..m.end()];
                    let is_version_context = window.to_ascii_lowercase().contains("version");
                    if !(is_v_prefixed || is_version_context) {
                        continue;
                    }
                    let cmp = (maj, min, pat).cmp(&(
                        expected_parts[0],
                        expected_parts[1],
                        expected_parts[2],
                    ));
                    if cmp == std::cmp::Ordering::Greater {
                        let line = line_for_offset(&doc.content, m.start());
                        out.push(Violation {
                            file: doc.rel_path.clone(),
                            line,
                            invariant: self.name().to_string(),
                            claim: format!("mentions {raw}"),
                            reality: format!("workspace version is {expected}"),
                            auto_fixable: false,
                        });
                    }
                }
            }
        }

        out
    }
}

// ────────────────────────────────────────────────────────────────────────
// Invariant: ArtifactCounts
// ────────────────────────────────────────────────────────────────────────

pub struct ArtifactCounts;

impl DocInvariant for ArtifactCounts {
    fn name(&self) -> &'static str {
        "ArtifactCounts"
    }

    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation> {
        let mut out = Vec::new();
        // Match "N <noun>" where N is 2+ digits and the noun is something
        // countable tied to rivet state.  We only flag a closed-set list of
        // nouns so we don't falsely trigger on benign numbers.
        //
        // The claim must be accompanied either by an `{{stats…}}` embed
        // somewhere on the same line, or by an `<!-- AUDIT: verified ... -->`
        // marker somewhere in the same paragraph.
        let labels = [
            "requirements",
            "features",
            "artifacts",
            "UCAs",
            "hazards",
            "losses",
            "constraints",
            "scenarios",
            "tests",
            "Kani harnesses",
            "design decisions",
        ];
        let alternation = labels
            .iter()
            .map(|l| regex::escape(l))
            .collect::<Vec<_>>()
            .join("|");
        let re = regex::Regex::new(&format!(r"\b(\d{{2,}})\s+({alternation})\b")).unwrap();

        for doc in ctx.docs {
            if doc.is_design_doc {
                continue;
            }
            // File-level AUDIT marker: if the doc declares itself audited
            // as a whole via `<!-- AUDIT-FILE: verified YYYY-MM-DD -->`,
            // skip count checks entirely.  This is the right knob for
            // CHANGELOGs and retroactive tables where every number is a
            // historical snapshot.
            if doc.content.contains("AUDIT-FILE:") {
                continue;
            }
            let blocks = iter_code_blocks(&doc.content);
            for cap in re.captures_iter(&doc.content) {
                let m = cap.get(0).unwrap();
                if inside_code_block(&blocks, m.start()) {
                    continue;
                }
                let line_str = line_text(&doc.content, m.start());
                if line_str.contains("{{stats") || line_str.contains("{{coverage") {
                    continue;
                }
                // Look for an AUDIT marker within 3 lines before or after.
                let lineno = line_for_offset(&doc.content, m.start());
                let lines: Vec<&str> = doc.content.lines().collect();
                let lo = lineno.saturating_sub(3);
                let hi = (lineno + 3).min(lines.len());
                let window = lines.get(lo..hi).map(|s| s.join("\n")).unwrap_or_default();
                if window.contains("AUDIT:") {
                    continue;
                }
                out.push(Violation {
                    file: doc.rel_path.clone(),
                    line: lineno,
                    invariant: self.name().to_string(),
                    claim: m.as_str().to_string(),
                    reality: "numeric claim has no {{stats}} embed or AUDIT marker".to_string(),
                    auto_fixable: false,
                });
            }
        }
        out
    }
}

// ────────────────────────────────────────────────────────────────────────
// Invariant: SchemaReferences
// ────────────────────────────────────────────────────────────────────────

pub struct SchemaReferences;

impl DocInvariant for SchemaReferences {
    fn name(&self) -> &'static str {
        "SchemaReferences"
    }

    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation> {
        let mut out = Vec::new();
        let re = regex::Regex::new(r"\bschemas/([A-Za-z0-9_\-]+\.yaml)\b").unwrap();
        for doc in ctx.docs {
            for cap in re.captures_iter(&doc.content) {
                let rel = format!("schemas/{}", cap.get(1).unwrap().as_str());
                let abs = ctx.project_root.join(&rel);
                if abs.is_file() {
                    continue;
                }
                let line = line_for_offset(&doc.content, cap.get(0).unwrap().start());
                out.push(Violation {
                    file: doc.rel_path.clone(),
                    line,
                    invariant: self.name().to_string(),
                    claim: rel.clone(),
                    reality: "file not found".to_string(),
                    auto_fixable: false,
                });
            }
        }
        out
    }
}

// ────────────────────────────────────────────────────────────────────────
// Invariant: SoftGateHonesty
// ────────────────────────────────────────────────────────────────────────

pub struct SoftGateHonesty;

impl DocInvariant for SoftGateHonesty {
    fn name(&self) -> &'static str {
        "SoftGateHonesty"
    }

    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation> {
        let mut out = Vec::new();
        let Some(ci) = ctx.ci_yaml else {
            return out;
        };
        // Identify jobs that are marked continue-on-error.
        // Very light YAML reading — just find `^  <name>:` followed within
        // the next ~15 lines by `continue-on-error: true`.
        let soft_jobs = parse_soft_jobs(ci);
        if soft_jobs.is_empty() {
            return out;
        }

        // For each doc, look for claims "<name> <verb> in CI" or
        // "<name> enforced" where <name> matches a soft-gated job.
        for doc in ctx.docs {
            if doc.is_design_doc {
                continue;
            }
            let content = &doc.content;
            let lowered = content.to_ascii_lowercase();
            for job in &soft_jobs {
                let job_l = job.to_ascii_lowercase();
                // Patterns: "<job> wired into CI", "<job> enforced",
                // "<job> runs in CI", "<job> job enabled", "<job> gate",
                // "<job> required".
                let patterns = [
                    format!("{job_l} wired into ci"),
                    format!("{job_l} enforced"),
                    format!("{job_l} runs in ci"),
                    format!("{job_l} required"),
                ];
                for pat in &patterns {
                    let mut start = 0usize;
                    while let Some(rel) = lowered[start..].find(pat) {
                        let abs = start + rel;
                        let line = line_for_offset(content, abs);
                        out.push(Violation {
                            file: doc.rel_path.clone(),
                            line,
                            invariant: self.name().to_string(),
                            claim: format!("{pat} (prose claim)"),
                            reality: format!(
                                "{job} job has continue-on-error: true in .github/workflows/ci.yml"
                            ),
                            auto_fixable: false,
                        });
                        start = abs + pat.len();
                    }
                }
            }
        }
        out
    }
}

/// Parse `.github/workflows/ci.yml` and return the set of job names that
/// carry `continue-on-error: true` at the job level.
fn parse_soft_jobs(ci: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let lines: Vec<&str> = ci.lines().collect();
    let mut current_job: Option<(String, usize)> = None; // (name, indent)
    for (i, line) in lines.iter().enumerate() {
        // Top-level jobs are indented exactly two spaces, followed by the
        // job name and a colon with no value.
        let trimmed = line.trim_end();
        if let Some(rest) = trimmed.strip_prefix("  ") {
            if !rest.starts_with(' ') && rest.ends_with(':') {
                let name = rest.trim_end_matches(':').trim().to_string();
                if !name.is_empty() && !name.starts_with('#') {
                    current_job = Some((name, i));
                    continue;
                }
            }
        }
        if let Some((ref name, start_line)) = current_job {
            if trimmed.contains("continue-on-error: true")
                // The `continue-on-error` must be at step-level (6 spaces)
                // or job-level (4 spaces).  We only care about the job-level
                // one; step-level is OK.
                && line.starts_with("    ") && !line.starts_with("      ")
                && i.saturating_sub(start_line) < 40
            {
                out.insert(name.clone());
            }
        }
    }
    out
}

// ────────────────────────────────────────────────────────────────────────
// Invariant: ConfigExampleFreshness
// ────────────────────────────────────────────────────────────────────────

pub struct ConfigExampleFreshness;

impl DocInvariant for ConfigExampleFreshness {
    fn name(&self) -> &'static str {
        "ConfigExampleFreshness"
    }

    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation> {
        let mut out = Vec::new();
        for doc in ctx.docs {
            let blocks = iter_code_blocks(&doc.content);
            for (info, start, end) in &blocks {
                let body = &doc.content[*start..*end];
                let kind = info
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                match kind.as_str() {
                    "yaml" | "yml" => {
                        if let Err(e) = rivet_yaml::from_str::<rivet_yaml::Value>(body) {
                            let line = line_for_offset(&doc.content, *start);
                            out.push(Violation {
                                file: doc.rel_path.clone(),
                                line,
                                invariant: self.name().to_string(),
                                claim: format!("```yaml block ({} bytes)", body.len()),
                                reality: format!("YAML parse error: {e}"),
                                auto_fixable: false,
                            });
                        }
                    }
                    // TOML block parsing would need the toml crate; we
                    // currently don't depend on it.  Skip.
                    _ => {}
                }
            }
        }
        out
    }
}

// ────────────────────────────────────────────────────────────────────────
// Invariant: ArtifactIdValidity
// ────────────────────────────────────────────────────────────────────────

pub struct ArtifactIdValidity;

impl DocInvariant for ArtifactIdValidity {
    fn name(&self) -> &'static str {
        "ArtifactIdValidity"
    }

    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation> {
        let mut out = Vec::new();
        let Some(store) = ctx.store else {
            return out; // no store loaded — skip
        };
        // Match canonical IDs: 2+ uppercase letters, dash, 1+ digits, with
        // optional suffix letters (e.g. REQ-001, SC-AI-001, UCA-C-25).
        let re = regex::Regex::new(r"\b([A-Z]{2,}(?:-[A-Z0-9]+)*-\d+[A-Z0-9\-]*)\b").unwrap();
        for doc in ctx.docs {
            if doc.is_design_doc {
                continue;
            }
            let blocks = iter_code_blocks(&doc.content);
            // Collect IDs that live in the YAML front-matter block at the
            // top of the file — those are *document* IDs, not artifact IDs.
            let frontmatter_ids = collect_frontmatter_ids(&doc.content);
            // Per-line skip set sourced from HTML-comment directives:
            //   <!-- rivet-docs-check: ignore GNV-396 -->
            //   <!-- rivet-docs-check: ignore-line -->
            // The first form skips the named ID anywhere in the doc; the
            // second skips every ID on the same line as the directive.
            let (ignored_ids, ignored_lines) = collect_skip_directives(&doc.content);
            let mut seen: BTreeMap<String, usize> = BTreeMap::new();
            for cap in re.captures_iter(&doc.content) {
                let m = cap.get(0).unwrap();
                if inside_code_block(&blocks, m.start()) {
                    continue;
                }
                let id = m.as_str().to_string();
                if is_non_artifact_id(&id) {
                    continue;
                }
                if frontmatter_ids.contains(&id) {
                    continue;
                }
                if store.contains(&id) {
                    continue;
                }
                // External-namespace exemption (rivet.yaml docs-check.external-namespaces).
                let prefix = id.split('-').next().unwrap_or("");
                if ctx
                    .external_namespaces
                    .iter()
                    .any(|n| n.eq_ignore_ascii_case(prefix))
                {
                    continue;
                }
                // Free-form regex exemption.
                if ctx.ignore_patterns.iter().any(|re| re.is_match(&id)) {
                    continue;
                }
                // HTML-comment directives.
                if ignored_ids.contains(&id) {
                    continue;
                }
                let line = line_for_offset(&doc.content, m.start());
                if ignored_lines.contains(&line) {
                    continue;
                }
                // De-dupe per-file to avoid noisy output.
                if seen.insert(id.clone(), line).is_some() {
                    continue;
                }
                out.push(Violation {
                    file: doc.rel_path.clone(),
                    line,
                    invariant: self.name().to_string(),
                    claim: id,
                    reality: "artifact not found in store".to_string(),
                    auto_fixable: false,
                });
            }
        }
        out
    }
}

/// Parse `<!-- rivet-docs-check: ... -->` directives in a doc body.
/// Returns (set-of-ignored-IDs, set-of-ignored-line-numbers).
fn collect_skip_directives(content: &str) -> (BTreeSet<String>, BTreeSet<usize>) {
    let mut ids = BTreeSet::new();
    let mut lines = BTreeSet::new();
    let re = regex::Regex::new(r"<!--\s*rivet-docs-check:\s*([^>]+?)\s*-->").unwrap();
    for cap in re.captures_iter(content) {
        let m = cap.get(0).unwrap();
        let line = line_for_offset(content, m.start());
        let directive = cap.get(1).map(|x| x.as_str().trim()).unwrap_or("");
        if let Some(rest) = directive.strip_prefix("ignore-line") {
            // Optional `ignore-line N` to skip a specific other line; default = same line.
            let target = rest.trim().parse::<usize>().ok().unwrap_or(line);
            lines.insert(target);
        } else if let Some(rest) = directive.strip_prefix("ignore ") {
            for token in rest.split([' ', ',']).filter(|s| !s.is_empty()) {
                ids.insert(token.to_string());
            }
        }
    }
    (ids, lines)
}

/// True for IDs that look like artifact IDs but refer to external
/// standards, encodings, or advisories.
fn is_non_artifact_id(id: &str) -> bool {
    // External standards, encodings, character sets, licenses, advisories.
    const PREFIXES: &[&str] = &[
        "MIT-", "ISO-", "IEC-", "EN-", "CVE-", "RUSTSEC-", "REL-", "RFC-", "ASIL-", "SIL-", "POI-",
        "PROJ-", "DO-", "UTF-", "UCS-", "ASCII-", "PR-", "RT-", "LGTM-", "TLS-", "SHA-", "SHA1-",
        "SHA256-",
    ];
    if PREFIXES.iter().any(|p| id.starts_with(p)) {
        return true;
    }
    // Anchor-style hex hashes (e.g. "YAML-654FF0", "STPA-654FF0") — the
    // trailing hex segment makes these look like IDs but they aren't.
    // Heuristic: trailing segment is 4+ hex chars and starts with a digit
    // that is actually part of a longer hex run.
    if let Some((head, tail)) = id.rsplit_once('-') {
        if tail.len() >= 4
            && tail.chars().all(|c| c.is_ascii_hexdigit())
            && tail.chars().any(|c| c.is_ascii_alphabetic())
            // at least one letter ==> not a pure decimal id
            && head.chars().all(|c| c.is_ascii_uppercase() || c == '-')
        {
            return true;
        }
    }
    // "NOPE-999" — explicit in-prose placeholder in our audit docs.
    id == "NOPE-999"
}

/// Collect artifact-ID-looking tokens that appear inside the YAML front-
/// matter block at the top of a markdown document.
fn collect_frontmatter_ids(content: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let bytes = content.as_bytes();
    if !content.starts_with("---") {
        return out;
    }
    // Find the closing `---` delimiter.
    let Some(rel) = content[3..].find("\n---") else {
        return out;
    };
    let end = 3 + rel;
    let fm = &content[..end];
    let re = regex::Regex::new(r"\b([A-Z]{2,}(?:-[A-Z0-9]+)*-\d+[A-Z0-9\-]*)\b").unwrap();
    for cap in re.captures_iter(fm) {
        out.insert(cap.get(0).unwrap().as_str().to_string());
    }
    // Shut up unused-var linter.
    let _ = bytes;
    out
}

// ────────────────────────────────────────────────────────────────────────
// Invariant: MigrationConflict
// ────────────────────────────────────────────────────────────────────────

/// Phase 2 (#236) acceptance criterion: prevents accidentally committing
/// artifact YAML with unresolved migration conflict markers.
///
/// Walks every `*.yaml` / `*.yml` under `<project>/artifacts/` and emits
/// a violation for each line that begins with the rebase-style markers
/// `<<<<<<<`, `=======`, or `>>>>>>>` produced by `rivet schema migrate
/// --apply`. The user resolves the conflict via `rivet schema migrate
/// --continue` (which also checks for residual markers) or `--skip`.
pub struct MigrationConflict;

impl DocInvariant for MigrationConflict {
    fn name(&self) -> &'static str {
        "MigrationConflict"
    }

    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation> {
        let mut out = Vec::new();
        let root = ctx.project_root.join("artifacts");
        if !root.is_dir() {
            return out;
        }
        let mut files = Vec::new();
        collect_artifact_yaml_files(&root, &mut files);
        for path in files {
            let Ok(content) = std::fs::read_to_string(&path) else {
                continue;
            };
            let rel = path
                .strip_prefix(ctx.project_root)
                .unwrap_or(&path)
                .to_path_buf();
            for (idx, line) in content.lines().enumerate() {
                let trimmed = line.trim_start();
                let kind = if trimmed.starts_with("<<<<<<<") {
                    Some("open")
                } else if trimmed.starts_with("=======") {
                    Some("separator")
                } else if trimmed.starts_with(">>>>>>>") {
                    Some("close")
                } else {
                    None
                };
                if let Some(k) = kind {
                    out.push(Violation {
                        file: rel.clone(),
                        line: idx + 1,
                        invariant: "MigrationConflict".to_string(),
                        claim: format!("artifact YAML contains migration conflict marker ({k})"),
                        reality: "run `rivet schema migrate --status` for context, then \
                                  `rivet schema migrate <target> --continue` after resolving"
                            .to_string(),
                        auto_fixable: false,
                    });
                }
            }
        }
        out
    }
}

fn collect_artifact_yaml_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_artifact_yaml_files(&p, out);
        } else if p
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e == "yaml" || e == "yml")
        {
            out.push(p);
        }
    }
}

// ────────────────────────────────────────────────────────────────────────
// Invariant: EmbeddedVersionLiterals
// ────────────────────────────────────────────────────────────────────────

/// Scan every `rivet docs <topic>` body for hard-coded `vX.Y.Z` /
/// `X.Y.Z` literals and assert each one is either the workspace version
/// or in the explicit allowlist (CHANGELOG sections, third-party crate
/// pins, MCP protocol revisions, etc.).
///
/// This is the dual of [`VersionConsistency`], which scans markdown
/// files in the workspace. The embedded topics are not on disk so the
/// markdown scanner skips them; without this invariant, stale literals
/// shipped in `rivet docs <topic>` are invisible until a user complains.
pub struct EmbeddedVersionLiterals;

impl DocInvariant for EmbeddedVersionLiterals {
    fn name(&self) -> &'static str {
        "EmbeddedVersionLiterals"
    }

    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation> {
        let mut out = Vec::new();
        if ctx.embedded_topics.is_empty() {
            return out;
        }
        // Match versions surrounded by whitespace, quotes, backticks,
        // commas, parens, slashes, colons, or end-of-string. Capture the
        // optional leading 'v' so the allowlist works for both `0.5.0`
        // and `v0.5.0`.
        let re = regex::Regex::new(
            "(?:^|[\\s\\[\\(\\{`'\"/,:>])((v?)(\\d+)\\.(\\d+)\\.(\\d+))(?:$|[\\s\\]\\)\\}`'\"/,:.;])",
        )
        .unwrap();
        let expected = ctx.workspace_version;
        let expected_v = format!("v{expected}");
        for topic in ctx.embedded_topics {
            for cap in re.captures_iter(&topic.body) {
                let m = cap.get(1).unwrap();
                let raw = m.as_str();
                if raw == expected || raw == expected_v {
                    continue;
                }
                // Accept the literal as captured (with or without the
                // leading `v`) so users only have to allowlist one form.
                let stripped = raw.strip_prefix('v').unwrap_or(raw);
                if ctx.allowed_version_literals.contains(raw)
                    || ctx.allowed_version_literals.contains(stripped)
                {
                    continue;
                }
                let line = line_for_offset(&topic.body, m.start());
                out.push(Violation {
                    file: PathBuf::from(format!("rivet docs {}", topic.slug)),
                    line,
                    invariant: self.name().to_string(),
                    claim: format!("embedded literal {raw}"),
                    reality: format!(
                        "workspace version is {expected}; allowlist via \
                         rivet.yaml docs-check.allowed-version-literals"
                    ),
                    auto_fixable: false,
                });
            }
        }
        out
    }
}

// ────────────────────────────────────────────────────────────────────────
// Invariant: EmbeddedFlagReferences
// ────────────────────────────────────────────────────────────────────────

/// For every `rivet <subcmd> --<flag>` token in an embedded topic
/// body, assert the flag exists on that subcommand in the clap tree.
///
/// Drives off [`DocCheckContext::subcommand_flags`], which the CLI
/// populates from `clap::Command`'s long-flag metadata. The map is
/// keyed on the slash-separated subcommand path (e.g. `schema/show`)
/// so nested commands resolve correctly.
pub struct EmbeddedFlagReferences;

impl DocInvariant for EmbeddedFlagReferences {
    fn name(&self) -> &'static str {
        "EmbeddedFlagReferences"
    }

    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation> {
        let mut out = Vec::new();
        if ctx.embedded_topics.is_empty() || ctx.subcommand_flags.is_empty() {
            return out;
        }
        // Match `rivet sub [sub2 ...] --flag` where each subcommand
        // segment is lowercase letters/digits/dashes and the flag
        // captures everything before whitespace, `=`, comma, or backtick.
        let re =
            regex::Regex::new(r"\brivet((?:[ \t]+[a-z][a-z0-9\-]*)+)[ \t]+--([a-z][a-z0-9\-]*)")
                .unwrap();
        for topic in ctx.embedded_topics {
            for cap in re.captures_iter(&topic.body) {
                let segs_str = cap.get(1).unwrap().as_str();
                let flag = cap.get(2).unwrap().as_str();
                let segs: Vec<&str> = segs_str.split_whitespace().collect();
                if segs.is_empty() {
                    continue;
                }
                // Walk from the deepest path up; a flag declared on a
                // parent (e.g. global `--format`) is acceptable on a
                // child invocation.
                let mut found = false;
                let mut top_known = false;
                for cut in (1..=segs.len()).rev() {
                    let path = segs[..cut].join("/");
                    if let Some(flags) = ctx.subcommand_flags.get(&path) {
                        top_known = true;
                        if flags.contains(flag) {
                            found = true;
                            break;
                        }
                    }
                }
                // If we could not find the subcommand at all, defer to
                // SubcommandReferences (or the coverage gate). Only
                // flag a real "flag missing on known subcommand" case
                // so we don't double-report.
                if !top_known || found {
                    continue;
                }
                let m = cap.get(0).unwrap();
                let line = line_for_offset(&topic.body, m.start());
                let path = segs.join("/");
                out.push(Violation {
                    file: PathBuf::from(format!("rivet docs {}", topic.slug)),
                    line,
                    invariant: self.name().to_string(),
                    claim: format!("rivet {} --{flag}", segs.join(" ")),
                    reality: format!(
                        "--{flag} is not declared on `rivet {}`",
                        path.replace('/', " ")
                    ),
                    auto_fixable: false,
                });
            }
        }
        out
    }
}

// ────────────────────────────────────────────────────────────────────────
// Invariant: EmbeddedTodoMarkers
// ────────────────────────────────────────────────────────────────────────

/// Embedded `rivet docs <topic>` bodies must not ship `TODO`, `FIXME`,
/// or `XXX` markers — those are author notes that should be resolved
/// before landing, not user-facing prose.
pub struct EmbeddedTodoMarkers;

impl DocInvariant for EmbeddedTodoMarkers {
    fn name(&self) -> &'static str {
        "EmbeddedTodoMarkers"
    }

    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation> {
        let mut out = Vec::new();
        if ctx.embedded_topics.is_empty() {
            return out;
        }
        let re =
            regex::Regex::new("(?:^|[\\s\\(`'\"])(TODO|FIXME|XXX)(?:[\\s:\\)`'\"\\.,]|$)").unwrap();
        for topic in ctx.embedded_topics {
            let body = topic.body.as_bytes();
            for cap in re.captures_iter(&topic.body) {
                let m = cap.get(1).unwrap();
                // Skip when the marker is wrapped in inline backticks
                // (e.g. ``TODO``) — those are meta-references in prose
                // describing the marker, not author notes.
                let prev = m.start().checked_sub(1).and_then(|i| body.get(i)).copied();
                let next = body.get(m.end()).copied();
                if prev == Some(b'`') && next == Some(b'`') {
                    continue;
                }
                let line = line_for_offset(&topic.body, m.start());
                out.push(Violation {
                    file: PathBuf::from(format!("rivet docs {}", topic.slug)),
                    line,
                    invariant: self.name().to_string(),
                    claim: format!("contains {}", m.as_str()),
                    reality: "embedded topic ships an author marker; resolve or drop the line"
                        .to_string(),
                    auto_fixable: false,
                });
            }
        }
        out
    }
}

// ────────────────────────────────────────────────────────────────────────
// Auto-fix
// ────────────────────────────────────────────────────────────────────────

/// Apply auto-fixes to the working tree for the subset of violations that
/// are auto-fixable.  Returns the number of fixes applied.
pub fn apply_fixes(ctx: &DocCheckContext<'_>, report: &CheckReport) -> std::io::Result<usize> {
    let mut fixed = 0usize;
    // Group by file.
    let mut per_file: BTreeMap<PathBuf, Vec<&Violation>> = BTreeMap::new();
    for v in &report.violations {
        if v.auto_fixable {
            per_file.entry(v.file.clone()).or_default().push(v);
        }
    }

    for (file, _vs) in per_file {
        let abs = ctx.project_root.join(&file);
        let Ok(content) = std::fs::read_to_string(&abs) else {
            continue;
        };
        // Currently only the VersionConsistency invariant is auto-fixable,
        // and only for ancillary package.json manifests.  Rewrite the
        // "version" field in place.
        if file.ends_with("package.json") {
            let re = regex::Regex::new(r#"("version"\s*:\s*")[0-9]+\.[0-9]+\.[0-9]+(")"#).unwrap();
            let new = re
                .replace(&content, |caps: &regex::Captures<'_>| {
                    format!("{}{}{}", &caps[1], ctx.workspace_version, &caps[2])
                })
                .into_owned();
            if new != content {
                crate::own_files::check_file(ctx.project_root, &abs)
                    .map_err(std::io::Error::other)?;
                std::fs::write(&abs, new)?;
                fixed += 1;
            }
        }
    }
    Ok(fixed)
}

// ────────────────────────────────────────────────────────────────────────
// Tests
// ────────────────────────────────────────────────────────────────────────

// ────────────────────────────────────────────────────────────────────────
// ChangelogStructure (REQ-399)
// ────────────────────────────────────────────────────────────────────────

/// REQ-399: `CHANGELOG.md` is release evidence, and three defects in it went
/// unnoticed by every other gate:
/// 1. a release heading appearing twice (two `## [0.33.0]` sections, one of
///    them holding v0.34.0 work);
/// 2. a subsection heading repeated inside one release — clean merges of two
///    branches that each add `### Fixed` produce it silently;
/// 3. a released section edited after its tag — rebasing across a release
///    cut moves an `[Unreleased]` entry into the released section above it.
///
/// Rule 3 compares each `## [X.Y.Z]` section with the same section in
/// `git show vX.Y.Z:CHANGELOG.md`, ignoring only the `### Closed issues`
/// block that `rivet release` inserts after the fact (#926). It is skipped
/// when git or the tag is unavailable, never guessed.
pub struct ChangelogStructure;

impl DocInvariant for ChangelogStructure {
    fn name(&self) -> &'static str {
        "ChangelogStructure"
    }

    fn check(&self, ctx: &DocCheckContext<'_>) -> Vec<Violation> {
        let mut out = Vec::new();
        for doc in ctx.docs {
            if doc.rel_path.file_name().and_then(|n| n.to_str()) != Some("CHANGELOG.md") {
                continue;
            }
            let rel = doc.rel_path.to_string_lossy().replace('\\', "/");
            let at_tag = |ver: &str| {
                let r = std::process::Command::new("git")
                    .args(["show", &format!("v{ver}:{rel}")])
                    .current_dir(ctx.project_root)
                    .output()
                    .ok()?;
                r.status
                    .success()
                    .then(|| String::from_utf8_lossy(&r.stdout).into_owned())
            };
            out.extend(changelog_structure_violations(
                &doc.rel_path,
                &doc.content,
                |v| at_tag(v).is_some(),
            ));
            out.extend(changelog_released_drift(
                &doc.rel_path,
                &doc.content,
                at_tag,
            ));
        }
        out
    }
}

fn changelog_violation(rel: &Path, line: usize, claim: String, reality: String) -> Violation {
    Violation {
        file: rel.to_path_buf(),
        line,
        invariant: "ChangelogStructure".to_string(),
        claim,
        reality,
        auto_fixable: false,
    }
}

/// Rules 1 and 2: duplicate release headings, and duplicate subsection
/// headings within one release section. Rule 2 applies only to sections that
/// are not yet tagged (`[Unreleased]`, a release being prepared): a tagged
/// section is the historical record and is governed by rule 3, which forbids
/// editing it — so a repeat already present at its tag is left as recorded.
pub fn changelog_structure_violations(
    rel: &Path,
    content: &str,
    is_tagged: impl Fn(&str) -> bool,
) -> Vec<Violation> {
    let mut out = Vec::new();
    let mut releases: BTreeMap<String, usize> = BTreeMap::new();
    let mut subsections: BTreeMap<String, usize> = BTreeMap::new();
    let mut current = String::new();
    for (i, line) in content.lines().enumerate() {
        let n = i + 1;
        if let Some(rest) = line.strip_prefix("## [") {
            let name = rest.split(']').next().unwrap_or("").to_string();
            if let Some(first) = releases.get(&name) {
                out.push(changelog_violation(
                    rel,
                    n,
                    format!("section `## [{name}]`"),
                    format!("`## [{name}]` already heads a section at line {first}"),
                ));
            } else {
                releases.insert(name.clone(), n);
            }
            current = name;
            subsections.clear();
        } else if let Some(h) = line.strip_prefix("### ") {
            if is_tagged(&current) {
                continue;
            }
            let h = h.trim().to_string();
            if let Some(first) = subsections.get(&h) {
                out.push(changelog_violation(
                    rel,
                    n,
                    format!("`### {h}` in `[{current}]`"),
                    format!("`### {h}` already appears in this section at line {first}"),
                ));
            } else {
                subsections.insert(h, n);
            }
        }
    }
    out
}

/// A release section: from its `## [ver]` heading to the next `## [`.
fn changelog_section<'a>(content: &'a str, ver: &str) -> Option<(usize, &'a str)> {
    let head = format!("## [{ver}]");
    let mut start = None;
    let mut offset = 0;
    for line in content.split_inclusive('\n') {
        if start.is_none() && line.starts_with(&head) {
            start = Some(offset);
        } else if start.is_some() && line.starts_with("## [") {
            let s = start?;
            return Some((content[..s].lines().count() + 1, &content[s..offset]));
        }
        offset += line.len();
    }
    let s = start?;
    Some((content[..s].lines().count() + 1, &content[s..]))
}

/// The section with any `### Closed issues` block removed — the one addition
/// `rivet release` makes to a released section by design (#926).
fn without_closed_issues(section: &str) -> String {
    let mut out = String::new();
    let mut skipping = false;
    for line in section.split_inclusive('\n') {
        if line.starts_with("### ") {
            skipping = line.trim_end() == "### Closed issues";
        }
        if !skipping {
            out.push_str(line);
        }
    }
    out.trim_end().to_string()
}

/// Rule 3: every released section equals the same section at its tag.
/// `at_tag(ver)` returns the file's content at tag `v<ver>`, or `None` when
/// that cannot be determined — the section is then skipped.
pub fn changelog_released_drift(
    rel: &Path,
    content: &str,
    at_tag: impl Fn(&str) -> Option<String>,
) -> Vec<Violation> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut versions = 0usize;
    let mut resolved = 0usize;
    for line in content.lines() {
        let Some(rest) = line.strip_prefix("## [") else {
            continue;
        };
        let ver = rest.split(']').next().unwrap_or("");
        let is_version = !ver.is_empty() && ver.split('.').all(|p| p.parse::<u64>().is_ok());
        if !is_version || !seen.insert(ver.to_string()) {
            continue;
        }
        versions += 1;
        let Some(tagged) = at_tag(ver) else {
            continue;
        };
        resolved += 1;
        let (Some((line_no, now)), Some((_, then))) = (
            changelog_section(content, ver),
            changelog_section(&tagged, ver),
        ) else {
            continue;
        };
        if without_closed_issues(now) != without_closed_issues(then) {
            out.push(changelog_violation(
                rel,
                line_no,
                format!("released section `[{ver}]`"),
                format!(
                    "differs from the same section at tag v{ver}; a released section \
                     changes only by its `### Closed issues` block"
                ),
            ));
        }
    }
    // A check that could not run must not read as a pass: released sections
    // exist, but not one tag resolved (typically a shallow clone).
    if versions > 0 && resolved == 0 {
        out.push(changelog_violation(
            rel,
            1,
            format!("{versions} released section(s)"),
            "none could be checked against its tag: no release tag resolved \
             (shallow clone? fetch tags, e.g. `fetch-depth: 0`)"
                .to_string(),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(rel: &str, content: &str) -> DocFile {
        DocFile::new(PathBuf::from(rel), content.to_string())
    }

    fn ctx_with<'a>(
        root: &'a Path,
        docs: &'a [DocFile],
        known_subcommands: &'a BTreeSet<String>,
        known_embeds: &'a BTreeSet<String>,
        version: &'a str,
    ) -> DocCheckContext<'a> {
        DocCheckContext {
            project_root: root,
            docs,
            known_subcommands,
            known_embeds,
            workspace_version: version,
            store: None,
            ci_yaml: None,
            external_namespaces: &[],
            ignore_patterns: &[],
            embedded_topics: &[],
            subcommand_flags: TEST_EMPTY_FLAG_MAP.get_or_init(BTreeMap::new),
            allowed_version_literals: TEST_EMPTY_VERSION_SET.get_or_init(BTreeSet::new),
        }
    }

    static TEST_EMPTY_FLAG_MAP: std::sync::OnceLock<BTreeMap<String, BTreeSet<String>>> =
        std::sync::OnceLock::new();
    static TEST_EMPTY_VERSION_SET: std::sync::OnceLock<BTreeSet<String>> =
        std::sync::OnceLock::new();

    fn known_cmds(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    // ── SubcommandReferences ────────────────────────────────────────────

    #[test]
    fn subcommand_references_flag_unknown() {
        let docs = vec![doc(
            "README.md",
            "Run `rivet discover` to list features and `rivet list` to ...",
        )];
        let subs = known_cmds(&["list", "validate"]);
        let embeds = BTreeSet::new();
        let ctx = ctx_with(Path::new("."), &docs, &subs, &embeds, "0.4.0");
        let v = SubcommandReferences.check(&ctx);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].claim, "rivet discover");
        assert_eq!(v[0].file, PathBuf::from("README.md"));
    }

    /// REQ-073/074: a file under `docs/historical/` is a frozen archive
    /// snapshot and opts out of the existence-based invariants — same as
    /// `plans/` and `design/` — without needing the explicit marker.
    ///
    /// rivet: verifies REQ-074
    #[test]
    fn historical_dir_is_design_doc_without_marker() {
        assert!(
            doc("docs/historical/old-plan.md", "Run `rivet discover`.").is_design_doc,
            "docs/historical/ must be exempt from existence invariants"
        );
        assert!(
            doc("docs/plans/p.md", "x").is_design_doc,
            "docs/plans/ exemption must still hold"
        );
        assert!(
            !doc("docs/getting-started.md", "x").is_design_doc,
            "a normal reference doc must NOT be auto-exempt"
        );
    }

    #[test]
    fn subcommand_references_skip_design_doc() {
        let content = "<!-- rivet-docs-check: design-doc-aspirational-ok -->\n\
                       Run `rivet discover` here.";
        let docs = vec![doc("docs/foo.md", content)];
        let subs = known_cmds(&["list"]);
        let embeds = BTreeSet::new();
        let ctx = ctx_with(Path::new("."), &docs, &subs, &embeds, "0.4.0");
        let v = SubcommandReferences.check(&ctx);
        assert!(v.is_empty());
    }

    #[test]
    fn subcommand_references_ignore_code_blocks() {
        let content = "Use list:\n\n```bash\nrivet unknown-cmd\n```\n";
        let docs = vec![doc("README.md", content)];
        let subs = known_cmds(&["list"]);
        let embeds = BTreeSet::new();
        let ctx = ctx_with(Path::new("."), &docs, &subs, &embeds, "0.4.0");
        let v = SubcommandReferences.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    #[test]
    fn subcommand_references_clean_pass() {
        let docs = vec![doc(
            "README.md",
            "`rivet list` and `rivet validate` are core.",
        )];
        let subs = known_cmds(&["list", "validate"]);
        let embeds = BTreeSet::new();
        let ctx = ctx_with(Path::new("."), &docs, &subs, &embeds, "0.4.0");
        let v = SubcommandReferences.check(&ctx);
        assert!(v.is_empty());
    }

    #[test]
    fn subcommand_references_skip_plain_prose() {
        // "rivet never touches" and "rivet models itself" are English,
        // not command invocations — no backticks around them.
        let docs = vec![doc(
            "README.md",
            "The section that rivet never touches is manual.\n\
             rivet models itself in arch/.",
        )];
        let subs = known_cmds(&["list"]);
        let embeds = BTreeSet::new();
        let ctx = ctx_with(Path::new("."), &docs, &subs, &embeds, "0.4.0");
        let v = SubcommandReferences.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    // ── EmbedTokenReferences ────────────────────────────────────────────

    #[test]
    fn embed_token_flags_unknown_embed() {
        let docs = vec![doc("docs/srs.md", "Inline: {{query:foo}} now.")];
        let subs = BTreeSet::new();
        let mut embeds = BTreeSet::new();
        embeds.insert("artifact".to_string());
        let ctx = ctx_with(Path::new("."), &docs, &subs, &embeds, "0.4.0");
        let v = EmbedTokenReferences.check(&ctx);
        assert_eq!(v.len(), 1);
        assert!(v[0].claim.starts_with("{{query"));
    }

    #[test]
    fn embed_token_accepts_known_embed() {
        let docs = vec![doc("docs/srs.md", "Inline: {{artifact:REQ-001}}.")];
        let subs = BTreeSet::new();
        let mut embeds = BTreeSet::new();
        embeds.insert("artifact".to_string());
        let ctx = ctx_with(Path::new("."), &docs, &subs, &embeds, "0.4.0");
        let v = EmbedTokenReferences.check(&ctx);
        assert!(v.is_empty());
    }

    #[test]
    fn embed_token_skips_tera_shortcodes() {
        let docs = vec![doc(
            "docs/a.md",
            "{{ rivet_artifact(id=\"REQ-001\", prefix=\"rivet\") }}",
        )];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = ctx_with(Path::new("."), &docs, &subs, &embeds, "0.4.0");
        let v = EmbedTokenReferences.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    // ── VersionConsistency ──────────────────────────────────────────────

    #[test]
    fn version_consistency_flags_future_version_in_docs() {
        let docs = vec![doc("docs/foo.md", "upcoming v0.5.0 release")];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = ctx_with(Path::new("/tmp"), &docs, &subs, &embeds, "0.4.0");
        let v = VersionConsistency.check(&ctx);
        assert_eq!(v.len(), 1);
        assert!(v[0].claim.contains("0.5.0"));
    }

    #[test]
    fn version_consistency_allows_older_versions() {
        let docs = vec![doc("CHANGELOG.md", "## [0.2.0]\n Historical.")];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = ctx_with(Path::new("/tmp"), &docs, &subs, &embeds, "0.4.0");
        let v = VersionConsistency.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    // ── ArtifactCounts ──────────────────────────────────────────────────

    #[test]
    fn artifact_counts_flag_unverified_claim() {
        let docs = vec![doc(
            "docs/verification.md",
            "We have 27 Kani harnesses covering everything.",
        )];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = ctx_with(Path::new("."), &docs, &subs, &embeds, "0.4.0");
        let v = ArtifactCounts.check(&ctx);
        assert_eq!(v.len(), 1);
        assert!(v[0].claim.contains("27"));
    }

    #[test]
    fn artifact_counts_accept_embed_or_audit() {
        let docs = vec![
            doc("docs/a.md", "31 UCAs. {{stats:types}}"),
            doc(
                "docs/b.md",
                "<!-- AUDIT: verified 2026-04-19 -->\n31 UCAs documented.",
            ),
        ];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = ctx_with(Path::new("."), &docs, &subs, &embeds, "0.4.0");
        let v = ArtifactCounts.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    // ── SchemaReferences ────────────────────────────────────────────────

    #[test]
    fn schema_references_flag_missing_file() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir(tmp.path().join("schemas")).unwrap();
        std::fs::write(tmp.path().join("schemas/real.yaml"), "---\n").unwrap();

        let docs = vec![
            doc("docs/a.md", "See schemas/real.yaml"),
            doc("docs/b.md", "See schemas/fake.yaml"),
        ];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = ctx_with(tmp.path(), &docs, &subs, &embeds, "0.4.0");
        let v = SchemaReferences.check(&ctx);
        assert_eq!(v.len(), 1);
        assert!(v[0].claim.contains("fake.yaml"));
    }

    // ── SoftGateHonesty ─────────────────────────────────────────────────

    #[test]
    fn soft_gate_honesty_flags_false_enforcement_claim() {
        let ci = r#"
jobs:
  fmt:
    runs-on: ubuntu-latest
  verus:
    runs-on: ubuntu-latest
    continue-on-error: true
    steps:
      - run: echo
"#;
        let docs = vec![doc("CHANGELOG.md", "Verus wired into CI for SMT proofs.")];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = DocCheckContext {
            project_root: Path::new("."),
            docs: &docs,
            known_subcommands: &subs,
            known_embeds: &embeds,
            workspace_version: "0.4.0",
            store: None,
            ci_yaml: Some(ci),
            external_namespaces: &[],
            ignore_patterns: &[],
            embedded_topics: &[],
            subcommand_flags: TEST_EMPTY_FLAG_MAP.get_or_init(BTreeMap::new),
            allowed_version_literals: TEST_EMPTY_VERSION_SET.get_or_init(BTreeSet::new),
        };
        let v = SoftGateHonesty.check(&ctx);
        assert_eq!(v.len(), 1);
        assert!(v[0].claim.contains("verus wired into ci"));
    }

    #[test]
    fn soft_gate_honesty_ok_when_not_soft_gated() {
        let ci = r#"
jobs:
  fmt:
    runs-on: ubuntu-latest
  verus:
    runs-on: ubuntu-latest
    steps:
      - run: echo
"#;
        let docs = vec![doc("CHANGELOG.md", "Verus wired into CI.")];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = DocCheckContext {
            project_root: Path::new("."),
            docs: &docs,
            known_subcommands: &subs,
            known_embeds: &embeds,
            workspace_version: "0.4.0",
            store: None,
            ci_yaml: Some(ci),
            external_namespaces: &[],
            ignore_patterns: &[],
            embedded_topics: &[],
            subcommand_flags: TEST_EMPTY_FLAG_MAP.get_or_init(BTreeMap::new),
            allowed_version_literals: TEST_EMPTY_VERSION_SET.get_or_init(BTreeSet::new),
        };
        let v = SoftGateHonesty.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    // ── ConfigExampleFreshness ──────────────────────────────────────────

    #[test]
    fn config_example_freshness_flags_broken_yaml() {
        let content = "Example:\n\n```yaml\nfoo: [unbalanced\n```\n";
        let docs = vec![doc("docs/a.md", content)];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = ctx_with(Path::new("."), &docs, &subs, &embeds, "0.4.0");
        let v = ConfigExampleFreshness.check(&ctx);
        assert_eq!(v.len(), 1);
    }

    #[test]
    fn config_example_freshness_passes_valid_yaml() {
        let content = "```yaml\nfoo: bar\nbaz: [1, 2]\n```\n";
        let docs = vec![doc("docs/a.md", content)];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = ctx_with(Path::new("."), &docs, &subs, &embeds, "0.4.0");
        let v = ConfigExampleFreshness.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    // ── ArtifactIdValidity ──────────────────────────────────────────────

    #[test]
    fn artifact_id_validity_flags_missing_id() {
        use crate::test_helpers::minimal_artifact;

        let mut store = Store::new();
        store.upsert(minimal_artifact("REQ-001", "requirement"));

        let docs = vec![doc("docs/a.md", "See REQ-001 and REQ-999.")];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = DocCheckContext {
            project_root: Path::new("."),
            docs: &docs,
            known_subcommands: &subs,
            known_embeds: &embeds,
            workspace_version: "0.4.0",
            store: Some(&store),
            ci_yaml: None,
            external_namespaces: &[],
            ignore_patterns: &[],
            embedded_topics: &[],
            subcommand_flags: TEST_EMPTY_FLAG_MAP.get_or_init(BTreeMap::new),
            allowed_version_literals: TEST_EMPTY_VERSION_SET.get_or_init(BTreeSet::new),
        };
        let v = ArtifactIdValidity.check(&ctx);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].claim, "REQ-999");
    }

    #[test]
    fn artifact_id_validity_honors_external_namespaces_config() {
        // rivet.yaml docs-check.external-namespaces: [GNV, GNR, HZO, UC]
        // exempts those Jira/Polarion/hazard IDs from "artifact not found".
        let store = Store::new();
        let docs = vec![doc(
            "docs/stakereqs.md",
            "Traces to GNV-396, GNR-968, HZO-189, and UC-1.",
        )];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let exempted = vec![
            "GNV".to_string(),
            "GNR".to_string(),
            "HZO".to_string(),
            "UC".to_string(),
        ];
        let ctx = DocCheckContext {
            project_root: Path::new("."),
            docs: &docs,
            known_subcommands: &subs,
            known_embeds: &embeds,
            workspace_version: "0.4.0",
            store: Some(&store),
            ci_yaml: None,
            external_namespaces: &exempted,
            ignore_patterns: &[],
            embedded_topics: &[],
            subcommand_flags: TEST_EMPTY_FLAG_MAP.get_or_init(BTreeMap::new),
            allowed_version_literals: TEST_EMPTY_VERSION_SET.get_or_init(BTreeSet::new),
        };
        let v = ArtifactIdValidity.check(&ctx);
        assert!(v.is_empty(), "external IDs should be exempted: {v:?}");
    }

    #[test]
    fn artifact_id_validity_honors_html_comment_skip_directive() {
        // <!-- rivet-docs-check: ignore GNV-396 --> exempts a specific ID.
        // <!-- rivet-docs-check: ignore-line --> exempts every ID on the
        // same line as the directive.
        let store = Store::new();
        let docs = vec![doc(
            "docs/x.md",
            "Mention REQ-WAT-1. <!-- rivet-docs-check: ignore REQ-WAT-1 -->\n\
             Other line: REQ-WAT-2 <!-- rivet-docs-check: ignore-line -->\n\
             Still flagged: REQ-WAT-3.",
        )];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = DocCheckContext {
            project_root: Path::new("."),
            docs: &docs,
            known_subcommands: &subs,
            known_embeds: &embeds,
            workspace_version: "0.4.0",
            store: Some(&store),
            ci_yaml: None,
            external_namespaces: &[],
            ignore_patterns: &[],
            embedded_topics: &[],
            subcommand_flags: TEST_EMPTY_FLAG_MAP.get_or_init(BTreeMap::new),
            allowed_version_literals: TEST_EMPTY_VERSION_SET.get_or_init(BTreeSet::new),
        };
        let v = ArtifactIdValidity.check(&ctx);
        let claims: Vec<&str> = v.iter().map(|x| x.claim.as_str()).collect();
        assert_eq!(
            claims,
            vec!["REQ-WAT-3"],
            "only the un-skipped ID should be flagged: {v:?}",
        );
    }

    #[test]
    fn artifact_id_validity_ignores_external_id_schemes() {
        let store = Store::new();
        let docs = vec![doc(
            "docs/a.md",
            "Covers MIT-0, ISO-26262, IEC-61508, CVE-2024-0001, RUSTSEC-2026-0098, DO-178C, UTF-8.",
        )];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = DocCheckContext {
            project_root: Path::new("."),
            docs: &docs,
            known_subcommands: &subs,
            known_embeds: &embeds,
            workspace_version: "0.4.0",
            store: Some(&store),
            ci_yaml: None,
            external_namespaces: &[],
            ignore_patterns: &[],
            embedded_topics: &[],
            subcommand_flags: TEST_EMPTY_FLAG_MAP.get_or_init(BTreeMap::new),
            allowed_version_literals: TEST_EMPTY_VERSION_SET.get_or_init(BTreeSet::new),
        };
        let v = ArtifactIdValidity.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    #[test]
    fn artifact_id_validity_ignores_frontmatter_ids() {
        let store = Store::new();
        let content = "---\n\
                       id: AUDIT-001\n\
                       type: report\n\
                       ---\n\
                       \n\
                       Body references AUDIT-001 and REQ-999.";
        let docs = vec![doc("docs/audit.md", content)];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = DocCheckContext {
            project_root: Path::new("."),
            docs: &docs,
            known_subcommands: &subs,
            known_embeds: &embeds,
            workspace_version: "0.4.0",
            store: Some(&store),
            ci_yaml: None,
            external_namespaces: &[],
            ignore_patterns: &[],
            embedded_topics: &[],
            subcommand_flags: TEST_EMPTY_FLAG_MAP.get_or_init(BTreeMap::new),
            allowed_version_literals: TEST_EMPTY_VERSION_SET.get_or_init(BTreeSet::new),
        };
        let v = ArtifactIdValidity.check(&ctx);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].claim, "REQ-999");
    }

    #[test]
    fn artifact_id_validity_skips_hex_anchor_hashes() {
        let store = Store::new();
        let docs = vec![doc(
            "docs/a.md",
            "See YAML-654FF0 and STPA-654FF0 in the anchor index.",
        )];
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let ctx = DocCheckContext {
            project_root: Path::new("."),
            docs: &docs,
            known_subcommands: &subs,
            known_embeds: &embeds,
            workspace_version: "0.4.0",
            store: Some(&store),
            ci_yaml: None,
            external_namespaces: &[],
            ignore_patterns: &[],
            embedded_topics: &[],
            subcommand_flags: TEST_EMPTY_FLAG_MAP.get_or_init(BTreeMap::new),
            allowed_version_literals: TEST_EMPTY_VERSION_SET.get_or_init(BTreeSet::new),
        };
        let v = ArtifactIdValidity.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    // ── EmbeddedVersionLiterals ────────────────────────────────────────

    fn embedded_topic(slug: &str, body: &str) -> EmbeddedTopic {
        EmbeddedTopic {
            slug: slug.to_string(),
            body: body.to_string(),
        }
    }

    fn embedded_ctx<'a>(
        topics: &'a [EmbeddedTopic],
        version: &'a str,
        flags: &'a BTreeMap<String, BTreeSet<String>>,
        allowed_versions: &'a BTreeSet<String>,
        empty_docs: &'a [DocFile],
        empty_subs: &'a BTreeSet<String>,
        empty_embeds: &'a BTreeSet<String>,
    ) -> DocCheckContext<'a> {
        DocCheckContext {
            project_root: Path::new("."),
            docs: empty_docs,
            known_subcommands: empty_subs,
            known_embeds: empty_embeds,
            workspace_version: version,
            store: None,
            ci_yaml: None,
            external_namespaces: &[],
            ignore_patterns: &[],
            embedded_topics: topics,
            subcommand_flags: flags,
            allowed_version_literals: allowed_versions,
        }
    }

    #[test]
    fn embedded_version_literals_flags_stale_v_prefixed() {
        let topics = vec![embedded_topic(
            "quickstart",
            "Expected: a line of the form `rivet 0.5.0` (or higher).",
        )];
        let docs: Vec<DocFile> = Vec::new();
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let flags = BTreeMap::new();
        let allow = BTreeSet::new();
        let ctx = embedded_ctx(&topics, "0.7.0", &flags, &allow, &docs, &subs, &embeds);
        let v = EmbeddedVersionLiterals.check(&ctx);
        assert_eq!(v.len(), 1, "got: {v:?}");
        assert!(v[0].claim.contains("0.5.0"));
        assert_eq!(v[0].file, PathBuf::from("rivet docs quickstart"));
    }

    #[test]
    fn embedded_version_literals_accepts_workspace_version() {
        let topics = vec![embedded_topic("topic", "rivet 0.7.0 is current.")];
        let docs: Vec<DocFile> = Vec::new();
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let flags = BTreeMap::new();
        let allow = BTreeSet::new();
        let ctx = embedded_ctx(&topics, "0.7.0", &flags, &allow, &docs, &subs, &embeds);
        let v = EmbeddedVersionLiterals.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    #[test]
    fn embedded_version_literals_accepts_allowlisted_literals() {
        // The MCP doc references protocol revision "2024-11-05" and the
        // rmcp crate version "1.3.0" — both are pinned to upstream, not
        // rivet's own release line.
        let topics = vec![embedded_topic(
            "mcp",
            "protocolVersion: 2024-11-05; rmcp 1.3.0 transport.",
        )];
        let docs: Vec<DocFile> = Vec::new();
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let flags = BTreeMap::new();
        let mut allow = BTreeSet::new();
        allow.insert("1.3.0".to_string());
        // 2024-11-05 is a date, not an X.Y.Z, so the regex won't match
        // it — the allowlist only needs the rmcp pin.
        let ctx = embedded_ctx(&topics, "0.7.0", &flags, &allow, &docs, &subs, &embeds);
        let v = EmbeddedVersionLiterals.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    // ── EmbeddedFlagReferences ─────────────────────────────────────────

    #[test]
    fn embedded_flag_references_flags_missing_flag() {
        // `rivet validate --bogus` references a flag that does not exist
        // on the validate subcommand.
        let topics = vec![embedded_topic("cli", "Run `rivet validate --bogus` to ...")];
        let docs: Vec<DocFile> = Vec::new();
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let mut flags = BTreeMap::new();
        let mut validate_flags = BTreeSet::new();
        validate_flags.insert("format".to_string());
        flags.insert("validate".to_string(), validate_flags);
        let allow = BTreeSet::new();
        let ctx = embedded_ctx(&topics, "0.7.0", &flags, &allow, &docs, &subs, &embeds);
        let v = EmbeddedFlagReferences.check(&ctx);
        assert_eq!(v.len(), 1, "got: {v:?}");
        assert!(v[0].claim.contains("--bogus"));
    }

    #[test]
    fn embedded_flag_references_accepts_known_flag() {
        let topics = vec![embedded_topic("cli", "Run `rivet validate --format json`.")];
        let docs: Vec<DocFile> = Vec::new();
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let mut flags = BTreeMap::new();
        let mut validate_flags = BTreeSet::new();
        validate_flags.insert("format".to_string());
        flags.insert("validate".to_string(), validate_flags);
        let allow = BTreeSet::new();
        let ctx = embedded_ctx(&topics, "0.7.0", &flags, &allow, &docs, &subs, &embeds);
        let v = EmbeddedFlagReferences.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    #[test]
    fn embedded_flag_references_resolves_nested_subcommand() {
        // `rivet schema show --format json` — the flag lives on the
        // nested `schema/show` path. The walker should resolve.
        let topics = vec![embedded_topic(
            "cli",
            "Run `rivet schema show sw-req --format json`.",
        )];
        let docs: Vec<DocFile> = Vec::new();
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let mut flags = BTreeMap::new();
        let mut show_flags = BTreeSet::new();
        show_flags.insert("format".to_string());
        flags.insert("schema/show".to_string(), show_flags);
        flags.insert("schema".to_string(), BTreeSet::new());
        let allow = BTreeSet::new();
        let ctx = embedded_ctx(&topics, "0.7.0", &flags, &allow, &docs, &subs, &embeds);
        let v = EmbeddedFlagReferences.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    #[test]
    fn embedded_flag_references_skips_unknown_subcommand() {
        // `rivet bogus --foo` — subcommand is unknown, so this is the
        // SubcommandReferences invariant's job, not ours.
        let topics = vec![embedded_topic("cli", "Run `rivet bogus --foo`.")];
        let docs: Vec<DocFile> = Vec::new();
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let flags = BTreeMap::new();
        let allow = BTreeSet::new();
        let ctx = embedded_ctx(&topics, "0.7.0", &flags, &allow, &docs, &subs, &embeds);
        let v = EmbeddedFlagReferences.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    // ── EmbeddedTodoMarkers ────────────────────────────────────────────

    #[test]
    fn embedded_todo_markers_flag_each_marker() {
        let topics = vec![embedded_topic(
            "schema/dev",
            "See docs/agent-pipelines.md (TODO) for the full spec.\n\
             FIXME: rewrite this section.\n\
             XXX hack: replace with a real example.",
        )];
        let docs: Vec<DocFile> = Vec::new();
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let flags = BTreeMap::new();
        let allow = BTreeSet::new();
        let ctx = embedded_ctx(&topics, "0.7.0", &flags, &allow, &docs, &subs, &embeds);
        let v = EmbeddedTodoMarkers.check(&ctx);
        assert_eq!(v.len(), 3, "got: {v:?}");
        let claims: Vec<&str> = v.iter().map(|x| x.claim.as_str()).collect();
        assert!(claims.iter().any(|c| c.contains("TODO")));
        assert!(claims.iter().any(|c| c.contains("FIXME")));
        assert!(claims.iter().any(|c| c.contains("XXX")));
    }

    #[test]
    fn embedded_todo_markers_pass_clean_topic() {
        let topics = vec![embedded_topic("clean", "All of this is fine. No markers.")];
        let docs: Vec<DocFile> = Vec::new();
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let flags = BTreeMap::new();
        let allow = BTreeSet::new();
        let ctx = embedded_ctx(&topics, "0.7.0", &flags, &allow, &docs, &subs, &embeds);
        let v = EmbeddedTodoMarkers.check(&ctx);
        assert!(v.is_empty(), "got: {v:?}");
    }

    #[test]
    fn embedded_invariants_disabled_without_topics() {
        // No topics provided — every embedded invariant is a no-op so
        // existing callers that don't populate the field still pass.
        let topics: Vec<EmbeddedTopic> = Vec::new();
        let docs: Vec<DocFile> = Vec::new();
        let subs = BTreeSet::new();
        let embeds = BTreeSet::new();
        let flags = BTreeMap::new();
        let allow = BTreeSet::new();
        let ctx = embedded_ctx(&topics, "0.7.0", &flags, &allow, &docs, &subs, &embeds);
        assert!(EmbeddedVersionLiterals.check(&ctx).is_empty());
        assert!(EmbeddedFlagReferences.check(&ctx).is_empty());
        assert!(EmbeddedTodoMarkers.check(&ctx).is_empty());
    }

    // ── Engine smoke ────────────────────────────────────────────────────

    #[test]
    fn run_all_merges_and_sorts() {
        let docs = vec![doc(
            "docs/foo.md",
            "rivet nonsense and schemas/missing.yaml",
        )];
        let subs = known_cmds(&["list"]);
        let embeds = BTreeSet::new();
        let tmp = tempfile::tempdir().unwrap();
        let ctx = ctx_with(tmp.path(), &docs, &subs, &embeds, "0.4.0");
        let invs = default_invariants();
        let rep = run_all(&ctx, &invs);
        assert!(rep.has_violations());
        // Sorted by (file, line, invariant).
        for w in rep.violations.windows(2) {
            assert!(w[0] <= w[1]);
        }
    }

    #[test]
    fn line_for_offset_correct() {
        let s = "a\nbb\nccc";
        assert_eq!(line_for_offset(s, 0), 1);
        assert_eq!(line_for_offset(s, 1), 1);
        assert_eq!(line_for_offset(s, 2), 2);
        assert_eq!(line_for_offset(s, 5), 3);
    }

    #[test]
    fn iter_code_blocks_finds_fences() {
        let s = "text\n```yaml\nfoo: 1\n```\nmore\n```rust\nfn x() {}\n```\n";
        let blocks = iter_code_blocks(s);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].0, "yaml");
        assert_eq!(blocks[1].0, "rust");
    }

    // ── ChangelogStructure (REQ-399) ────────────────────────────────────

    // rivet: verifies REQ-399
    #[test]
    fn changelog_duplicate_release_and_subsection_headings_are_violations() {
        let content = "# Changelog\n\n## [Unreleased]\n\n### Fixed\n- a\n\n### Added\n- b\n\n\
                       ### Fixed\n- c\n\n## [0.2.0] - 2026-01-02\n\n### Fixed\n- d\n\n\
                       ## [0.2.0] - 2026-01-01\n\n### Fixed\n- e\n";
        let v = changelog_structure_violations(Path::new("CHANGELOG.md"), content, |_| false);
        let lines: Vec<usize> = v.iter().map(|x| x.line).collect();
        assert_eq!(lines, vec![11, 19], "{v:#?}");
        assert!(
            v[0].reality
                .contains("already appears in this section at line 5")
        );
        assert!(v[1].reality.contains("already heads a section at line 14"));
        assert!(v.iter().all(|x| x.invariant == "ChangelogStructure"));
        // The same subsection name in DIFFERENT releases is fine.
        let ok = "## [0.2.0]\n### Fixed\n- a\n## [0.1.0]\n### Fixed\n- b\n";
        assert!(
            changelog_structure_violations(Path::new("CHANGELOG.md"), ok, |_| false).is_empty()
        );
        // A repeat inside a TAGGED section is the recorded history (rule 3
        // forbids editing it); a duplicate release heading is always reported.
        let v = changelog_structure_violations(Path::new("CHANGELOG.md"), content, |v| {
            v != "Unreleased"
        });
        assert_eq!(v.iter().map(|x| x.line).collect::<Vec<_>>(), vec![11, 19]);
        let v = changelog_structure_violations(Path::new("CHANGELOG.md"), content, |_| true);
        assert_eq!(v.iter().map(|x| x.line).collect::<Vec<_>>(), vec![19]);
    }

    // rivet: verifies REQ-399
    #[test]
    fn changelog_released_section_must_match_its_tag_but_closed_issues_may_be_added() {
        let tagged = "## [Unreleased]\n\n## [0.2.0] - d\n\nIntro.\n\n### Fixed\n- x\n\n## [0.1.0] - d\n\n- y\n";
        let at = |v: &str| (v == "0.2.0" || v == "0.1.0").then(|| tagged.to_string());
        let rel = Path::new("CHANGELOG.md");
        // Identical, and identical plus an inserted Closed-issues block: no drift.
        assert!(changelog_released_drift(rel, tagged, at).is_empty());
        let with_ci = tagged.replace(
            "Intro.\n\n### Fixed",
            "Intro.\n\n### Closed issues\n\n- **#1** — done\n\n### Fixed",
        );
        assert!(
            changelog_released_drift(rel, &with_ci, at).is_empty(),
            "the addendum is allowed"
        );
        // An entry that leaked into a released section is drift.
        let leaked = tagged.replace("- x\n", "- x\n- leaked from a later release\n");
        let v = changelog_released_drift(rel, &leaked, at);
        assert_eq!(v.len(), 1, "{v:#?}");
        assert_eq!(v[0].line, 3);
        assert!(
            v[0].reality
                .contains("differs from the same section at tag v0.2.0")
        );
        // One tag missing: that section is skipped, never guessed.
        let only_old = |v: &str| (v == "0.1.0").then(|| tagged.to_string());
        assert!(changelog_released_drift(rel, &leaked, only_old).is_empty());
        // NO tag resolvable at all: the check could not run, and says so.
        let v = changelog_released_drift(rel, &leaked, |_| None);
        assert_eq!(v.len(), 1, "{v:#?}");
        assert!(v[0].reality.contains("no release tag resolved"));
        // [Unreleased] is never compared.
        let unreleased_edit = tagged.replace("## [Unreleased]\n", "## [Unreleased]\n\n- new\n");
        assert!(changelog_released_drift(rel, &unreleased_edit, at).is_empty());
    }

    // rivet: verifies REQ-399
    /// Through the invariant itself: only a file named CHANGELOG.md is
    /// checked, and every violation carries the invariant's name.
    #[test]
    fn changelog_structure_checks_only_changelog_files() {
        let content = "## [Unreleased]\n\n### Fixed\n- a\n\n### Fixed\n- b\n";
        let docs = vec![doc("CHANGELOG.md", content), doc("docs/notes.md", content)];
        let root = std::env::temp_dir().join("rivet-changelog-structure-test-no-git");
        let (cmds, embeds) = (known_cmds(&[]), known_cmds(&[]));
        let ctx = ctx_with(&root, &docs, &cmds, &embeds, "0.0.0");
        let v = ChangelogStructure.check(&ctx);
        assert_eq!(v.len(), 1, "{v:#?}");
        assert_eq!(v[0].file, PathBuf::from("CHANGELOG.md"));
        assert_eq!(v[0].line, 6);
        assert_eq!(v[0].invariant, ChangelogStructure.name());
        assert_eq!(ChangelogStructure.name(), "ChangelogStructure");
    }

    // rivet: verifies REQ-399
    /// A tag lookup that resolves EVERY heading: `[Unreleased]` is still
    /// never compared, a repeated release heading is compared once, and a
    /// drifted LAST section reports its own line.
    #[test]
    fn changelog_drift_skips_unreleased_and_repeats_and_locates_the_last_section() {
        let tagged = "## [Unreleased]\n\n## [0.2.0]\n\n- x\n\n## [0.1.0]\n\n- y\n";
        let rel = Path::new("CHANGELOG.md");
        let always = |_: &str| Some(tagged.to_string());
        let unreleased_edit = tagged.replace("## [Unreleased]\n", "## [Unreleased]\n\n- new\n");
        assert!(changelog_released_drift(rel, &unreleased_edit, always).is_empty());
        let last_drift = tagged.replace("- y\n", "- y\n- leaked\n");
        let v = changelog_released_drift(rel, &last_drift, always);
        assert_eq!(v.len(), 1, "{v:#?}");
        assert_eq!(v[0].line, 7, "the drifted section is the last one");
        let repeated = format!("{last_drift}\n## [0.1.0]\n\n- again\n");
        let v = changelog_released_drift(rel, &repeated, always);
        assert_eq!(v.len(), 1, "a repeated heading is compared once: {v:#?}");
    }
}
