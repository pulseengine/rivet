//! Mutation operations for artifacts.
//!
//! All mutations are schema-validated **before** any file write (DD-028).
//! This module provides:
//! - `next_id`: compute the next sequential ID for a given prefix
//! - `validate_add`: validate a new artifact against the schema
//! - `validate_link`: validate a link addition against the schema
//! - `validate_modify`: validate field modifications against the schema
//!
//! YAML file manipulation is delegated to [`crate::yaml_edit`].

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

use std::path::{Path, PathBuf};

use crate::error::Error;
use crate::links::LinkGraph;
use crate::model::{Artifact, Link, Provenance};
use crate::schema::Schema;
use crate::store::Store;

// ── ID generation ────────────────────────────────────────────────────────

/// Derive the ID prefix for an artifact type by inspecting existing artifacts
/// in the store.
///
/// Scans all artifacts of the given type, extracts the prefix from their IDs
/// (the part before the last `-NNN` numeric suffix), and returns the first
/// consistent prefix found.
///
/// **Fallback:** if the store has no artifacts of this type, generates a prefix
/// by uppercasing the type name and stripping hyphens (e.g. `"sw-req"` becomes
/// `"SWREQ"`).
pub fn prefix_for_type(artifact_type: &str, store: &Store) -> String {
    // Scan existing artifacts of this type to learn the prefix convention.
    for id_str in store.by_type(artifact_type) {
        if let Some(dash_pos) = id_str.rfind('-') {
            let prefix = &id_str[..dash_pos];
            let suffix = &id_str[dash_pos + 1..];
            // Verify the suffix is purely numeric (i.e. this is a PREFIX-NNN id).
            if !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_digit()) {
                return prefix.to_string();
            }
        }
    }

    // Fallback: uppercase the type name with hyphens removed.
    artifact_type
        .split('-')
        .flat_map(|seg| seg.chars())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Scan the store for the highest numeric suffix with the given prefix and
/// return the next ID. E.g. if `REQ-031` exists, returns `REQ-032`.
///
/// The prefix should NOT include the trailing dash — it is added automatically.
pub fn next_id(store: &Store, prefix: &str) -> String {
    next_id_considering(store, prefix, std::iter::empty::<&str>())
}

/// Like [`next_id`], but also considers a set of externally-claimed IDs when
/// picking the next free number — IDs that are *not* in the working-tree store
/// but have nonetheless been burned (e.g. claimed by an open PR/branch or by a
/// commit that was later reverted). Issue #479: scanning only the local store
/// hands out IDs already live elsewhere, producing two artifacts with the same
/// ID. The caller (the CLI) supplies the burned IDs from git history; core
/// stays IO-free.
///
/// `extra_ids` may contain IDs of any prefix and any shape; only those matching
/// `{prefix}-{number}` contribute. The returned ID's zero-pad width is still
/// derived from the *store* (the project's own convention), falling back to the
/// width seen among the extra IDs, then to 3.
pub fn next_id_considering<I, S>(store: &Store, prefix: &str, extra_ids: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let dash_prefix = format!("{prefix}-");

    let parse_num = |id: &str| -> Option<(u32, usize)> {
        id.strip_prefix(&dash_prefix)
            .and_then(|suffix| suffix.parse::<u32>().ok().map(|n| (n, suffix.len())))
    };

    let mut max_num: u32 = 0;
    // Width is taken from the store's own IDs first (the project convention).
    let mut store_width: Option<usize> = None;
    for artifact in store.iter() {
        if let Some((n, w)) = parse_num(&artifact.id) {
            max_num = max_num.max(n);
            store_width = Some(store_width.map_or(w, |cur: usize| cur.max(w)));
        }
    }

    // Burned IDs raise the floor but only contribute width if the store had none.
    let mut extra_width: Option<usize> = None;
    for id in extra_ids {
        if let Some((n, w)) = parse_num(id.as_ref()) {
            max_num = max_num.max(n);
            extra_width = Some(extra_width.map_or(w, |cur: usize| cur.max(w)));
        }
    }

    let next = max_num + 1;
    let width = store_width.or(extra_width).unwrap_or(3);
    format!("{prefix}-{next:0>width$}")
}

// ── Validation ──────────────────────────────────────────────────────────

/// Validate that a new artifact can be added to the store.
pub fn validate_add(artifact: &Artifact, store: &Store, schema: &Schema) -> Result<(), Error> {
    // Type must exist in schema
    let type_def = schema
        .artifact_type(&artifact.artifact_type)
        .ok_or_else(|| {
            Error::Validation(format!(
                "unknown artifact type '{}'",
                artifact.artifact_type
            ))
        })?;

    // ID must not already exist
    if store.contains(&artifact.id) {
        return Err(Error::Validation(format!(
            "artifact ID '{}' already exists",
            artifact.id
        )));
    }

    // Check required fields
    for field in &type_def.fields {
        if field.required && !artifact.fields.contains_key(&field.name) {
            let has_base = match field.name.as_str() {
                "description" => artifact.description.is_some(),
                "status" => artifact.status.is_some(),
                _ => false,
            };
            if !has_base {
                return Err(Error::Validation(format!(
                    "missing required field '{}' for type '{}'",
                    field.name, artifact.artifact_type
                )));
            }
        }
    }

    // Check allowed values
    for field in &type_def.fields {
        if let Some(allowed) = &field.allowed_values {
            if let Some(value) = artifact.fields.get(&field.name) {
                if let Some(s) = value.as_str() {
                    if !allowed.contains(&s.to_string()) {
                        return Err(Error::Validation(format!(
                            "field '{}' has value '{}', allowed: {:?}",
                            field.name, s, allowed
                        )));
                    }
                }
            }
        }
    }

    // Check status against the declared enum (REQ-135). `status` is a base
    // field; when the schema declares `allowed-values` on it, reject values
    // outside the set at mutation time (so a typo never reaches a file).
    if let Some(status) = artifact.status.as_deref() {
        check_status_allowed(status, &artifact.artifact_type, schema)?;
    }

    // Validate link types
    for link in &artifact.links {
        if schema.link_type(&link.link_type).is_none() {
            return Err(Error::Validation(format!(
                "unknown link type '{}'",
                link.link_type
            )));
        }
    }

    Ok(())
}

/// Validate that a link can be added.
///
/// External targets (IDs containing `:`, e.g. `meld:SH-1`) are accepted even
/// when they are not present in the store, because the external repository may
/// not be cached locally.  When the external artifact *is* loaded in the store
/// (prefixed), the normal duplicate-link check still applies.
pub fn validate_link(
    source_id: &str,
    link_type: &str,
    target_id: &str,
    store: &Store,
    schema: &Schema,
) -> Result<(), Error> {
    // Source must exist (always local)
    if !store.contains(source_id) {
        return Err(Error::Validation(format!(
            "source artifact '{}' does not exist",
            source_id
        )));
    }

    // Target must exist — but external refs (containing ':') are allowed even
    // when the external repo is not loaded, since the remote artifacts may not
    // be cached.
    let target_is_external = target_id.contains(':');
    if !store.contains(target_id) && !target_is_external {
        return Err(Error::Validation(format!(
            "target artifact '{}' does not exist",
            target_id
        )));
    }

    // Link type must exist in schema
    if schema.link_type(link_type).is_none() {
        return Err(Error::Validation(format!(
            "unknown link type '{}'",
            link_type
        )));
    }

    // Check for duplicate link
    let Some(source) = store.get(source_id) else {
        return Err(Error::Validation(format!(
            "source artifact '{}' not found in store",
            source_id
        )));
    };
    if source
        .links
        .iter()
        .any(|l| l.link_type == link_type && l.target == target_id)
    {
        return Err(Error::Validation(format!(
            "link '{} -> {} ({})'  already exists",
            source_id, target_id, link_type
        )));
    }

    Ok(())
}

/// Validate that an unlink operation is valid.
pub fn validate_unlink(
    source_id: &str,
    link_type: &str,
    target_id: &str,
    store: &Store,
) -> Result<(), Error> {
    let source = store.get(source_id).ok_or_else(|| {
        Error::Validation(format!("source artifact '{}' does not exist", source_id))
    })?;

    if !source
        .links
        .iter()
        .any(|l| l.link_type == link_type && l.target == target_id)
    {
        return Err(Error::Validation(format!(
            "no link '{} -> {} ({})' found",
            source_id, target_id, link_type
        )));
    }

    Ok(())
}

/// Reserved top-level artifact keys that must never be written via `set_fields`.
///
/// These live at the top level of an artifact mapping (not under `fields:`)
/// and each has a dedicated path: base struct members (`id`, `type`, `title`,
/// `description`, `status`, `tags`, `links`), the domain `fields:` sub-map
/// itself, `provenance:` metadata, and the `source-file:` loader hint.
///
/// If a caller passes one of these through `set_fields`, `validate_modify`
/// returns an error rather than silently nesting it under `fields:` (which
/// would corrupt the artifact shape) or emitting an unquoted top-level scalar
/// whose content (backticks, newlines) could break YAML parsing.
pub const RESERVED_TOP_LEVEL_KEYS: &[&str] = &[
    "id",
    "type",
    "title",
    "description",
    "status",
    "release",
    "tags",
    "links",
    "fields",
    "provenance",
    "source-file",
];

