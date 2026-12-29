//! Generic YAML format adapter.
//!
//! Reads artifacts from YAML files using the canonical format:
//!
//! ```yaml
//! artifacts:
//!   - id: SWREQ-001
//!     type: sw-req
//!     title: Memory isolation
//!     description: ...
//!     status: approved
//!     tags: [safety]
//!     links:
//!       - type: derives-from
//!         target: SYSREQ-010
//!     fields:
//!       priority: must
//!       req-type: safety
//! ```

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

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Maximum allowed YAML file size (10 MB). Files exceeding this limit are
/// rejected before parsing to mitigate resource-exhaustion attacks (SSC-6).
pub(crate) const MAX_YAML_FILE_SIZE: u64 = 10 * 1024 * 1024;

use serde::Deserialize;

use crate::adapter::{Adapter, AdapterConfig, AdapterSource};
use crate::error::Error;
use crate::model::{Artifact, Link, Provenance};

pub struct GenericYamlAdapter {
    supported: Vec<String>,
    /// Whether a malformed *artifact* file encountered during a directory
    /// import emits a per-file `skipping <file>` WARN. Default `true`.
    /// `rivet validate` re-loads each source for the REQ-075 duplicate-id
    /// pass after `ProjectContext::load` already loaded+warned; that re-load
    /// uses a quiet adapter so the WARN isn't printed twice (REQ-157 / #406).
    warn_skips: bool,
}

impl GenericYamlAdapter {
    pub fn new() -> Self {
        Self {
            supported: vec![], // accepts all types
            warn_skips: true,
        }
    }

    /// Builder: set whether per-file skip WARNs are emitted (REQ-157 / #406).
    pub fn with_warn_skips(mut self, warn_skips: bool) -> Self {
        self.warn_skips = warn_skips;
        self
    }
}

impl Default for GenericYamlAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl Adapter for GenericYamlAdapter {
    fn id(&self) -> &str {
        "generic-yaml"
    }
    fn name(&self) -> &str {
        "Generic YAML Format"
    }
    fn supported_types(&self) -> &[String] {
        &self.supported
    }
    fn import(
        &self,
        source: &AdapterSource,
        _config: &AdapterConfig,
    ) -> Result<Vec<Artifact>, Error> {
        match source {
            AdapterSource::Path(path) => import_generic_file(path),
            AdapterSource::Directory(dir) => import_generic_directory(dir, self.warn_skips),
            AdapterSource::Bytes(bytes) => {
                let content = std::str::from_utf8(bytes)
                    .map_err(|e| Error::Adapter(format!("invalid UTF-8: {}", e)))?;
                parse_generic_yaml(content, None)
            }
        }
    }
    fn export(&self, artifacts: &[Artifact], _config: &AdapterConfig) -> Result<Vec<u8>, Error> {
        let file = GenericFile {
            artifacts: artifacts
                .iter()
                .map(|a| GenericArtifact {
                    id: a.id.clone(),
                    artifact_type: a.artifact_type.clone(),
                    title: a.title.clone(),
                    description: a.description.clone(),
                    status: a.status.clone(),
                    release: a.release.clone(),
                    tags: a.tags.clone(),
                    links: a.links.clone(),
                    fields: a.fields.clone(),
                    fields_per_variant: a.fields_per_variant.clone(),
                    provenance: a.provenance.clone(),
                    // Export writes the canonical `fields:` block only.
                    extra: BTreeMap::new(),
                })
                .collect(),
        };
        let yaml = rivet_yaml::to_string(&file)?;
        Ok(yaml.into_bytes())
    }
}

// `deny_unknown_fields` is deliberate: without it, typos like `artifact:`
// (singular) or `Artifacts:` (wrong case) silently deserialize to an empty
// `GenericFile`, and the offending top-level block becomes invisible to the
// trace graph. The YAML footgun fuzzer confirmed this class of bug.
#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct GenericFile {
    artifacts: Vec<GenericArtifact>,
}

// REQ-362: an artifact key this struct does not name is PRESERVED into
// `fields`, not discarded. serde's default was to drop it silently: REQ-277
// wrote `category`, `priority` and `upstream-ref` at the artifact's top level,
// and all three vanished with no diagnostic.
//
// Refusing (`deny_unknown_fields`, as `GenericFile` does one level up) was
// tried first and is worse. The spar external fixture writes `category` and
// `aadl-package` — both REQUIRED `aadl-component` fields — at the top level on
// every artifact, so refusal took that project from "two fields silently
// missing per artifact" to "external project loaded 0 artifacts". It is a
// writing convention in use, not a typo, and rivet's own CST path (`yaml_hir`)
// already promotes such keys into `fields`. Preserving makes the two parsers
// agree instead of disagreeing about where a field may be written.
//
// The loader preserves; the validator judges. A key that is not a schema field
// for the artifact's type still surfaces as `unknown-field`, and a typo of a
// REQUIRED key (`titel:`, `typ:`) still fails loudly as a missing field.
#[derive(Deserialize, serde::Serialize)]
struct GenericArtifact {
    id: String,
    #[serde(rename = "type")]
    artifact_type: String,
    title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    release: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    links: Vec<Link>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    fields: BTreeMap<String, rivet_yaml::Value>,
    #[serde(
        default,
        rename = "fields-per-variant",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    fields_per_variant: BTreeMap<String, BTreeMap<String, rivet_yaml::Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    provenance: Option<Provenance>,
    /// Every artifact key not named above. Merged into `fields` on load.
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    extra: BTreeMap<String, rivet_yaml::Value>,
}

/// Merge top-level domain keys into `fields`. The canonical `fields:` block
/// wins on a collision: it is the shape `rivet add` / `rivet modify` write, so
/// it is the more deliberate statement of the two.
fn merged_fields(
    mut fields: BTreeMap<String, rivet_yaml::Value>,
    extra: BTreeMap<String, rivet_yaml::Value>,
) -> BTreeMap<String, rivet_yaml::Value> {
    for (k, v) in extra {
        fields.entry(k).or_insert(v);
    }
    fields
}

pub fn parse_generic_yaml(content: &str, source: Option<&Path>) -> Result<Vec<Artifact>, Error> {
    let file: GenericFile = rivet_yaml::from_str(content)?;

    Ok(file
        .artifacts
        .into_iter()
        .map(|a| Artifact {
            id: a.id,
            artifact_type: a.artifact_type,
            title: a.title,
            description: a.description,
            status: a.status,
            release: a.release,
            tags: a.tags,
            links: a.links,
            fields: merged_fields(a.fields, a.extra),
            fields_per_variant: a.fields_per_variant,
            provenance: a.provenance,
            source_file: source.map(|p| p.to_path_buf()),
        })
        .collect())
}

fn import_generic_file(path: &Path) -> Result<Vec<Artifact>, Error> {
    let metadata =
        std::fs::metadata(path).map_err(|e| Error::Io(format!("{}: {}", path.display(), e)))?;
    if metadata.len() > MAX_YAML_FILE_SIZE {
        return Err(Error::Adapter(format!(
            "{}: file size {} bytes exceeds {} byte limit",
            path.display(),
            metadata.len(),
            MAX_YAML_FILE_SIZE
        )));
    }
    let content = std::fs::read_to_string(path)
        .map_err(|e| Error::Io(format!("{}: {}", path.display(), e)))?;
    parse_generic_yaml(&content, Some(path))
}

fn import_generic_directory(dir: &Path, warn_skips: bool) -> Result<Vec<Artifact>, Error> {
    let mut artifacts = Vec::new();
    let entries =
        std::fs::read_dir(dir).map_err(|e| Error::Io(format!("{}: {}", dir.display(), e)))?;

    for entry in entries {
        let entry = entry.map_err(|e| Error::Io(e.to_string()))?;
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|ext| ext == "yaml" || ext == "yml")
        {
            match import_generic_file(&path) {
                Ok(arts) => artifacts.extend(arts),
                Err(e) => {
                    // REQ-062 / #353: only a *malformed artifact file*
                    // (SkipKind::ParseError) is a real problem worth a
                    // per-command WARN. Legitimate non-artifact YAML living
                    // under the source path — bindings.yaml,
                    // feature-model.yaml, variants/*.yaml — classifies as
                    // NotArtifactFile and is skipped silently; warning on it
                    // every single command is pure noise that buries the
                    // signal. `rivet validate` still re-scans and surfaces the
                    // ParseError case as a hard `artifact-parse-error`
                    // diagnostic, so suppressing the noisy case loses nothing.
                    //
                    // REQ-157 / #406: `warn_skips` is false when this is the
                    // validate duplicate-id re-scan (the source was already
                    // loaded+warned once), so the WARN isn't printed twice.
                    // #808: NearMissKey ALSO surfaces here — a
                    // top-level `requirements:` file that yields zero
                    // artifacts is exactly the silent-empty-load
                    // reproducer. `validate` re-scans and emits a
                    // structured diagnostic, but a live WARN keeps the
                    // enumeration-command view honest too.
                    let surface = std::fs::read_to_string(&path)
                        .map(|c| {
                            let kind = classify_skip(&c);
                            matches!(kind, SkipKind::ParseError | SkipKind::NearMissKey(_))
                        })
                        .unwrap_or(true); // unreadable -> surface it
                    if warn_skips && surface {
                        log::warn!("skipping {}: {}", path.display(), e);
                    }
                }
            }
        } else if path.is_dir() {
            artifacts.extend(import_generic_directory(&path, warn_skips)?);
        }
    }

    Ok(artifacts)
}