/// Parameters for a modify operation.
///
/// `set_fields` targets the **domain `fields:` sub-map only**. Top-level
/// metadata (title, status, description, ...) has dedicated setters to
/// avoid ambiguity and to enable value-type-specific YAML emission.
#[derive(Debug, Default)]
pub struct ModifyParams {
    pub set_status: Option<String>,
    /// Set the top-level `release:` scope (e.g. "v0.21.0"). First-class
    /// release-planning dimension (#516).
    pub set_release: Option<String>,
    pub set_title: Option<String>,
    /// Set the top-level `description:` of the artifact.
    ///
    /// Values are emitted with YAML-safe quoting — newlines trigger a
    /// block-literal scalar, special characters trigger a double-quoted
    /// scalar. See [`crate::yaml_edit`] for the emitter.
    pub set_description: Option<String>,
    pub add_tags: Vec<String>,
    pub remove_tags: Vec<String>,
    /// Domain-specific fields under the artifact's `fields:` map.
    ///
    /// Keys must not collide with [`RESERVED_TOP_LEVEL_KEYS`]; use
    /// `set_title`, `set_status`, `set_description`, `add_tags`, etc. for
    /// those instead. Validated by [`validate_modify`].
    pub set_fields: Vec<(String, String)>,
}

/// Validate that a modify operation is valid.
/// REQ-385 / #1008: the YAML scalar a `set_fields` value must be written as,
/// given the type the schema declares for that field on `artifact_type`.
///
/// `Ok(Some(s))` — the field is declared with a non-string structural type
/// (`boolean`/`bool`, `integer`, `number`, `mapping`, `sequence`/`list`, or
/// a parameterised `list<...>`); `s` is the canonical form (`true`, `42`,
/// `1.5`, `{k: v}`, `[a, b]`) to write UNQUOTED so it parses back as that
/// type. `Ok(None)` — any other declared type (string et al.), or no
/// declaration: the value is a string and is quoted as before.
///
/// Without this, `--set-field backlog=true` wrote `backlog: "true"` — a
/// string — and `exempt-when-field`, which only honours a boolean `true`,
/// silently did not apply. The same shape bit `type: mapping` fields on
/// `ordeal-certificate` (#1021): `--field 'produced-by={name: X, version: Y}'`
/// was stored as the quoted string literal.
///
/// # Errors
/// [`Error::Validation`] when the value does not parse as the declared type,
/// naming the field, the type and the value.
pub fn typed_field_scalar(
    schema: &Schema,
    artifact_type: &str,
    key: &str,
    value: &str,
) -> Result<Option<String>, Error> {
    // The type's own declaration wins; a base field (declared in
    // `common.yaml`, valid on every type, like the clause-discharge fields of
    // #838) is typed the same way, or `discharged-clauses=[1, 2]` would be
    // written as the quoted string `"[1, 2]"`.
    let Some(field) = schema
        .artifact_type(artifact_type)
        .and_then(|t| t.fields.iter().find(|f| f.name == key))
        .or_else(|| schema.base_fields.iter().find(|f| f.name == key))
    else {
        return Ok(None);
    };
    let v = value.trim();
    let bad = |what: &str| {
        Error::Validation(format!(
            "field '{key}' is declared {} for type '{artifact_type}'; '{value}' is not {what}",
            field.field_type
        ))
    };
    // Parse the CLI value as YAML and require it to decode to the declared
    // structural shape. The returned `String` is the raw trimmed input: it
    // is written unquoted by `yaml_edit`, so a flow scalar like
    // `{name: X, version: Y}` or `[a, b, c]` lands as a real mapping or
    // sequence on disk — not the quoted string literal #1021 reported.
    let parse_structured = |what: &str| -> Result<rivet_yaml::Value, Error> {
        rivet_yaml::from_str::<rivet_yaml::Value>(v).map_err(|_| bad(what))
    };
    let ft = field.field_type.as_str();
    match ft {
        "boolean" | "bool" => match v {
            "true" | "false" => Ok(Some(v.to_string())),
            _ => Err(bad("a boolean (use true or false)")),
        },
        "integer" => v
            .parse::<i64>()
            .map(|n| Some(n.to_string()))
            .map_err(|_| bad("an integer")),
        "number" => match v.parse::<f64>() {
            Ok(n) if n.is_finite() => Ok(Some(v.to_string())),
            _ => Err(bad("a finite number")),
        },
        "mapping" => match parse_structured("a YAML mapping (use flow syntax: {k: v, k: v})")? {
            rivet_yaml::Value::Mapping(_) => Ok(Some(v.to_string())),
            _ => Err(bad("a YAML mapping (use flow syntax: {k: v, k: v})")),
        },
        _ if ft == "sequence" || ft == "list" || ft.starts_with("list<") => {
            let what = "a YAML sequence (use flow syntax: [a, b, c])";
            match parse_structured(what)? {
                rivet_yaml::Value::Sequence(_) => Ok(Some(v.to_string())),
                _ => Err(bad(what)),
            }
        }
        _ => Ok(None),
    }
}

pub fn validate_modify(
    id: &str,
    params: &ModifyParams,
    store: &Store,
    schema: &Schema,
) -> Result<(), Error> {
    // REQ-381 / #952: `verified` is the one status whose meaning is an EVIDENCE
    // claim, and `rivet verify` is the only path that checks the evidence. Every
    // other writer — `rivet modify`, `rivet batch`, `rivet sql UPDATE`, and the
    // MCP modify tool — funnels through here, and each could set `verified` with
    // no evidence at all, even under `--qualification-mode`. Refusing here closes
    // all four at once; `rivet verify` uses `validate_modify_for_verify`.
    if params.set_status.as_deref() == Some("verified") {
        return Err(Error::Validation(format!(
            "refusing to set '{id}' to `verified` directly: `verified` is an evidence \
             claim, and only `rivet verify {id}` checks that evidence exists. \
             Add a `verifies` link or a `rivet: verifies {id}` marker, then run \
             `rivet verify {id}`."
        )));
    }
    validate_modify_for_verify(id, params, store, schema)
}

/// [`validate_modify`] without the `verified` refusal — for `rivet verify` only.
///
/// `rivet verify` checks for verifying evidence BEFORE it gets here and then
/// advances the status through the shared modify write-path. That is the one
/// caller entitled to write `verified`; every other writer must go through
/// [`validate_modify`], which refuses it. Kept separate rather than as a boolean
/// parameter so that a new caller cannot opt out of the refusal by passing
/// `true` without it being visible in review.
pub fn validate_modify_for_verify(
    id: &str,
    params: &ModifyParams,
    store: &Store,
    schema: &Schema,
) -> Result<(), Error> {
    // REQ-366 / #965: refuse an external before anything is written. Externals
    // are a vendored copy of another project's tree; a write here is discarded
    // on the next `rivet sync`, and previously it failed deep inside the write
    // loop instead — after earlier files were already on disk. Naming the
    // external is the point: the old failure said only "not found in file".
    if is_external_id(id) {
        return Err(Error::Validation(format!(
            "'{id}' belongs to an external project and is read-only here; \
             modify it in its own repository and re-run `rivet sync`"
        )));
    }

    let artifact = store
        .get(id)
        .ok_or_else(|| Error::Validation(format!("artifact '{}' does not exist", id)))?;

    let type_def = schema
        .artifact_type(&artifact.artifact_type)
        .ok_or_else(|| {
            Error::Validation(format!(
                "unknown artifact type '{}'",
                artifact.artifact_type
            ))
        })?;

    // Reject attempts to write reserved top-level keys through `set_fields`.
    // See [`RESERVED_TOP_LEVEL_KEYS`] for the rationale (scope + YAML safety).
    for (key, _) in &params.set_fields {
        // `provenance.reviewed-by` is not a path into the provenance block:
        // it was stored as a literal dotted key under `fields:`, which the
        // `ai-generated-needs-review` rule cannot see (#1358).
        if let Some((head, _)) = key.split_once('.')
            && RESERVED_TOP_LEVEL_KEYS.contains(&head)
        {
            let hint = if head == "provenance" {
                " — use `rivet stamp <ID>` with --created-by, --model, --session-id \
                 or --reviewed-by"
            } else {
                ""
            };
            return Err(Error::Validation(format!(
                "'{key}' names a sub-field of the reserved top-level key '{head}'; \
                 `set_fields` writes keys under `fields:` and would store it as a \
                 literal dotted key{hint}"
            )));
        }
        if RESERVED_TOP_LEVEL_KEYS.contains(&key.as_str()) {
            let hint = match key.as_str() {
                "title" => " — use the `title` / `set_title` parameter",
                "status" => " — use the `status` / `set_status` parameter",
                "description" => " — use the `description` / `set_description` parameter",
                "tags" => " — use the `add_tags` / `remove_tags` parameters",
                _ => "",
            };
            return Err(Error::Validation(format!(
                "'{key}' is a reserved top-level artifact key and cannot be set via \
                 `set_fields` (which targets the `fields:` sub-map){hint}"
            )));
        }
    }

    // REQ-385: a value must parse as its field's declared type.
    for (key, value) in &params.set_fields {
        typed_field_scalar(schema, &artifact.artifact_type, key, value)?;
    }

    // Validate field allowed values
    for (key, value) in &params.set_fields {
        if let Some(field) = type_def.fields.iter().find(|f| f.name == *key) {
            if let Some(allowed) = &field.allowed_values {
                if !allowed.contains(value) {
                    return Err(Error::Validation(format!(
                        "field '{}' value '{}' not in allowed values: {:?}",
                        key, value, allowed
                    )));
                }
            }
        }
    }

    // REQ-135: a `--set-status` value must be in the declared status enum.
    if let Some(status) = params.set_status.as_deref() {
        check_status_allowed(status, &artifact.artifact_type, schema)?;
    }

    Ok(())
}