/// Why a YAML file under a `generic`/`generic-yaml` source path was not
/// loaded as an artifact list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipKind {
    /// The file looks like it was *meant* to be an artifact file but is
    /// malformed (not valid YAML, a broken `artifacts:` list, or an
    /// artifact written without the `artifacts:` wrapper). This is a
    /// user-facing error (F2a).
    ParseError,
    /// The file is legitimate non-artifact YAML that happens to live under
    /// the `artifacts/` source path (e.g. `bindings.yaml`,
    /// `feature-model.yaml`, `variants/*.yaml`). It is skipped silently
    /// with no diagnostic (F2b).
    NotArtifactFile,
    /// #808: a file whose only top-level key is a plausible near-miss
    /// for `artifacts:` (e.g. `requirements:`, `features:`). Not a parse
    /// error — the YAML is well-formed and it may be a legitimate
    /// non-artifact file — but loud enough that a config typo cannot
    /// silently yield an empty load. Carries the offending key name so
    /// the diagnostic can name it.
    NearMissKey(String),
}

/// A YAML file that `import_generic_file` declined to load, together with
/// the classification of *why* (see [`SkipKind`]).
#[derive(Debug, Clone)]
pub struct SkippedFile {
    /// Path to the file that failed to import.
    pub path: PathBuf,
    /// Human-readable reason (the underlying parse/IO error message).
    pub reason: String,
    /// Whether this is a malformed artifact file (`ParseError`) or
    /// legitimate non-artifact YAML (`NotArtifactFile`).
    pub kind: SkipKind,
}

/// True when `key` is not `artifacts` but is within edit distance 2 of
/// it, ignoring ASCII case: the generic-yaml root key mistyped. Shared by
/// `classify_skip` (the CLI's `artifact-root-key-near-miss` warning) and
/// the HIR's extraction diagnostic so the two never disagree.
pub fn is_artifacts_key_near_miss(key: &str) -> bool {
    key != "artifacts" && crate::commits::levenshtein(&key.to_ascii_lowercase(), "artifacts") <= 2
}

/// Classify a `.yaml`/`.yml` file that failed `import_generic_file`.
///
/// Re-parses the raw content as a generic `rivet_yaml::Value` and applies
/// the REQ-062 classification rule:
///
/// 1. Not valid YAML at all -> [`SkipKind::ParseError`] (F2a).
/// 2. Top-level mapping has an `artifacts` key -> [`SkipKind::ParseError`]
///    (a malformed artifacts list).
/// 3. Top-level mapping has BOTH `id` and `type` keys ->
///    [`SkipKind::ParseError`] (an artifact written without the
///    `artifacts:` wrapper — the exact F2a reproducer). A top-level key
///    that misspells `artifacts` (see [`is_artifacts_key_near_miss`]) or,
///    in a single-key file, names an artifact family (`requirements:`)
///    -> [`SkipKind::NearMissKey`].
/// 4. A list whose own entries carry `id`, `type` and `title` ->
///    [`SkipKind::ParseError`] (the `artifacts:` key was lost, #1328).
/// 5. Anything else -> [`SkipKind::NotArtifactFile`] (F2b — skip silently).
fn classify_skip(content: &str) -> SkipKind {
    let value: rivet_yaml::Value = match rivet_yaml::from_str(content) {
        Ok(v) => v,
        // Case 1: not valid YAML at all.
        Err(_) => return SkipKind::ParseError,
    };
    // Artifacts without the `artifacts:` key above them, for example after two
    // writers raced (#1328): a list whose own entries carry `id`, `type`
    // and `title`. `id` and `type` alone are common in other data.
    if let rivet_yaml::Value::Sequence(items) = &value {
        let is_artifact =
            |v: &rivet_yaml::Value| ["id", "type", "title"].iter().all(|k| v.get(*k).is_some());
        if items.iter().any(is_artifact) {
            return SkipKind::ParseError;
        }
    }
    if let rivet_yaml::Value::Mapping(map) = value {
        let has_key = |k: &str| map.contains_key(rivet_yaml::Value::String(k.to_string()));
        // Case 2: a top-level `artifacts:` key means this was intended as
        // an artifact-list file; if `import_generic_file` rejected it, the
        // list itself is malformed.
        if has_key("artifacts") {
            return SkipKind::ParseError;
        }
        // Case 3: both `id` and `type` at top level — an artifact written
        // without the required `artifacts:` wrapper.
        if has_key("id") && has_key("type") {
            return SkipKind::ParseError;
        }
        // Case 3a: a misspelling of `artifacts` itself (`artifcats:`,
        // `artefacts:`, `artifact:`). Checked for every top-level key, not
        // only single-key files: the misspelling is the intended list key
        // whatever else the file holds. Found by the yaml_footguns fuzz
        // target on main 08db01fd, after #808's list (case 3b) missed it.
        for (k, _) in &map {
            if let rivet_yaml::Value::String(k) = k {
                if is_artifacts_key_near_miss(k) {
                    return SkipKind::NearMissKey(k.clone());
                }
            }
        }
        // Case 3b (#808): a single top-level key that reads like a
        // plural artifact-type name is a strong "did you mean
        // `artifacts:`?" signal. Names covered are the ones a user
        // would most plausibly type when authoring an artifact file —
        // matches the wording in the issue reproducer (`requirements:`)
        // plus the other common plural nouns for artifact families.
        if map.len() == 1 {
            for k in [
                "requirements",
                "requirement",
                "features",
                "feature",
                "designs",
                "design",
                "decisions",
                "design_decisions",
                "design-decisions",
                "tests",
                "test",
                "verifications",
                "verification",
            ] {
                if has_key(k) {
                    return SkipKind::NearMissKey(k.to_string());
                }
            }
        }
    }
    // Case 4: legitimate non-artifact YAML (mapping without the artifact
    // signals, a list, or a scalar).
    SkipKind::NotArtifactFile
}

/// Recursively collect `.yaml`/`.yml` file paths under `dir`, mirroring the
/// directory walk in [`import_generic_directory`].
fn collect_yaml_paths(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|ext| ext == "yaml" || ext == "yml")
        {
            out.push(path);
        } else if path.is_dir() {
            collect_yaml_paths(&path, out);
        }
    }
}