/// REQ-135: reject a status outside the `status` base-field's declared
/// `allowed-values`. Inert (Ok) when no enum is declared — keeps status
/// free-form for schemas that don't opt in.
fn check_status_allowed(status: &str, artifact_type: &str, schema: &Schema) -> Result<(), Error> {
    // #550: a type may override the global lifecycle enum with its own `status`
    // field allowed-values (e.g. ai-found-defect: open/triaged/resolved). Prefer
    // the type's own status field; fall back to the base-field enum.
    if let Some(allowed) = schema
        .artifact_type(artifact_type)
        .and_then(|t| t.fields.iter().find(|f| f.name == "status"))
        .or_else(|| schema.base_fields.iter().find(|f| f.name == "status"))
        .and_then(|f| f.allowed_values.as_ref())
    {
        if !allowed.is_empty() && !allowed.iter().any(|a| a == status) {
            return Err(Error::Validation(format!(
                "status '{status}' is not an allowed value, allowed: {allowed:?}"
            )));
        }
    }
    Ok(())
}

/// Validate that a remove operation is valid.
/// Returns the list of incoming link source IDs if any exist and `force` is false.
pub fn validate_remove(
    id: &str,
    force: bool,
    store: &Store,
    graph: &LinkGraph,
) -> Result<(), Error> {
    if !store.contains(id) {
        return Err(Error::Validation(format!(
            "artifact '{}' does not exist",
            id
        )));
    }

    if !force {
        let backlinks = graph.backlinks_to(id);
        if !backlinks.is_empty() {
            let sources: Vec<String> = backlinks
                .iter()
                .map(|bl| format!("{} ({})", bl.source, bl.link_type))
                .collect();
            return Err(Error::Validation(format!(
                "artifact '{}' has {} incoming link(s): {}. Use --force to remove anyway.",
                id,
                backlinks.len(),
                sources.join(", ")
            )));
        }
    }

    Ok(())
}

// ── File operations ─────────────────────────────────────────────────────

/// Find the source file for an artifact by scanning the store.
pub fn find_source_file(id: &str, store: &Store) -> Option<PathBuf> {
    store.get(id).and_then(|a| a.source_file.clone())
}

/// Find the appropriate file for a new artifact of a given type by looking
/// at where existing artifacts of that type are stored.
///
/// Iterates in **id-sorted** order (not `store.iter()`'s HashMap order) so a
/// type spanning more than one source file always routes a new artifact to
/// the same destination — the file of the lowest-id existing artifact of that
/// type. With raw `store.iter()` the destination flipped between runs on
/// identical input (HashMap uses a per-process random seed), so `rivet add`
/// could non-deterministically fragment a type across files (#629).
pub fn find_file_for_type(artifact_type: &str, store: &Store) -> Option<PathBuf> {
    for artifact in store.iter_sorted() {
        if artifact.artifact_type == artifact_type {
            if let Some(ref path) = artifact.source_file {
                return Some(path.clone());
            }
        }
    }
    None
}

/// Append a new artifact to a YAML file that uses the `artifacts:` list format.
pub fn append_artifact_to_file(artifact: &Artifact, file_path: &Path) -> Result<(), Error> {
    let content = std::fs::read_to_string(file_path)
        .map_err(|e| Error::Io(format!("{}: {}", file_path.display(), e)))?;

    let new_content = append_artifact_yaml(&content, artifact);

    std::fs::write(file_path, &new_content)
        .map_err(|e| Error::Io(format!("{}: {}", file_path.display(), e)))?;

    Ok(())
}

/// Append an artifact to YAML text, returning the new text.
///
/// The pure half of [`append_artifact_to_file`] — reads nothing, writes
/// nothing — so a batch can compute every file before committing any of it
/// (REQ-367).
#[must_use]
pub fn append_artifact_yaml(content: &str, artifact: &Artifact) -> String {
    let yaml_block = render_artifact_yaml(artifact);
    let mut new_content = content.to_string();
    if !new_content.ends_with('\n') {
        new_content.push('\n');
    }
    new_content.push('\n');
    new_content.push_str(&yaml_block);
    new_content
}

/// Add a link to an artifact in YAML text, returning the new text.
///
/// # Errors
/// Returns [`Error::Validation`] if the source artifact is not in `content`.
pub fn add_link_yaml(content: &str, source_id: &str, link: &Link) -> Result<String, Error> {
    crate::yaml_edit::add_link_yaml(content, source_id, link)
}

/// Render a single artifact as YAML suitable for appending under `artifacts:`.
fn render_artifact_yaml(artifact: &Artifact) -> String {
    // Exhaustiveness guard (#634): destructure `Artifact` here so any new
    // struct field fails to compile — forcing an explicit decision about
    // whether the emitter needs to serialize it. Do NOT collapse this into
    // `..` — that defeats the whole point (the failure mode is REQ-203/#476:
    // a model field silently dropped on write). Fields intentionally not
    // emitted today are bound with a leading underscore and a comment naming
    // the write-path that would need to populate them.
    let Artifact {
        id,
        artifact_type,
        title,
        description,
        status,
        release,
        tags,
        links,
        fields,
        // No add/batch/MCP entry point populates variant overlays today (#255,
        // #634). If a write path starts writing them, emit here as a
        // `fields-per-variant:` block to avoid the REQ-203/#476 silent-drop.
        fields_per_variant: _fields_per_variant,
        provenance,
        // `source_file` is `#[serde(skip)]` — the on-disk location the artifact
        // was loaded from is intentionally never round-tripped.
        source_file: _source_file,
    } = artifact;

    let mut lines = Vec::new();

    use crate::yaml_edit::{yaml_quote_inline_scalar, yaml_render_scalar_value};

    lines.push(format!("  - id: {id}"));
    lines.push(format!("    type: {artifact_type}"));
    // Values are YAML-safe-quoted (colons, leading specials, etc.) and
    // multi-line values become block-literal scalars — reusing the same emitter
    // the modify/set path uses, so `add` never writes invalid YAML.
    lines.push(format!("    title: {}", yaml_quote_inline_scalar(title)));

    if let Some(status) = status {
        lines.push(format!("    status: {}", yaml_quote_inline_scalar(status)));
    }

    if let Some(release) = release {
        lines.push(format!(
            "    release: {}",
            yaml_quote_inline_scalar(release)
        ));
    }

    if let Some(desc) = description {
        lines.push(format!(
            "    description: {}",
            yaml_render_scalar_value(desc, 4)
        ));
    }

    if !tags.is_empty() {
        let tag_list: Vec<String> = tags.iter().map(|t| yaml_quote_inline_scalar(t)).collect();
        lines.push(format!("    tags: [{}]", tag_list.join(", ")));
    }

    if !fields.is_empty() {
        lines.push("    fields:".to_string());
        for (key, value) in fields {
            match value {
                rivet_yaml::Value::String(s) => {
                    lines.push(format!("      {key}: {}", yaml_render_scalar_value(s, 6)));
                }
                rivet_yaml::Value::Number(n) => lines.push(format!("      {key}: {n}")),
                rivet_yaml::Value::Bool(b) => lines.push(format!("      {key}: {b}")),
                // Nested sequence/mapping: emit as properly-indented YAML under
                // the key (serde produces valid YAML; we just shift it right),
                // not as a block-scalar string — so a list field stays a list.
                other => {
                    lines.push(format!("      {key}:"));
                    let nested = rivet_yaml::to_string(other).unwrap_or_default();
                    for nl in nested.lines() {
                        if nl.is_empty() {
                            lines.push(String::new());
                        } else {
                            lines.push(format!("        {nl}"));
                        }
                    }
                }
            }
        }
    }

    if !links.is_empty() {
        lines.push("    links:".to_string());
        for link in links {
            // Exhaustiveness guard (#634): same rationale as the outer
            // destructure. `Link.external` is only populated for `*-external`
            // link types (currently `derives-from-external`), and no add-path
            // writes those today. When one does, the flat `target: <id>` shape
            // below has to grow the mapping form documented in
            // `model.rs::Link` — else the structured cross-org payload
            // (org/contract/doc-id/last-synced/sha256/anchor) is silently
            // dropped on write.
            let Link {
                link_type,
                target,
                external: _external,
            } = link;
            lines.push(format!("      - type: {link_type}"));
            lines.push(format!("        target: {target}"));
        }
    }

    // Provenance (issue #476): when `rivet add --created-by` stamps an
    // artifact at creation, emit the block here — otherwise the field would be
    // silently dropped on write (the serializer is the single source of truth
    // for `add` output). Field order matches yaml_edit::set_provenance so the
    // add-path and stamp-path produce identical blocks.
    if let Some(prov) = provenance {
        // Exhaustiveness guard (#634): same rationale as the outer
        // destructure. `Provenance.federation` is only populated by
        // `rivet supplier pull` (#288), which routes through a separate write
        // path today. When any add/stamp/MCP entry point learns to set it,
        // this block needs a `federation:` sub-block to avoid the silent-drop.
        let Provenance {
            created_by,
            model,
            session_id,
            timestamp,
            reviewed_by,
            federation: _federation,
        } = prov;
        lines.push("    provenance:".to_string());
        lines.push(format!("      created-by: {created_by}"));
        if let Some(m) = model {
            lines.push(format!("      model: {m}"));
        }
        if let Some(sid) = session_id {
            lines.push(format!("      session-id: {sid}"));
        }
        if let Some(ts) = timestamp {
            lines.push(format!("      timestamp: {ts}"));
        }
        if let Some(rb) = reviewed_by {
            lines.push(format!("      reviewed-by: {rb}"));
        }
    }

    lines.join("\n") + "\n"
}