/// Walk `dir` exactly like [`import_generic_directory`] and report every
/// `.yaml`/`.yml` file that fails `import_generic_file`, classified per the
/// REQ-062 rule (see [`classify_skip`]).
///
/// Well-formed artifact files produce no entry. The returned vec is the
/// missing diagnostic signal: without it, malformed artifact files were
/// swallowed to a stderr `log::warn!` and `rivet validate` reported a green
/// PASS over an empty load.
pub fn scan_skipped_files(dir: &Path) -> Vec<SkippedFile> {
    let mut paths = Vec::new();
    collect_yaml_paths(dir, &mut paths);
    let mut skipped = Vec::new();
    for path in paths {
        match import_generic_file(&path) {
            Ok(_) => {}
            Err(e) => {
                let reason = e.to_string();
                let kind = match std::fs::read_to_string(&path) {
                    Ok(content) => classify_skip(&content),
                    // Couldn't even read the file (IO error / non-UTF-8) —
                    // treat as a parse error so it surfaces.
                    Err(_) => SkipKind::ParseError,
                };
                skipped.push(SkippedFile { path, reason, kind });
            }
        }
    }
    skipped
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    // ── REQ-362: an artifact key the loader does not recognise must not vanish ──
    //
    // serde silently discarded any artifact key `GenericArtifact` did not name.
    // REQ-277's top-level `category` / `priority` / `upstream-ref` vanished, and
    // so did the spar external fixture's `category` and `aadl-package` — both
    // REQUIRED `aadl-component` fields — on every artifact. The chosen fix is to
    // PRESERVE such keys into `fields`, matching rivet's CST path. Refusing was
    // tried first: it took the spar external from two fields missing per
    // artifact to 0 artifacts loaded.

    const CANONICAL: &str = "artifacts:\n  - id: R-1\n    type: requirement\n    title: t\n    fields:\n      priority: should\n";

    /// Control: the canonical shape still loads with the field intact.
    #[test]
    fn canonical_fields_nesting_loads_with_the_value_intact() {
        let arts = parse_generic_yaml(CANONICAL, None).expect("canonical shape must load");
        assert_eq!(arts.len(), 1);
        assert_eq!(
            arts[0].fields.get("priority").and_then(|v| v.as_str()),
            Some("should")
        );
    }

    // rivet: verifies REQ-362
    #[test]
    fn a_top_level_domain_key_is_preserved_into_fields_not_dropped() {
        let top = "artifacts:\n  - id: R-1\n    type: requirement\n    title: t\n    priority: should\n    upstream-ref: https://example.com/1\n";
        let arts = parse_generic_yaml(top, None).expect("must load");
        assert_eq!(
            arts[0].fields.get("priority").and_then(|v| v.as_str()),
            Some("should"),
            "a top-level `priority:` must land in fields, got {:?}",
            arts[0].fields
        );
        assert_eq!(
            arts[0].fields.get("upstream-ref").and_then(|v| v.as_str()),
            Some("https://example.com/1")
        );
    }

    /// The two shapes must produce the SAME artifact. This is the property that
    /// makes REQ-277 stop diverging between the serde and CST paths.
    #[test]
    fn top_level_and_nested_forms_load_identically() {
        let top =
            "artifacts:\n  - id: R-1\n    type: requirement\n    title: t\n    priority: should\n";
        let a = parse_generic_yaml(top, None).unwrap();
        let b = parse_generic_yaml(CANONICAL, None).unwrap();
        assert_eq!(a[0].fields, b[0].fields);
    }

    /// On a collision the canonical `fields:` block wins. It is what `rivet add`
    /// and `rivet modify` write, so it is the more deliberate of the two.
    #[test]
    fn the_canonical_fields_block_wins_a_collision() {
        let both = "artifacts:\n  - id: R-1\n    type: requirement\n    title: t\n    priority: top\n    fields:\n      priority: nested\n";
        let arts = parse_generic_yaml(both, None).unwrap();
        assert_eq!(
            arts[0].fields.get("priority").and_then(|v| v.as_str()),
            Some("nested")
        );
    }

    /// A typo of an OPTIONAL key is preserved where it can be seen — in `fields`,
    /// where `validate` reports it as `unknown-field` — instead of vanishing.
    #[test]
    fn a_typo_of_an_optional_key_is_preserved_not_dropped() {
        let typo =
            "artifacts:\n  - id: R-1\n    type: requirement\n    title: t\n    staus: draft\n";
        let arts = parse_generic_yaml(typo, None).unwrap();
        assert_eq!(
            arts[0].status, None,
            "the typo must not be read as `status`"
        );
        assert_eq!(
            arts[0].fields.get("staus").and_then(|v| v.as_str()),
            Some("draft"),
            "the typo'd key must be preserved, not silently dropped"
        );
    }

    /// A typo of a REQUIRED key still fails loudly — preservation must not
    /// weaken that.
    #[test]
    fn a_typo_of_a_required_key_still_fails() {
        let typo = "artifacts:\n  - id: R-1\n    type: requirement\n    titel: t\n";
        let err = parse_generic_yaml(typo, None)
            .expect_err("a missing required `title` must still be an error")
            .to_string();
        assert!(err.contains("title"), "must name the missing key: {err}");
    }

    /// REQ-062 / F2: genuinely corrupt YAML (not even parseable) is a
    /// ParseError; a bare list / scalar with no artifact signal is not.
    /// Complements `scan_skipped_files_classifies_malformed_vs_non_artifact`
    /// which covers the directory-walk + the `id`+`type` and `bindings`
    /// cases.
    ///
    /// rivet: verifies REQ-062
    #[test]
    fn classify_skip_treats_corrupt_yaml_as_parse_error() {
        assert_eq!(classify_skip("{[unbalanced: yaml"), SkipKind::ParseError);
        // A bare list / scalar with no artifact signal is not an error.
        assert_eq!(
            classify_skip("- just\n- a\n- list\n"),
            SkipKind::NotArtifactFile
        );
        // #1328: artifacts whose `artifacts:` key was lost.
        assert_eq!(
            classify_skip("  - id: REQ-1\n    type: requirement\n    title: t\n"),
            SkipKind::ParseError
        );
        // Other data that happens to have an id and a type.
        assert_eq!(
            classify_skip("- id: s1\n  type: temperature\n"),
            SkipKind::NotArtifactFile
        );
    }

    /// A misspelled `artifacts:` root key is a near miss, whatever else
    /// the file holds; unrelated keys and the correct key are not. The
    /// first case is the yaml_footguns fuzz crash on main 08db01fd.
    ///
    /// rivet: verifies REQ-294
    #[test]
    fn classify_skip_flags_misspelled_artifacts_key() {
        assert_eq!(
            classify_skip("artifcats:\n  - id: REQ-001\n    type: requirement\n"),
            SkipKind::NearMissKey("artifcats".into())
        );
        assert_eq!(
            classify_skip("meta: x\nArtefacts:\n  - id: REQ-001\n"),
            SkipKind::NearMissKey("Artefacts".into())
        );
        for key in ["artifact", "artifacts_", "artifcts", "Artifacts"] {
            assert!(is_artifacts_key_near_miss(key), "{key} must be a near miss");
        }
        for key in [
            "artifacts",
            "bindings",
            "schemas",
            "artifact-ids",
            "metadata",
        ] {
            assert!(
                !is_artifacts_key_near_miss(key),
                "{key} must not be a near miss"
            );
        }
        assert_eq!(
            classify_skip("bindings:\n  - a\n"),
            SkipKind::NotArtifactFile
        );
    }

    #[test]
    fn rejects_oversized_yaml_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("huge.yaml");
        {
            let mut f = std::fs::File::create(&path).unwrap();
            // Write a file slightly over the 10 MB limit
            let buf = vec![b'#'; (MAX_YAML_FILE_SIZE as usize) + 1];
            f.write_all(&buf).unwrap();
        }
        let err = import_generic_file(&path).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("exceeds"),
            "expected size-limit error, got: {msg}"
        );
    }

    /// When a file has both a correct `artifacts:` key AND a typo-ed
    /// companion key, `serde_yaml` without `deny_unknown_fields` would
    /// silently drop the typo-ed key — losing any artifacts the user
    /// accidentally placed there. Discovered by the YAML footgun fuzzer.
    ///
    /// rivet: fixes REQ-004 verifies REQ-010
    #[test]
    fn typo_companion_key_produces_parse_error() {
        // Both keys at top level: `artifacts:` is valid but `artifact:`
        // (singular typo) contains artifacts the user meant to include.
        // Without deny_unknown_fields, this parses Ok and the typo'd
        // block is invisible.
        let yaml = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: Valid entry
artifact:
  - id: REQ-002
    type: requirement
    title: Typo'd entry
";
        let result = parse_generic_yaml(yaml, None);
        assert!(
            result.is_err(),
            "parse must fail on unknown top-level key 'artifact'; got Ok({:?})",
            result.as_ref().ok()
        );
        let msg = result.unwrap_err().to_string();
        assert!(
            msg.contains("artifact") || msg.contains("unknown field"),
            "error message should mention the offending key, got: {msg}"
        );
    }

    /// A file with `Artifacts:` (wrong case) alongside `artifacts:`.
    ///
    /// rivet: fixes REQ-004 verifies REQ-010
    #[test]
    fn capitalized_artifacts_companion_key_produces_parse_error() {
        let yaml = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: Valid entry
Artifacts:
  - id: REQ-002
    type: requirement
    title: Wrong-case typo
";
        let result = parse_generic_yaml(yaml, None);
        assert!(
            result.is_err(),
            "parse must fail on wrong-case top-level key 'Artifacts'; got Ok({:?})",
            result.as_ref().ok()
        );
    }

    /// `scan_skipped_files` must distinguish a malformed artifact file
    /// (F2a — top-level `id:`/`type:` without the `artifacts:` wrapper)
    /// from legitimate non-artifact YAML (F2b — a `bindings:` file), and
    /// must produce no entry at all for a well-formed `artifacts:` file.
    ///
    /// rivet: implements REQ-004 verifies REQ-062
    #[test]
    fn scan_skipped_files_classifies_malformed_vs_non_artifact() {
        let dir = tempfile::tempdir().unwrap();

        // F2a: an artifact written WITHOUT the `artifacts:` wrapper.
        let malformed = dir.path().join("malformed.yaml");
        std::fs::write(
            &malformed,
            "id: REQ-001\ntype: requirement\ntitle: Orphan artifact\n",
        )
        .unwrap();

        // F2b: legitimate non-artifact YAML living under the source path.
        let bindings = dir.path().join("bindings.yaml");
        std::fs::write(&bindings, "bindings:\n  - core\n  - dashboard\n").unwrap();

        // Well-formed artifact file — must produce no skip entry.
        let good = dir.path().join("requirements.yaml");
        std::fs::write(
            &good,
            "artifacts:\n  - id: REQ-002\n    type: requirement\n    title: Valid\n",
        )
        .unwrap();

        let skipped = scan_skipped_files(dir.path());

        let malformed_entry = skipped
            .iter()
            .find(|s| s.path == malformed)
            .expect("malformed.yaml must be reported as skipped");
        assert_eq!(
            malformed_entry.kind,
            SkipKind::ParseError,
            "an artifact without the `artifacts:` wrapper is F2a (ParseError)"
        );

        let bindings_entry = skipped
            .iter()
            .find(|s| s.path == bindings)
            .expect("bindings.yaml must be reported as skipped");
        assert_eq!(
            bindings_entry.kind,
            SkipKind::NotArtifactFile,
            "a `bindings:` file is legitimate non-artifact YAML (F2b)"
        );

        assert!(
            !skipped.iter().any(|s| s.path == good),
            "a well-formed `artifacts:` file must produce no skip entry"
        );
    }

    /// #353: a directory import must load the well-formed artifact files and
    /// skip BOTH a legitimate non-artifact file (`bindings.yaml`,
    /// NotArtifactFile — skipped silently, no WARN) and a malformed artifact
    /// file (ParseError — skipped here, but surfaced by `validate`'s re-scan)
    /// without erroring the whole load. This pins the load-path classification
    /// that gates the per-command WARN: only ParseError warrants a WARN; the
    /// NotArtifactFile case is expected and silent.
    ///
    /// rivet: verifies REQ-062
    #[test]
    fn import_directory_loads_valid_and_skips_both_skip_kinds() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("requirements.yaml"),
            "artifacts:\n  - id: REQ-1\n    type: requirement\n    title: Valid\n",
        )
        .unwrap();
        // NotArtifactFile — must be classified as such (silent skip).
        let bindings = dir.path().join("bindings.yaml");
        std::fs::write(&bindings, "bindings:\n  - core\n").unwrap();
        // ParseError — `artifacts:` plus an unknown sibling top-level key.
        let trace = dir.path().join("traceability.yaml");
        std::fs::write(
            &trace,
            "loss-coverage:\n  - loss: L-1\nartifacts:\n  - id: REQ-2\n    type: requirement\n    title: Dropped\n",
        )
        .unwrap();

        let arts =
            import_generic_directory(dir.path(), true).expect("directory import must not error");
        let ids: Vec<&str> = arts.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["REQ-1"],
            "only the well-formed artifact file loads; both skipped files are excluded"
        );

        // The two skipped files classify into the two distinct kinds — the
        // load-path WARN suppression keys off exactly this distinction.
        assert_eq!(
            classify_skip(&std::fs::read_to_string(&bindings).unwrap()),
            SkipKind::NotArtifactFile,
            "bindings.yaml is expected non-artifact YAML — silent skip"
        );
        assert_eq!(
            classify_skip(&std::fs::read_to_string(&trace).unwrap()),
            SkipKind::ParseError,
            "an `artifacts:` file with an unknown sibling key is a malformed artifact file"
        );
    }
}