/// Add a link entry to an artifact in its YAML file.
///
/// Delegates to [`crate::yaml_edit`] for indentation-safe editing.
pub fn add_link_to_file(source_id: &str, link: &Link, file_path: &Path) -> Result<(), Error> {
    crate::yaml_edit::add_link_to_file(source_id, link, file_path)
}

/// Remove a link from an artifact in its YAML file.
///
/// Delegates to [`crate::yaml_edit`] for indentation-safe editing.
pub fn remove_link_from_file(
    source_id: &str,
    link_type: &str,
    target_id: &str,
    file_path: &Path,
) -> Result<(), Error> {
    crate::yaml_edit::remove_link_from_file(source_id, link_type, target_id, file_path)
}

/// Modify an artifact in its YAML file.
///
/// Delegates to [`crate::yaml_edit`] for indentation-safe editing.
pub fn modify_artifact_in_file(
    id: &str,
    params: &ModifyParams,
    file_path: &Path,
    store: &Store,
    schema: &Schema,
) -> Result<(), Error> {
    crate::yaml_edit::modify_artifact_in_file(id, params, file_path, store, schema)
}

/// A set of file rewrites computed in full BEFORE any of them is written.
///
/// REQ-366 / REQ-367: `modify --where` and `batch` both validated every target
/// up front and then wrote one file at a time, which reads as all-or-nothing
/// and is not. A failure raised inside the write loop — an external artifact
/// that is not in the file the store points at, a YAML edit that cannot find
/// its block — left every earlier file already rewritten. Reproduced on a
/// pristine copy of this repository: the command exits 1 naming
/// `spar:SPAR-THR-001`, and eleven files are already changed.
///
/// Staging separates COMPUTING the new content, which is pure and can fail,
/// from WRITING it, which is the part that must not fail halfway. Any error
/// while staging aborts before a single byte reaches disk.
///
/// Honest boundary: this does not make the commit itself atomic across files.
/// Each file lands atomically via write-to-temp + rename, so no file is ever
/// observed half-written, but a process killed mid-commit can still leave some
/// files updated and others not. Cross-file atomicity needs a journal, which is
/// disproportionate to the defect being fixed — the reported failure is a
/// COMPUTATION error leaving files rewritten, and staging removes that class
/// entirely.
#[derive(Debug, Default)]
pub struct StagedWrites {
    files: std::collections::BTreeMap<PathBuf, String>,
}

impl StagedWrites {
    /// An empty staging set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The staged content for `path`, if it has already been staged.
    ///
    /// Callers apply successive edits to the same file by threading this
    /// through, so two artifacts living in one file both land.
    #[must_use]
    pub fn staged(&self, path: &Path) -> Option<&str> {
        self.files.get(path).map(String::as_str)
    }

    /// The content to edit next for `path`: whatever is already staged, or the
    /// file's current bytes.
    ///
    /// # Errors
    /// Returns [`Error::Io`] if the file cannot be read.
    pub fn base_content(&self, path: &Path) -> Result<String, Error> {
        match self.staged(path) {
            Some(s) => Ok(s.to_string()),
            None => std::fs::read_to_string(path)
                .map_err(|e| Error::Io(format!("{}: {}", path.display(), e))),
        }
    }

    /// Record the new content for `path`, replacing any earlier staging.
    pub fn stage(&mut self, path: PathBuf, content: String) {
        self.files.insert(path, content);
    }

    /// How many distinct files are staged.
    #[must_use]
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Whether nothing is staged.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Write every staged file, each via a temporary file plus a rename so no
    /// file is ever observed half-written. Returns the number of files written.
    ///
    /// # Errors
    /// Returns [`Error::Io`] on the first write or rename that fails.
    pub fn commit(self) -> Result<usize, Error> {
        let n = self.files.len();
        for (path, content) in self.files {
            // Same directory, so the rename is within one filesystem and is
            // therefore atomic; a temp file elsewhere would degrade to a copy.
            let tmp = path.with_extension(format!(
                "{}.rivet-tmp",
                path.extension().map_or("", |e| e.to_str().unwrap_or(""))
            ));
            std::fs::write(&tmp, &content)
                .map_err(|e| Error::Io(format!("{}: {}", tmp.display(), e)))?;
            std::fs::rename(&tmp, &path).map_err(|e| {
                // Leave no debris behind if the rename is what failed.
                let _ = std::fs::remove_file(&tmp);
                Error::Io(format!("{}: {}", path.display(), e))
            })?;
        }
        Ok(n)
    }
}

/// Apply modify params to YAML text, returning the new text.
///
/// The pure half of [`modify_artifact_in_file`]: it reads nothing and writes
/// nothing, which is what lets a bulk modify compute every file before
/// committing any of it (see [`StagedWrites`]).
///
/// # Errors
/// Returns [`Error::Validation`] if the artifact is not present in `content`,
/// or if the edit would produce YAML that no longer parses.
pub fn modify_artifact_yaml(
    content: &str,
    id: &str,
    params: &ModifyParams,
    store: &Store,
    schema: &Schema,
) -> Result<String, Error> {
    crate::yaml_edit::modify_artifact_yaml(content, id, params, store, schema)
}

/// Whether an id refers to an artifact owned by another project.
///
/// Externals are namespaced `prefix:ID` and are READ-ONLY from this project's
/// point of view — they live in a vendored copy of someone else's tree, so a
/// write here would be silently discarded on the next `rivet sync`.
#[must_use]
pub fn is_external_id(id: &str) -> bool {
    id.contains(':')
}

/// Remove an artifact from its YAML file.
///
/// Delegates to [`crate::yaml_edit`] for indentation-safe editing.
pub fn remove_artifact_from_file(artifact_id: &str, file_path: &Path) -> Result<(), Error> {
    crate::yaml_edit::remove_artifact_from_file(artifact_id, file_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    // rivet: verifies REQ-366
    #[test]
    fn staged_writes_put_nothing_on_disk_until_commit() {
        let dir = tempfile::tempdir().expect("temp dir");
        let f = dir.path().join("a.yaml");
        std::fs::write(&f, "original\n").unwrap();

        let mut staged = StagedWrites::new();
        staged.stage(f.clone(), "rewritten\n".to_string());
        assert_eq!(staged.len(), 1);
        // The whole point: staged is not written.
        assert_eq!(
            std::fs::read_to_string(&f).unwrap(),
            "original\n",
            "staging must not touch the file"
        );

        assert_eq!(staged.commit().unwrap(), 1);
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "rewritten\n");
    }

    // rivet: verifies REQ-366
    #[test]
    fn a_failure_while_staging_leaves_every_earlier_file_byte_identical() {
        // The reproduced defect (#965): the old write loop wrote file A, then
        // failed on B, leaving A changed and the command exiting 1. Here the
        // failure is a read of a file that does not exist — the same shape,
        // raised during staging — and A must be untouched.
        let dir = tempfile::tempdir().expect("temp dir");
        let a = dir.path().join("a.yaml");
        std::fs::write(&a, "original-a\n").unwrap();
        let missing = dir.path().join("does-not-exist.yaml");

        let mut staged = StagedWrites::new();
        staged.stage(a.clone(), "rewritten-a\n".to_string());
        let err = staged.base_content(&missing).expect_err("read must fail");
        assert!(
            format!("{err}").contains("does-not-exist.yaml"),
            "the error must name the file: {err}"
        );
        // Caller aborts here, dropping `staged` without committing.
        drop(staged);

        assert_eq!(
            std::fs::read_to_string(&a).unwrap(),
            "original-a\n",
            "a failure before commit must leave the tree BYTE-IDENTICAL"
        );
    }

    // rivet: verifies REQ-366
    #[test]
    fn two_edits_to_one_file_both_land() {
        // Two artifacts sharing a source file is the common case in this repo
        // (requirements.yaml holds hundreds). Threading `base_content` through
        // is what stops the second edit discarding the first.
        let dir = tempfile::tempdir().expect("temp dir");
        let f = dir.path().join("a.yaml");
        std::fs::write(&f, "one\n").unwrap();

        let mut staged = StagedWrites::new();
        let base = staged.base_content(&f).unwrap();
        assert_eq!(base, "one\n", "first read comes from disk");
        staged.stage(f.clone(), format!("{base}two\n"));

        let base = staged.base_content(&f).unwrap();
        assert_eq!(base, "one\ntwo\n", "second read comes from the STAGED copy");
        staged.stage(f.clone(), format!("{base}three\n"));

        assert_eq!(staged.len(), 1, "still one file, not three");
        staged.commit().unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "one\ntwo\nthree\n");
    }

    // rivet: verifies REQ-366
    #[test]
    fn commit_leaves_no_temp_files_behind() {
        // Commit writes through a temp file plus a rename so no file is ever
        // observed half-written; debris would be a new failure mode.
        let dir = tempfile::tempdir().expect("temp dir");
        let f = dir.path().join("a.yaml");
        std::fs::write(&f, "x\n").unwrap();

        let mut staged = StagedWrites::new();
        staged.stage(f.clone(), "y\n".to_string());
        staged.commit().unwrap();

        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.contains("rivet-tmp"))
            .collect();
        assert!(leftovers.is_empty(), "temp debris left: {leftovers:?}");
    }

    // rivet: verifies REQ-366
    #[test]
    fn staged_writes_counts_distinct_files_not_edits() {
        // `len` is what tells the caller how many files a batch touched, and
        // the mutation gate found it untested: every existing assertion used a
        // single file, so `len -> 1` survived. Two files, and a repeat edit to
        // one of them, pin both halves.
        let dir = tempfile::tempdir().expect("temp dir");
        let a = dir.path().join("a.yaml");
        let b = dir.path().join("b.yaml");
        std::fs::write(&a, "a\n").unwrap();
        std::fs::write(&b, "b\n").unwrap();

        let mut staged = StagedWrites::new();
        assert!(staged.is_empty(), "a fresh set is empty");
        assert_eq!(staged.len(), 0);

        staged.stage(a.clone(), "a1\n".to_string());
        assert!(!staged.is_empty(), "staging one file makes it non-empty");
        assert_eq!(staged.len(), 1);

        staged.stage(b.clone(), "b1\n".to_string());
        assert_eq!(staged.len(), 2, "two distinct files");

        // Re-staging the same path replaces rather than accumulating.
        staged.stage(a.clone(), "a2\n".to_string());
        assert_eq!(staged.len(), 2, "a repeat edit is not a third file");

        assert_eq!(staged.commit().unwrap(), 2, "commit reports files written");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a2\n");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b1\n");
    }

    // rivet: verifies REQ-381
    #[test]
    fn validate_modify_refuses_verified_and_only_the_verify_path_allows_it() {
        // #952: `modify`, `batch`, `sql UPDATE` and the MCP modify tool all
        // funnel through `validate_modify`, and each could write `verified` with
        // no evidence. `verified` is an evidence claim; only `rivet verify`
        // checks the evidence, and it alone uses `validate_modify_for_verify`.
        let mut sf = minimal_schema("test");
        sf.artifact_types = vec![ArtifactTypeDef {
            name: "requirement".to_string(),
            ..Default::default()
        }];
        let schema = Schema::merge(&[sf]);
        let mut store = Store::new();
        store
            .insert(minimal_artifact("REQ-1", "requirement"))
            .unwrap();

        let to = |s: &str| ModifyParams {
            set_status: Some(s.to_string()),
            ..Default::default()
        };

        let err = validate_modify("REQ-1", &to("verified"), &store, &schema)
            .expect_err("a direct write of `verified` must be refused");
        let msg = format!("{err}");
        assert!(
            msg.contains("rivet verify REQ-1"),
            "the refusal must point at the path that checks evidence: {msg}"
        );

        // The privileged path accepts exactly what the public one refuses.
        assert!(
            validate_modify_for_verify("REQ-1", &to("verified"), &store, &schema).is_ok(),
            "`rivet verify` must still be able to advance to verified"
        );

        // Only `verified` is special. `accepted` is a human decision recorded
        // with reviewed-by, and every other status stays writable.
        for s in ["draft", "proposed", "approved", "implemented", "accepted"] {
            assert!(
                validate_modify("REQ-1", &to(s), &store, &schema).is_ok(),
                "`{s}` must remain directly settable"
            );
        }
        // A modify that does not touch status is unaffected.
        let title_only = ModifyParams {
            set_title: Some("renamed".to_string()),
            ..Default::default()
        };
        assert!(validate_modify("REQ-1", &title_only, &store, &schema).is_ok());
    }

    // rivet: verifies REQ-366
    #[test]
    fn validate_modify_refuses_an_external_and_names_it() {
        // #965: the external was accepted by the pre-write pass and only blew
        // up inside the write loop, after earlier files were already on disk,
        // with a message that said merely "not found in file". Refusing here
        // is what makes the failure legible AND harmless.
        let mut sf = minimal_schema("test");
        sf.artifact_types = vec![ArtifactTypeDef {
            name: "requirement".to_string(),
            ..Default::default()
        }];
        let schema = Schema::merge(&[sf]);
        let store = Store::new();
        let params = ModifyParams {
            set_release: Some("v9.9.9".to_string()),
            ..Default::default()
        };

        let err = validate_modify("spar:SPAR-THR-001", &params, &store, &schema)
            .expect_err("an external must be refused before anything is written");
        let msg = format!("{err}");
        assert!(
            msg.contains("spar:SPAR-THR-001"),
            "the refusal must NAME the external, which the old failure did not: {msg}"
        );
        assert!(
            msg.contains("read-only"),
            "the refusal must say why, so the caller knows this is not a bug: {msg}"
        );
        // And the refusal must be about externality, not about absence — an
        // unknown LOCAL id gives a different message.
        let err = validate_modify("REQ-NOPE", &params, &store, &schema)
            .expect_err("an unknown local id still fails");
        assert!(
            format!("{err}").contains("does not exist"),
            "a missing local artifact must not be reported as external: {err}"
        );
    }

    // rivet: verifies REQ-366
    #[test]
    fn external_ids_are_recognised_and_local_ones_are_not() {
        assert!(is_external_id("spar:SPAR-THR-001"));
        assert!(!is_external_id("REQ-366"));
        // A hyphenated local id must not be mistaken for a namespaced one.
        assert!(!is_external_id("SEC-UCA-001"));
    }

    use crate::schema::*;
    use crate::test_helpers::{
        artifact_with_links, artifact_with_status, minimal_artifact, minimal_schema,
    };
    use std::collections::BTreeMap;

    fn make_test_schema() -> Schema {
        let mut schema_file = minimal_schema("test");
        schema_file.artifact_types = vec![
            ArtifactTypeDef {
                name: "requirement".to_string(),
                description: "A requirement".to_string(),
                fields: vec![FieldDef {
                    name: "priority".to_string(),
                    field_type: "string".to_string(),
                    required: false,
                    description: None,
                    allowed_values: Some(vec![
                        "must".to_string(),
                        "should".to_string(),
                        "could".to_string(),
                    ]),
                    allowed_values_severity: None,
                }],
                link_fields: vec![],
                aspice_process: None,
                common_mistakes: vec![],
                example: None,
                yaml_section: None,
                yaml_sections: vec![],
                yaml_section_suffix: None,
                shorthand_links: std::collections::BTreeMap::new(),
            },
            ArtifactTypeDef {
                name: "feature".to_string(),
                description: "A feature".to_string(),
                fields: vec![],
                link_fields: vec![],
                aspice_process: None,
                common_mistakes: vec![],
                example: None,
                yaml_section: None,
                yaml_sections: vec![],
                yaml_section_suffix: None,
                shorthand_links: std::collections::BTreeMap::new(),
            },
        ];
        schema_file.link_types = vec![LinkTypeDef {
            name: "satisfies".to_string(),
            inverse: Some("satisfied-by".to_string()),
            description: "Source satisfies target".to_string(),
            source_types: vec![],
            target_types: vec![],
        }];

        Schema::merge(&[schema_file])
    }

    fn make_test_store() -> Store {
        let mut store = Store::new();
        let mut req1 = artifact_with_status("REQ-001", "requirement", "draft");
        req1.title = "First req".to_string();
        req1.source_file = Some(PathBuf::from("artifacts/requirements.yaml"));
        store.insert(req1).unwrap();

        let mut req2 = minimal_artifact("REQ-002", "requirement");
        req2.title = "Second req".to_string();
        req2.source_file = Some(PathBuf::from("artifacts/requirements.yaml"));
        store.insert(req2).unwrap();

        let mut feat1 = artifact_with_links("FEAT-001", "feature", &[("satisfies", "REQ-001")]);
        feat1.title = "First feature".to_string();
        feat1.source_file = Some(PathBuf::from("artifacts/features.yaml"));
        store.insert(feat1).unwrap();

        store
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_next_id() {
        let store = make_test_store();
        assert_eq!(next_id(&store, "REQ"), "REQ-003");
        assert_eq!(next_id(&store, "FEAT"), "FEAT-002");
        assert_eq!(next_id(&store, "DD"), "DD-001");
    }

    // #629: when a type spans more than one source file, `rivet add` must
    // route a new artifact deterministically — to the file of the LOWEST-id
    // existing artifact of that type — not to whichever file `store.iter()`'s
    // HashMap order happens to surface first.
    // rivet: verifies REQ-031
    #[test]
    fn find_file_for_type_is_deterministic_when_type_spans_files() {
        // A `requirement` type split across two files: the lowest id lives in
        // requirements.yaml; a higher id lives in extra.yaml.
        let mut store = Store::new();
        let mut hi = minimal_artifact("REQ-900", "requirement");
        hi.source_file = Some(PathBuf::from("artifacts/extra.yaml"));
        store.insert(hi).unwrap();
        let mut lo = minimal_artifact("REQ-001", "requirement");
        lo.source_file = Some(PathBuf::from("artifacts/requirements.yaml"));
        store.insert(lo).unwrap();
        let mut mid = minimal_artifact("REQ-500", "requirement");
        mid.source_file = Some(PathBuf::from("artifacts/extra.yaml"));
        store.insert(mid).unwrap();

        // The lowest-id artifact (REQ-001) decides the destination, every call.
        let expected = Some(PathBuf::from("artifacts/requirements.yaml"));
        for _ in 0..16 {
            assert_eq!(
                find_file_for_type("requirement", &store),
                expected,
                "routing must be stable across calls (lowest-id file wins)"
            );
        }
    }

    // #479: burned IDs (claimed in git history but absent from the working
    // tree) must raise the allocation floor so next-id never reissues them.
    // rivet: verifies REQ-031
    // rivet: verifies REQ-218
    #[test]
    fn next_id_considering_skips_burned_ids() {
        let store = make_test_store(); // REQ-001, REQ-002 present -> bare next is REQ-003.

        // A reverted REQ-009 lingers only in git history: skip past it.
        let burned = ["REQ-009", "FEAT-007", "junk", "REQ-xyz"];
        assert_eq!(
            next_id_considering(&store, "REQ", burned),
            "REQ-010",
            "must clear the highest burned REQ id, not just the store max"
        );
        // Other prefixes are unaffected by REQ burns.
        assert_eq!(next_id_considering(&store, "DD", burned), "DD-001");

        // Burned below the store max changes nothing.
        assert_eq!(next_id_considering(&store, "REQ", ["REQ-001"]), "REQ-003");

        // Width follows the store convention even when a burned id is wider.
        assert_eq!(next_id_considering(&store, "REQ", ["REQ-0042"]), "REQ-043");
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_prefix_for_type_from_store() {
        let store = make_test_store();
        // Derives prefix from existing artifacts in the store.
        assert_eq!(prefix_for_type("requirement", &store), "REQ");
        assert_eq!(prefix_for_type("feature", &store), "FEAT");
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_prefix_for_type_fallback() {
        let store = Store::new();
        // No artifacts — falls back to uppercased type name with hyphens removed.
        assert_eq!(prefix_for_type("requirement", &store), "REQUIREMENT");
        assert_eq!(prefix_for_type("design-decision", &store), "DESIGNDECISION");
        assert_eq!(prefix_for_type("sw-req", &store), "SWREQ");
    }

    /// REQ-135 (#354): `modify --set-status` rejects a value outside the
    /// declared status enum; accepts a valid one; inert when no enum declared.
    // rivet: verifies REQ-135
    #[test]
    fn validate_modify_rejects_status_outside_enum() {
        let mut sf = minimal_schema("test");
        sf.artifact_types = vec![ArtifactTypeDef {
            name: "requirement".to_string(),
            ..Default::default()
        }];
        sf.base_fields = vec![FieldDef {
            name: "status".to_string(),
            field_type: "enum".to_string(),
            allowed_values: Some(vec![
                "draft".to_string(),
                "approved".to_string(),
                "implemented".to_string(),
            ]),
            ..Default::default()
        }];
        let schema = Schema::merge(&[sf]);

        let mut store = Store::new();
        let mut a = minimal_artifact("REQ-1", "requirement");
        a.status = Some("draft".to_string());
        store.insert(a).unwrap();

        let bad = ModifyParams {
            set_status: Some("implmented".to_string()), // typo
            ..Default::default()
        };
        let err = validate_modify("REQ-1", &bad, &store, &schema).unwrap_err();
        assert!(
            err.to_string().contains("implmented") && err.to_string().contains("allowed"),
            "must reject the typo'd status; got {err}"
        );

        let good = ModifyParams {
            set_status: Some("implemented".to_string()),
            ..Default::default()
        };
        assert!(validate_modify("REQ-1", &good, &store, &schema).is_ok());
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_validate_add_valid() {
        let schema = make_test_schema();
        let store = make_test_store();

        let artifact = artifact_with_status("REQ-003", "requirement", "draft");

        assert!(validate_add(&artifact, &store, &schema).is_ok());
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_validate_add_unknown_type() {
        let schema = make_test_schema();
        let store = make_test_store();

        let artifact = minimal_artifact("FOO-001", "nonexistent-type");

        let err = validate_add(&artifact, &store, &schema).unwrap_err();
        assert!(
            err.to_string().contains("unknown artifact type"),
            "expected 'unknown artifact type' error, got: {err}"
        );
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_validate_add_duplicate_id() {
        let schema = make_test_schema();
        let store = make_test_store();

        let artifact = minimal_artifact("REQ-001", "requirement");

        let err = validate_add(&artifact, &store, &schema).unwrap_err();
        assert!(err.to_string().contains("already exists"));
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_validate_add_bad_field_value() {
        let schema = make_test_schema();
        let store = make_test_store();

        let mut fields = BTreeMap::new();
        fields.insert(
            "priority".to_string(),
            rivet_yaml::Value::String("critical".to_string()),
        );

        let mut artifact = minimal_artifact("REQ-099", "requirement");
        artifact.title = "Bad field value".to_string();
        artifact.fields = fields;

        let err = validate_add(&artifact, &store, &schema).unwrap_err();
        assert!(err.to_string().contains("allowed"));
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_validate_link_valid() {
        let schema = make_test_schema();
        let store = make_test_store();

        assert!(validate_link("REQ-002", "satisfies", "REQ-001", &store, &schema).is_ok());
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_validate_link_unknown_type() {
        let schema = make_test_schema();
        let store = make_test_store();

        let err =
            validate_link("REQ-001", "nonexistent-link", "REQ-002", &store, &schema).unwrap_err();
        assert!(err.to_string().contains("unknown link type"));
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_validate_link_missing_source() {
        let schema = make_test_schema();
        let store = make_test_store();

        let err = validate_link("NOPE-001", "satisfies", "REQ-001", &store, &schema).unwrap_err();
        assert!(err.to_string().contains("does not exist"));
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_validate_link_missing_target() {
        let schema = make_test_schema();
        let store = make_test_store();

        let err = validate_link("REQ-001", "satisfies", "NOPE-001", &store, &schema).unwrap_err();
        assert!(err.to_string().contains("does not exist"));
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_validate_remove_with_backlinks() {
        let store = make_test_store();
        let schema = make_test_schema();
        let graph = LinkGraph::build(&store, &schema);

        // REQ-001 has an incoming link from FEAT-001
        let err = validate_remove("REQ-001", false, &store, &graph).unwrap_err();
        assert!(err.to_string().contains("incoming link"));
        assert!(err.to_string().contains("FEAT-001"));

        // With force, it should succeed
        assert!(validate_remove("REQ-001", true, &store, &graph).is_ok());
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_validate_remove_no_backlinks() {
        let store = make_test_store();
        let schema = make_test_schema();
        let graph = LinkGraph::build(&store, &schema);

        // FEAT-001 has no incoming links
        assert!(validate_remove("FEAT-001", false, &store, &graph).is_ok());
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_validate_remove_nonexistent() {
        let store = make_test_store();
        let schema = make_test_schema();
        let graph = LinkGraph::build(&store, &schema);

        let err = validate_remove("NOPE-001", false, &store, &graph).unwrap_err();
        assert!(err.to_string().contains("does not exist"));
    }

    // rivet: verifies REQ-031
    #[test]
    fn test_render_artifact_yaml() {
        let mut artifact =
            artifact_with_links("REQ-099", "requirement", &[("satisfies", "REQ-001")]);
        artifact.title = "Test artifact".to_string();
        artifact.description = Some("A description".to_string());
        artifact.status = Some("draft".to_string());
        artifact.tags = vec!["core".to_string(), "test".to_string()];

        let yaml = render_artifact_yaml(&artifact);
        assert!(yaml.contains("- id: REQ-099"));
        assert!(yaml.contains("type: requirement"));
        assert!(yaml.contains("title: Test artifact"));
        assert!(yaml.contains("status: draft"));
        assert!(yaml.contains("tags: [core, test]"));
        assert!(yaml.contains("- type: satisfies"));
        assert!(yaml.contains("target: REQ-001"));
    }

    // rivet: verifies REQ-198
    #[test]
    fn render_artifact_yaml_multiline_and_colon_is_valid_parseable_yaml() {
        // Regression: a newline in the description emitted a folded `>` scalar
        // whose continuation lines were unindented (column 0), and a colon in
        // the title was left unquoted — both produced INVALID YAML that broke
        // the whole artifacts file on the next load. (REQ-198 / mutate add path)
        let mut artifact = artifact_with_links("REQ-099", "requirement", &[]);
        artifact.title = "Multi word: with colon".to_string();
        artifact.description = Some("Line one.\nLine two with \"quotes\".".to_string());
        artifact.status = Some("draft".to_string());
        artifact.tags = vec!["core".to_string()];

        let body = render_artifact_yaml(&artifact);
        // Must parse as a real artifacts document (the bug failed here).
        let doc = format!("schema: dev\nartifacts:\n{body}");
        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&doc).expect("rendered artifact YAML must parse");
        let art = &parsed["artifacts"][0];
        assert_eq!(art["title"].as_str(), Some("Multi word: with colon"));
        assert_eq!(
            art["description"].as_str(),
            Some("Line one.\nLine two with \"quotes\"."),
            "multi-line description must round-trip exactly"
        );
    }

    // rivet: verifies REQ-199
    #[test]
    fn render_artifact_yaml_nested_field_value_stays_structured() {
        // A list/map field value (reachable via batch/MCP) must serialize as an
        // indented nested structure, not collapse into a block-literal string.
        // (REQ-199)
        let mut artifact = artifact_with_links("REQ-099", "requirement", &[]);
        artifact.title = "T".to_string();
        artifact.fields.insert(
            "owners".to_string(),
            rivet_yaml::Value::Sequence(vec![
                rivet_yaml::Value::String("alice".to_string()),
                rivet_yaml::Value::String("bob".to_string()),
            ]),
        );

        let body = render_artifact_yaml(&artifact);
        let doc = format!("schema: dev\nartifacts:\n{body}");
        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&doc).expect("rendered artifact YAML must parse");
        let owners = &parsed["artifacts"][0]["fields"]["owners"];
        assert!(
            owners.is_sequence(),
            "a list field must stay a sequence, got: {owners:?}"
        );
        assert_eq!(owners[0].as_str(), Some("alice"));
        assert_eq!(owners[1].as_str(), Some("bob"));
    }

    // rivet: partially-verifies REQ-203
    #[test]
    fn render_artifact_yaml_emits_provenance_when_present() {
        // Issue #476: `rivet add --created-by` stamps provenance at creation;
        // the serializer must emit it (else the field is silently dropped on
        // write — the REQ-196/200 class of no-op). Verify the block round-trips
        // with the canonical kebab-case keys.
        use crate::model::Provenance;
        let mut artifact = artifact_with_links("REQ-099", "requirement", &[]);
        artifact.title = "T".to_string();
        artifact.provenance = Some(Provenance {
            created_by: "ai-assisted".to_string(),
            model: Some("claude-opus-4-8".to_string()),
            session_id: None,
            timestamp: Some("2026-06-05T00:00:00Z".to_string()),
            reviewed_by: None,
            federation: None,
        });

        let body = render_artifact_yaml(&artifact);
        let doc = format!("schema: dev\nartifacts:\n{body}");
        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&doc).expect("rendered artifact YAML must parse");
        let prov = &parsed["artifacts"][0]["provenance"];
        assert_eq!(prov["created-by"].as_str(), Some("ai-assisted"));
        assert_eq!(prov["model"].as_str(), Some("claude-opus-4-8"));
        assert_eq!(prov["timestamp"].as_str(), Some("2026-06-05T00:00:00Z"));
        // Omitted optional fields must not appear at all.
        assert!(prov.get("session-id").is_none());
        assert!(prov.get("reviewed-by").is_none());
    }

    #[test]
    fn render_artifact_yaml_omits_provenance_when_absent() {
        // Default behavior preserved: no provenance block when none is set.
        let mut artifact = artifact_with_links("REQ-099", "requirement", &[]);
        artifact.title = "T".to_string();
        artifact.provenance = None;
        let body = render_artifact_yaml(&artifact);
        assert!(
            !body.contains("provenance:"),
            "unstamped add must not emit a provenance block, got:\n{body}"
        );
    }

    // ── #634: exhaustiveness-guard companion tests ──────────────────────
    //
    // Three fields exist in the model today but are intentionally NOT
    // written by `render_artifact_yaml` because no add/batch/MCP entry
    // point populates them:
    //
    //   - `Artifact.fields_per_variant`   (variant overlays,       #255)
    //   - `Link.external`                 (structured cross-org,   #543/#288)
    //   - `Provenance.federation`         (supplier-pull metadata, #288)
    //
    // The compile-time destructure guards at the top of the emitter
    // ensure a *new* model field can't be added without touching the
    // emitter. These runtime tests capture the *current* latent-drop
    // shape for those three: they lock today's behavior so that when a
    // write path starts populating any of them, this test file is the
    // clear place the change surfaces — flip the assertion, emit the
    // block. That's the second half of the guard.

    #[test]
    fn render_artifact_yaml_drops_fields_per_variant_when_populated_latent_gap_634() {
        // See #634: if this test ever fails, a write path has learned to
        // populate variant overlays — good — and the emitter must grow a
        // `fields-per-variant:` block above. Do NOT delete the test;
        // instead invert it (assert the block IS present) and update
        // `render_artifact_yaml` to serialize it. The destructure guard
        // above will hold that step in place for the next field.
        let mut artifact = artifact_with_links("REQ-099", "requirement", &[]);
        artifact.title = "T".to_string();
        let mut overlay = std::collections::BTreeMap::new();
        overlay.insert(
            "priority".to_string(),
            rivet_yaml::Value::String("must".to_string()),
        );
        artifact
            .fields_per_variant
            .insert("automotive".to_string(), overlay);

        let body = render_artifact_yaml(&artifact);
        assert!(
            !body.contains("fields-per-variant:"),
            "no add-path populates fields_per_variant today (#634). If this now \
             fires, flip the assertion and add serialization to \
             render_artifact_yaml — the destructure guard above will hold you \
             honest on the next field. Got:\n{body}"
        );
    }

    #[test]
    fn render_artifact_yaml_drops_link_external_when_populated_latent_gap_634() {
        // See #634: same shape as the fields_per_variant test — when a
        // write path starts populating `Link.external` (i.e. an add-path
        // for `derives-from-external` links), the flat
        // `target: <anchor-id>` shape here must grow the mapping form
        // documented in `model.rs` (org/contract/doc-id/last-synced/
        // sha256/anchor). Flip this assertion + emit the mapping.
        use crate::model::ExternalLinkTarget;
        let mut artifact = artifact_with_links("REQ-099", "requirement", &[]);
        artifact.title = "T".to_string();
        artifact.links = vec![Link {
            link_type: "derives-from-external".to_string(),
            target: "ANCHOR-ACME-001".to_string(),
            external: Some(ExternalLinkTarget {
                org: "acme-electronics".to_string(),
                contract: Some("PO-4711".to_string()),
                doc_id: Some("REQ-SW-022".to_string()),
                last_synced: Some("2026-07-02".to_string()),
                sha256: Some("deadbeef".to_string()),
                anchor: "ANCHOR-ACME-001".to_string(),
            }),
        }];

        let body = render_artifact_yaml(&artifact);
        // Emitter today writes only the flat `target: <id>` — no `org:`,
        // no `contract:`, no `sha256:`, no `anchor:` sub-keys.
        assert!(
            body.contains("target: ANCHOR-ACME-001"),
            "flat target still emitted, got:\n{body}"
        );
        for latent_key in ["org:", "contract:", "doc-id:", "last-synced:", "sha256:"] {
            assert!(
                !body.contains(latent_key),
                "no add-path populates Link.external today (#634). If \
                 `{latent_key}` now appears, flip this assertion and emit the \
                 mapping form. Got:\n{body}"
            );
        }
    }

    #[test]
    fn render_artifact_yaml_drops_provenance_federation_when_populated_latent_gap_634() {
        // See #634: `Provenance.federation` is set only by
        // `rivet supplier pull` (#288), which routes through its own write
        // path. When any add/stamp/MCP entry point learns to set it, this
        // block must gain a `federation:` sub-block. Until then this
        // regression test locks the current-behavior drop so the moment
        // it changes is loud, not silent.
        use crate::model::FederationProvenance;
        let mut artifact = artifact_with_links("REQ-099", "requirement", &[]);
        artifact.title = "T".to_string();
        artifact.provenance = Some(Provenance {
            created_by: "supplier-pull".to_string(),
            model: None,
            session_id: None,
            timestamp: None,
            reviewed_by: None,
            federation: Some(FederationProvenance {
                source_org: "acme-electronics".to_string(),
                source_tool: "reqif-1.2".to_string(),
                source_id: "REQ-SW-022".to_string(),
                anchor: "ANCHOR-ACME-001".to_string(),
                fetched_at: "2026-07-02T00:00:00Z".to_string(),
                source_hash: "deadbeef".to_string(),
                mapping_recipe: None,
            }),
        });

        let body = render_artifact_yaml(&artifact);
        assert!(
            body.contains("created-by: supplier-pull"),
            "existing provenance fields still emitted, got:\n{body}"
        );
        assert!(
            !body.contains("federation:"),
            "no add-path populates provenance.federation today (#634). If \
             `federation:` now appears, flip this assertion and emit the \
             sub-block. Got:\n{body}"
        );
    }

    // rivet: verifies REQ-385
    #[test]
    fn typed_field_scalar_canonicalises_declared_types_and_refuses_the_rest() {
        let schema = crate::test_helpers::schema_with_fields(
            "requirement",
            &[
                ("backlog", "boolean"),
                ("legacy", "bool"),
                ("count", "integer"),
                ("ratio", "number"),
                ("note", "string"),
            ],
        );
        let ok = |k: &str, v: &str| typed_field_scalar(&schema, "requirement", k, v).unwrap();
        assert_eq!(ok("backlog", "true"), Some("true".into()));
        assert_eq!(ok("backlog", " false "), Some("false".into()));
        assert_eq!(ok("legacy", "true"), Some("true".into()));
        assert_eq!(ok("count", "42"), Some("42".into()));
        assert_eq!(ok("count", "-7"), Some("-7".into()));
        assert_eq!(ok("ratio", "1.5"), Some("1.5".into()));
        assert_eq!(ok("note", "true"), None, "a string field stays a string");
        assert_eq!(ok("undeclared", "true"), None);
        assert_eq!(
            typed_field_scalar(&schema, "other-type", "backlog", "true").unwrap(),
            None,
            "the declaration is per type"
        );

        let err = |k: &str, v: &str| {
            typed_field_scalar(&schema, "requirement", k, v)
                .unwrap_err()
                .to_string()
        };
        let e = err("backlog", "yes");
        assert!(
            e.contains("field 'backlog' is declared boolean for type 'requirement'")
                && e.contains("'yes' is not a boolean"),
            "{e}"
        );
        assert!(err("backlog", "True").contains("not a boolean"));
        assert!(err("count", "1.5").contains("not an integer"));
        assert!(err("ratio", "NaN").contains("not a finite number"));
        assert!(err("ratio", "inf").contains("not a finite number"));
        assert!(err("ratio", "abc").contains("not a finite number"));
    }

    // rivet: verifies REQ-385
    // #838: a base field is typed like a type's own field, and the type's own
    // declaration of the same name still wins.
    #[test]
    fn typed_field_scalar_falls_back_to_base_fields() {
        let mut schema =
            crate::test_helpers::schema_with_fields("requirement", &[("shared", "string")]);
        let base = |name: &str, ty: &str| crate::schema::FieldDef {
            name: name.into(),
            field_type: ty.into(),
            ..Default::default()
        };
        schema.base_fields = vec![base("clauses", "list<integer>"), base("shared", "integer")];
        let ok = |k: &str, v: &str| typed_field_scalar(&schema, "requirement", k, v).unwrap();
        assert_eq!(ok("clauses", "[1, 2]"), Some("[1, 2]".into()));
        assert_eq!(
            ok("shared", "5"),
            None,
            "the type's string declaration wins over the base integer one"
        );
        let e = typed_field_scalar(&schema, "requirement", "clauses", "1, 2")
            .unwrap_err()
            .to_string();
        assert!(e.contains("not a YAML sequence"), "{e}");
    }

    // rivet: verifies REQ-385
    // #1021: a mapping/sequence/list-declared field, like the three
    // `type: mapping` fields on `ordeal-certificate`, must coerce — not
    // silently fall through to a quoted string.
    #[test]
    fn typed_field_scalar_canonicalises_structured_declared_types() {
        let schema = crate::test_helpers::schema_with_fields(
            "ordeal-certificate",
            &[
                ("produced-by", "mapping"),
                ("checked-by", "mapping"),
                ("recheck", "mapping"),
                ("standards", "list<string>"),
                ("tags", "sequence"),
                ("legacy-list", "list"),
            ],
        );
        let ok =
            |k: &str, v: &str| typed_field_scalar(&schema, "ordeal-certificate", k, v).unwrap();
        // Mapping: body-repro shape writes through as-is (yaml_edit emits
        // it unquoted; downstream parse round-trips to Value::Mapping).
        assert_eq!(
            ok("produced-by", "{name: ordeal, version: 0.23.0}"),
            Some("{name: ordeal, version: 0.23.0}".into())
        );
        assert_eq!(
            ok("recheck", " {command: x, expect-exit: 0} "),
            Some("{command: x, expect-exit: 0}".into()),
            "surrounding whitespace is trimmed so the written scalar is clean"
        );
        // Sequence / list / list<string> all accept flow sequences.
        assert_eq!(ok("tags", "[a, b]"), Some("[a, b]".into()));
        assert_eq!(ok("legacy-list", "[1, 2, 3]"), Some("[1, 2, 3]".into()));
        assert_eq!(
            ok("standards", "[\"ISO26262\", \"DO-178C\"]"),
            Some("[\"ISO26262\", \"DO-178C\"]".into())
        );

        let err = |k: &str, v: &str| {
            typed_field_scalar(&schema, "ordeal-certificate", k, v)
                .unwrap_err()
                .to_string()
        };
        // A plain scalar is not a mapping — refuse rather than quote.
        let e = err("produced-by", "ordeal");
        assert!(
            e.contains("field 'produced-by' is declared mapping")
                && e.contains("'ordeal' is not a YAML mapping"),
            "{e}"
        );
        // Unbalanced flow mapping — the error names the field + the
        // declared type, not an opaque parser failure.
        let e = err("produced-by", "{name: ordeal");
        assert!(e.contains("is not a YAML mapping"), "{e}");
        // A sequence given where a mapping is declared is still refused.
        let e = err("produced-by", "[a, b]");
        assert!(e.contains("is not a YAML mapping"), "{e}");
        // Symmetric: a mapping given where a sequence is declared.
        let e = err("tags", "{a: 1}");
        assert!(e.contains("is not a YAML sequence"), "{e}");
        assert!(err("legacy-list", "nope").contains("is not a YAML sequence"));
        assert!(err("standards", "x").contains("is not a YAML sequence"));
    }

    // rivet: verifies REQ-385
    #[test]
    fn validate_modify_refuses_a_value_of_the_wrong_declared_type() {
        let schema =
            crate::test_helpers::schema_with_fields("requirement", &[("backlog", "boolean")]);
        let mut store = Store::new();
        store
            .insert(crate::test_helpers::minimal_artifact(
                "REQ-1",
                "requirement",
            ))
            .unwrap();
        let with = |v: &str| ModifyParams {
            set_fields: vec![("backlog".into(), v.into())],
            ..Default::default()
        };
        assert!(validate_modify("REQ-1", &with("true"), &store, &schema).is_ok());
        let e = validate_modify("REQ-1", &with("yes"), &store, &schema)
            .unwrap_err()
            .to_string();
        assert!(e.contains("'yes' is not a boolean"), "{e}");
    }

    /// `--set-field provenance.reviewed-by=x` wrote a literal dotted key under
    /// `fields:` that no rule reads (#1358). Refuse it and name `rivet stamp`.
    // rivet: verifies REQ-337
    #[test]
    fn validate_modify_refuses_a_dotted_key_into_a_reserved_block() {
        let schema = crate::test_helpers::schema_with_fields("requirement", &[]);
        let mut store = Store::new();
        store
            .insert(crate::test_helpers::minimal_artifact(
                "REQ-1",
                "requirement",
            ))
            .unwrap();
        let with = |k: &str| ModifyParams {
            set_fields: vec![(k.into(), "x".into())],
            ..Default::default()
        };
        let e = validate_modify("REQ-1", &with("provenance.reviewed-by"), &store, &schema)
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("'provenance.reviewed-by' names a sub-field of the reserved")
                && e.contains("rivet stamp <ID>")
                && e.contains("--reviewed-by"),
            "{e}"
        );
        let e = validate_modify("REQ-1", &with("links.target"), &store, &schema)
            .unwrap_err()
            .to_string();
        assert!(e.contains("reserved top-level key 'links'"), "{e}");
        assert!(!e.contains("rivet stamp"), "{e}");
        // A dotted key whose head is not reserved is still a domain field.
        assert!(validate_modify("REQ-1", &with("asil.level"), &store, &schema).is_ok());
        assert!(validate_modify("REQ-1", &with("priority"), &store, &schema).is_ok());
    }
}
