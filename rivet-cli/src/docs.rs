//! `rivet docs` — built-in searchable documentation.
//!
//! All documentation is embedded in the binary. Topics are searchable
//! via `rivet docs --grep <pattern>` (like a built-in rg).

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

use rivet_core::embedded;

// ── Topic registry ──────────────────────────────────────────────────────

struct DocTopic {
    slug: &'static str,
    title: &'static str,
    category: &'static str,
    content: &'static str,
}

const TOPICS: &[DocTopic] = &[
    // ── Getting started ────────────────────────────────────────────────
    DocTopic {
        slug: "quickstart",
        title: "10-step oracle-gated quickstart",
        category: "Getting started",
        content: QUICKSTART_DOC,
    },
    // ── Reference topics ───────────────────────────────────────────────
    DocTopic {
        slug: "artifact-format",
        title: "YAML artifact file format",
        category: "Reference",
        content: ARTIFACT_FORMAT_DOC,
    },
    DocTopic {
        slug: "rivet-yaml",
        title: "rivet.yaml configuration reference",
        category: "Reference",
        content: RIVET_YAML_DOC,
    },
    DocTopic {
        slug: "cli",
        title: "CLI command reference",
        category: "Reference",
        content: CLI_DOC,
    },
    DocTopic {
        slug: "json-output",
        title: "JSON output format and jq examples",
        category: "Reference",
        content: JSON_DOC,
    },
    DocTopic {
        slug: "documents",
        title: "Documents — markdown with frontmatter, images, and diagrams",
        category: "Reference",
        content: DOCUMENTS_DOC,
    },
    DocTopic {
        slug: "embed-syntax",
        title: "Computed embed syntax for documents and CLI",
        category: "Reference",
        content: EMBED_SYNTAX_DOC,
    },
    DocTopic {
        slug: "commit-traceability",
        title: "Commit-to-artifact traceability via git trailers",
        category: "Reference",
        content: COMMIT_TRACEABILITY_DOC,
    },
    DocTopic {
        slug: "audit",
        title: "rivet audit — AI-session/commit traceability gate",
        category: "Reference",
        content: AUDIT_DOC,
    },
    DocTopic {
        slug: "cross-repo",
        title: "Cross-Repository Linking",
        category: "Reference",
        content: CROSS_REPO_DOC,
    },
    DocTopic {
        slug: "cross-repo-ci",
        title: "Cross-repo CI — sync, pull, validate in a pipeline",
        category: "Reference",
        content: CROSS_REPO_CI_DOC,
    },
    DocTopic {
        slug: "mutation",
        title: "CLI mutation commands (add, modify, remove, link, unlink)",
        category: "Reference",
        content: MUTATION_DOC,
    },
    // ── Diagnostics (rule-keyed remediation; REQ-124) ──────────────────
    DocTopic {
        slug: "diagnostics/link-target-type",
        title: "Diagnostic: link-target-type — link points to a disallowed type",
        category: "Diagnostics",
        content: DIAG_LINK_TARGET_TYPE_DOC,
    },
    DocTopic {
        slug: "diagnostics/broken-link",
        title: "Diagnostic: broken-link — link targets a non-existent id",
        category: "Diagnostics",
        content: DIAG_BROKEN_LINK_DOC,
    },
    DocTopic {
        slug: "diagnostics/unknown-link-type",
        title: "Diagnostic: unknown-link-type — link type not declared in the schema",
        category: "Diagnostics",
        content: DIAG_UNKNOWN_LINK_TYPE_DOC,
    },
    DocTopic {
        slug: "diagnostics/required-field",
        title: "Diagnostic: required-field — a mandatory field is missing",
        category: "Diagnostics",
        content: DIAG_REQUIRED_FIELD_DOC,
    },
    DocTopic {
        slug: "diagnostics/allowed-values",
        title: "Diagnostic: allowed-values — field value outside the allowed set",
        category: "Diagnostics",
        content: DIAG_ALLOWED_VALUES_DOC,
    },
    DocTopic {
        slug: "diagnostics/cardinality",
        title: "Diagnostic: cardinality — wrong number of links for a field",
        category: "Diagnostics",
        content: DIAG_CARDINALITY_DOC,
    },
    DocTopic {
        slug: "diagnostics/unknown-field",
        title: "Diagnostic: unknown-field — field not declared in the schema",
        category: "Diagnostics",
        content: DIAG_UNKNOWN_FIELD_DOC,
    },
    DocTopic {
        slug: "diagnostics/known-type",
        title: "Diagnostic: known-type — artifact type not declared in any schema",
        category: "Diagnostics",
        content: DIAG_KNOWN_TYPE_DOC,
    },
    DocTopic {
        slug: "conditional-rules",
        title: "Conditional validation rules (when/then)",
        category: "Reference",
        content: CONDITIONAL_RULES_DOC,
    },
    DocTopic {
        slug: "schema-cited-sources",
        title: "Cited-source typed field — sha256-stamped external references",
        category: "Reference",
        content: SCHEMA_CITED_SOURCES_DOC,
    },
    DocTopic {
        slug: "verification-criteria",
        title: "Verification criteria — wishes vs gaps (the wish detector)",
        category: "Reference",
        content: VERIFICATION_CRITERIA_DOC,
    },
    DocTopic {
        slug: "verify-clauses",
        title: "Clause discharge — what `rivet verify` was told the evidence covers",
        category: "Reference",
        content: VERIFY_CLAUSES_DOC,
    },
    DocTopic {
        slug: "recorded-results",
        title: "Recorded test results as evidence (results/*.yaml, HITL, silicon)",
        category: "Reference",
        content: RECORDED_RESULTS_DOC,
    },
    DocTopic {
        slug: "impact",
        title: "Change impact analysis",
        category: "Reference",
        content: IMPACT_DOC,
    },
    DocTopic {
        slug: "needs-json",
        title: "sphinx-needs JSON import (migration from sphinx-needs)",
        category: "Reference",
        content: NEEDS_JSON_DOC,
    },
    DocTopic {
        slug: "bazel",
        title: "Bazel MODULE.bazel integration for cross-repo discovery",
        category: "Reference",
        content: BAZEL_DOC,
    },
    DocTopic {
        slug: "formal-verification",
        title: "Formal verification strategy (Kani, Verus, Rocq)",
        category: "Reference",
        content: FORMAL_VERIFICATION_DOC,
    },
    DocTopic {
        slug: "html-export",
        title: "HTML export deployment and customization",
        category: "Reference",
        content: HTML_EXPORT_DOC,
    },
    DocTopic {
        slug: "mcp",
        title: "MCP server — wire format, tool catalog, and smoke tests",
        category: "Reference",
        content: MCP_DOC,
    },
    // ── Schema topics ──────────────────────────────────────────────────
    DocTopic {
        slug: "schemas-overview",
        title: "All built-in schemas, bridges, and presets",
        category: "Schemas",
        content: SCHEMAS_OVERVIEW_DOC,
    },
    DocTopic {
        slug: "schema/common",
        title: "Common base fields and link types",
        category: "Schemas",
        content: embedded::SCHEMA_COMMON,
    },
    DocTopic {
        slug: "schema/dev",
        title: "Development tracking schema (requirement, design-decision, feature)",
        category: "Schemas",
        content: embedded::SCHEMA_DEV,
    },
    DocTopic {
        slug: "schema/stpa",
        title: "STPA safety analysis schema (10 types)",
        category: "Schemas",
        content: STPA_DOC,
    },
    DocTopic {
        slug: "schema/stpa-sec",
        title: "STPA-Sec adversarial threat extension",
        category: "Schemas",
        content: STPA_SEC_DOC,
    },
    DocTopic {
        slug: "schema/stpa-ai",
        title: "STPA-for-AI ML lifecycle extension",
        category: "Schemas",
        content: STPA_AI_DOC,
    },
    DocTopic {
        slug: "schema/aspice",
        title: "Automotive SPICE schema (14 types, ASPICE 4.0)",
        category: "Schemas",
        content: ASPICE_DOC,
    },
    DocTopic {
        slug: "schema/cybersecurity",
        title: "Cybersecurity schema (SEC.1-4, 10 types)",
        category: "Schemas",
        content: CYBERSECURITY_DOC,
    },
    DocTopic {
        slug: "schema/aadl",
        title: "AADL architecture schema (spar integration)",
        category: "Schemas",
        content: embedded::SCHEMA_AADL,
    },
    DocTopic {
        slug: "schema/score",
        title: "Eclipse SCORE metamodel schema (20 types)",
        category: "Schemas",
        content: embedded::SCHEMA_SCORE,
    },
    DocTopic {
        slug: "schema/eu-ai-act",
        title: "EU AI Act compliance schema (Annex IV, Articles 9-15)",
        category: "Schemas",
        content: EU_AI_ACT_DOC,
    },
    DocTopic {
        slug: "schema/safety-case",
        title: "GSN safety case schema (Goal Structuring Notation v3)",
        category: "Schemas",
        content: SAFETY_CASE_DOC,
    },
    DocTopic {
        slug: "schema/research",
        title: "Research tracking schema (market, patents, tech eval)",
        category: "Schemas",
        content: embedded::SCHEMA_RESEARCH,
    },
    DocTopic {
        slug: "supply-chain",
        title: "Supply chain schema (SBOM, build attestation, vulnerability, release)",
        category: "Schemas",
        content: SUPPLY_CHAIN_DOC,
    },
    DocTopic {
        slug: "schema-migrate",
        title: "rivet schema migrate — preset migration with snapshot/abort",
        category: "Reference",
        content: SCHEMA_MIGRATE_DOC,
    },
    DocTopic {
        slug: "docs-coverage",
        title: "rivet docs check --coverage — subcommand-coverage gate",
        category: "Reference",
        content: DOCS_COVERAGE_DOC,
    },
    DocTopic {
        slug: "docs-check",
        title: "rivet docs check — invariant engine and embedded-doc checks",
        category: "Reference",
        content: DOCS_CHECK_DOC,
    },
    DocTopic {
        slug: "coverage-matrix",
        title: "rivet coverage --matrix — V&V coverage view from repo-status artifacts",
        category: "Reference",
        content: COVERAGE_MATRIX_DOC,
    },
    DocTopic {
        slug: "schema/vv-coverage",
        title: "V&V coverage schema (repo-status type)",
        category: "Schemas",
        content: embedded::SCHEMA_VV_COVERAGE,
    },
    DocTopic {
        slug: "manifest",
        title: "Repository boundary manifest — provides/consumes schema and rivet manifest export",
        category: "Schemas",
        content: MANIFEST_DOC,
    },
    DocTopic {
        slug: "experiment",
        title: "Experiment cards — pre-registered, frozen at a git tag, judged by a script",
        category: "Schemas",
        content: EXPERIMENT_DOC,
    },
    DocTopic {
        slug: "schema/ordeal-certificate",
        title: "ordeal-certificate schema — machine-re-checkable proof evidence",
        category: "Schemas",
        content: ORDEAL_CERTIFICATE_DOC,
    },
    DocTopic {
        // #1002: `rivet release status --help` has pointed here since the
        // precision note was written, and the topic was never embedded — so
        // it printed "Unknown topic" on exactly the air-gapped installs the
        // embedded docs exist for.
        slug: "release-status",
        title: "Release readiness — rivet release status",
        category: "Reference",
        content: RELEASE_STATUS_DOC,
    },
    DocTopic {
        slug: "review-export",
        title: "Review export — commit-pinned JSON snapshot of a release",
        category: "Reference",
        content: REVIEW_EXPORT_DOC,
    },
    DocTopic {
        slug: "tool-qualification",
        title: "Tool qualification dossier — rivet (ISO 26262-8 §11.4.7)",
        category: "Reference",
        content: TOOL_QUALIFICATION_DOC,
    },
    // ── Bridge schemas (#895) ──────────────────────────────────────────
    //
    // A bridge fires coverage rules whose definitions were previously
    // unreachable via `rivet docs schema/<name>`, so a user could see
    // (for example) `constraint-has-requirement 0/11` fail and had no way
    // to learn what link + target types would satisfy it. Each bridge
    // ships as its own topic; the raw YAML is the source of truth for the
    // `source-type` / `required-link` / `target-types` / severity that
    // `rivet coverage` reports.
    DocTopic {
        slug: "schema/bridges",
        title: "Bridge schemas — cross-domain traceability rules (overview)",
        category: "Bridges",
        content: BRIDGES_OVERVIEW_DOC,
    },
    DocTopic {
        slug: "schema/eu-ai-act-aspice.bridge",
        title: "Bridge: EU AI Act ↔ Automotive SPICE",
        category: "Bridges",
        content: embedded::BRIDGE_EU_AI_ACT_ASPICE,
    },
    DocTopic {
        slug: "schema/eu-ai-act-stpa.bridge",
        title: "Bridge: EU AI Act ↔ STPA",
        category: "Bridges",
        content: embedded::BRIDGE_EU_AI_ACT_STPA,
    },
    DocTopic {
        slug: "schema/iso-8800-stpa.bridge",
        title: "Bridge: ISO/PAS 8800 ↔ STPA / STPA-for-AI",
        category: "Bridges",
        content: embedded::BRIDGE_ISO_8800_STPA,
    },
    DocTopic {
        slug: "schema/safety-case-eu-ai-act.bridge",
        title: "Bridge: GSN Safety Case ↔ EU AI Act",
        category: "Bridges",
        content: embedded::BRIDGE_SAFETY_CASE_EU_AI_ACT,
    },
    DocTopic {
        slug: "schema/safety-case-stpa.bridge",
        title: "Bridge: GSN Safety Case ↔ STPA",
        category: "Bridges",
        content: embedded::BRIDGE_SAFETY_CASE_STPA,
    },
    DocTopic {
        slug: "schema/sotif-stpa.bridge",
        title: "Bridge: SOTIF (ISO 21448) ↔ STPA",
        category: "Bridges",
        content: embedded::BRIDGE_SOTIF_STPA,
    },
    DocTopic {
        slug: "schema/stpa-dev.bridge",
        title: "Bridge: STPA ↔ Development (dev schema)",
        category: "Bridges",
        content: embedded::BRIDGE_STPA_DEV,
    },
    DocTopic {
        slug: "schema/supply-chain-dev.bridge",
        title: "Bridge: Supply chain ↔ Development (dev schema)",
        category: "Bridges",
        content: embedded::BRIDGE_SUPPLY_CHAIN_DEV,
    },
];

/// `rivet docs experiment` (#1385): the experiment schema and
/// `rivet experiment freeze`, followed by the schema source.
const EXPERIMENT_DOC: &str = concat!(
    include_str!("../../docs/artifact-types/experiment.md"),
    r#"
---

## Schema source (`schemas/experiment.yaml`)

"#,
    include_str!("../../schemas/experiment.yaml"),
);

const ORDEAL_CERTIFICATE_DOC: &str = concat!(
    include_str!("../../docs/artifact-types/ordeal-certificate.md"),
    r#"
---

## Schema source (`schemas/ordeal-certificate.yaml`)

"#,
    include_str!("../../schemas/ordeal-certificate.yaml"),
);

/// `rivet docs manifest` (#1159): the `manifest` schema and
/// `rivet manifest export`, followed by the schema source.
const MANIFEST_DOC: &str = concat!(
    r#"# Repository boundary manifest

The embedded `manifest` schema describes what a repository ships to other
repositories (`provides`) and what it pins from them (`consumes`).
`rivet manifest export --format json` turns those artifacts into
`pulseengine.manifest.json`, a document that conforms to the JSON Schema
committed at `schemas/pulseengine.manifest.v1.json`
(`schema_version: "pulseengine.manifest/1"`).

## Enabling the schema

List `manifest` in `rivet.yaml`, or pick it at init time:

```bash
rivet init --preset dev --schema common,dev,manifest
```

```yaml
project:
  name: my-repo
  schemas:
    - common
    - dev
    - manifest
```

## `provides`

| Field | Required | Notes |
|-------|----------|-------|
| `kind` | yes | `crate`, `component`, `wit-package`, `release-asset`, `proof-target`, `bazel-target`, `required-check`, `contract`, `tool`, `oci` |
| `entry-id` | yes | The deliverable's identifier (crate name, package, label…). Exported as `id`; `id` itself is the rivet artifact id. |
| `version` | yes | Version of the deliverable. |
| `path` / `oci` | per kind | Locator. Every kind except `required-check` needs one. |
| `workspace` | `crate` | `root` or `nested` |
| `index`, `world` | `component` (optional) | Component index and WIT world |
| `asset` | `release-asset` | Release asset file name |
| `backend` | `proof-target` | `kani`, `verus`, `rocq`, `lean` |
| `mode` | `bazel-target` | `must-build` or `waived`; a waived target also needs `waiver` (the issue link) |
| `context` | `required-check` | The CI status-check context name |
| `contract` | `contract` | `seam`, `wire-binding`, `table` (its version is `version`) |
| `required-checks` | no | Gate binding: CI check contexts that must pass |

Gate binding: a `gated-by` link from a `provides` artifact names a
verification artifact (a test, proof, review…) that backs it.

## `consumes`

| Field | Required | Notes |
|-------|----------|-------|
| `repo` | yes | Upstream repository |
| `entry-id` | yes | The upstream deliverable's id (its `provides[].id`) |
| `pin` | yes | Mapping `{kind, value}`: `kind` is `tag`, `rev`, `sha256`, `path+ref` or `oci`; `value` must not be empty |

## Example

```yaml
artifacts:
  - id: PROV-001
    type: provides
    title: core crate
    status: approved
    fields:
      kind: crate
      entry-id: my-core
      version: 0.1.0
      path: crates/my-core
      workspace: nested
      required-checks: [ci / test]
    links:
      - type: gated-by
        target: REQ-001
  - id: CONS-001
    type: consumes
    title: upstream analysis crate
    status: approved
    fields:
      repo: pulseengine/spar
      entry-id: spar-analysis
      pin: {kind: tag, value: v0.1.0}
```

## What `rivet validate` checks

Besides the generic checks (`required-field` for a `provides` without
`version` or a `consumes` without `pin`), these rules report an ERROR, so
`rivet validate` exits 1:

| Rule | Fires when |
|------|------------|
| `manifest-kind` | `kind` is not one of the kinds above |
| `manifest-kind-field` | a kind-specific field is missing (`workspace` on a crate, `waiver` on a waived bazel-target, …) |
| `manifest-enum` | `workspace`, `backend`, `mode` or `contract` holds a value outside its set |
| `manifest-locator` | neither `path` nor `oci` is set on a kind that needs a locator |
| `manifest-pin` | `pin` is not a mapping, `pin.kind` is missing or unknown, or `pin.value` is missing or empty |
| `manifest-empty` | `entry-id`, `version` or `repo` is present but empty |

## `rivet manifest export`

```bash
rivet manifest export --format json                      # print to stdout
rivet manifest export --output pulseengine.manifest.json # write a file
rivet manifest export --output dist/ --repo pulseengine/my-repo --tag v0.1.0
```

- `--output` writes the file (a directory gets `pulseengine.manifest.json`
  inside it); without it the document goes to stdout.
- `--repo` sets `repo` (default: the project name in `rivet.yaml`).
- `--tag` sets `release.tag` (default: `null`).

The document has six top-level fields: `schema_version`, `repo`,
`release {tag}`, `provides[]`, `consumes[]` and `gates[]`. Each `provides` /
`consumes` entry carries every field set on its artifact (with `entry-id`
written as `id`), plus `artifact` (the rivet id) and `title`. Scalars in
string fields are written as strings, so `version: 1` exports as `"1"`.
`gates[]` flattens the gate bindings: one record per `gated-by` link
(`kind: artifact`, with the target's `type` and `status`) and one per
`required-checks` entry (`kind: required-check`).

Exit codes: `0` exported; `1` a `provides` / `consumes` artifact has a
validation error (the errors go to stderr and nothing is written); `2` usage —
an unknown flag or `--format` value, or a project that does not load the
`manifest` schema.

Out of scope: cross-repository checks (does the pinned upstream really
provide the id?) — the manifest is the input those checks will read.

---

## Schema source (`schemas/manifest.yaml`)

"#,
    include_str!("../../schemas/manifest.yaml"),
);

/// `rivet review export` (#1227, REQ-416). The contract is
/// `schemas/json/review-export-output.schema.json`; this page explains it.
const REVIEW_EXPORT_DOC: &str = r#"# Review export — `rivet review export`

```
rivet review export --release <version> [--since <ref>] [--format json]
```

Hands a release to an external reviewer as one JSON document that is
pinned to a commit. The reviewer can check out `commit` and see exactly
what was exported; a later `--since <that commit>` export shows only what
changed for the release since that review.

## What is exported

Every artifact **scoped to the release** — the same set as
`rivet list --release <version>`: artifacts whose `release:` field equals
`<version>`. Artifacts are sorted by id.

## Clean tree required

The export refuses to run on a dirty working tree, because it would not
match the commit it names. "Dirty" is any entry of
`git status --porcelain --untracked-files=all` — **untracked files count**,
because an untracked YAML file under an artifact source is loaded by rivet
and would land in a snapshot that claims to be `HEAD`. Ignored files do not
count. The command exits non-zero, prints nothing on stdout, and names each
dirty path on stderr. It also fails outside a git repository or before the
first commit.

## JSON shape

```json
{
  "command": "review-export",
  "commit": "<full 40-character sha of HEAD>",
  "release": "v0.44.2",
  "since": null,
  "count": 1,
  "artifacts": [
    {
      "id": "REQ-001",
      "type": "requirement",
      "title": "Text-file-first artifact management",
      "status": "approved",
      "release": "v0.44.2",
      "description": "Multi-line description, or null",
      "tags": ["core"],
      "fields": { "priority": "must" },
      "fields_per_variant": {},
      "links": [ { "type": "satisfies", "target": "SC-1" } ],
      "provenance": {
        "created-by": "ai-assisted",
        "model": "claude-opus-4-6",
        "timestamp": "2026-03-01T12:00:00Z"
      }
    }
  ]
}
```

Every key is always present. An unset `status`, `release`, `description`
or `provenance` is `null`, never omitted and never a placeholder like `-`.
`provenance` keys are the YAML spellings (`created-by`, `model`,
`session-id`, `timestamp`, `reviewed-by`, `federation`), each present only
when set.

## `--since <ref>`: what changed for this release

With `--since`, the project is also loaded as it was at `<ref>` (the
tracked tree, through `git archive`, the same loader as
`rivet impact --since`), and `since` holds the full sha `<ref>` resolved
to. `artifacts` then holds only the artifacts whose export differs, each
with one extra key:

| `change`  | Meaning | Content |
|-----------|---------|---------|
| `added`   | In the release at HEAD, not at `<ref>` | as at HEAD |
| `removed` | In the release at `<ref>`, not at HEAD | as at `<ref>` |
| `changed` | In the release at both, export differs | as at HEAD |

A `changed` artifact also carries `changed_fields`: the artifact keys whose
values differ, in the order above, e.g. `["status", "description", "links"]`.
A change inside a custom field is reported as `fields`.

Scope is per release: an artifact that **moved into** the release (its
`release:` changed to `<version>`) is `added`, and one that **moved out**
or was deleted is `removed`. Artifacts that did not change are absent.

## Formats and exit codes

`json` is the only format (and the default). Exit 0 on success; non-zero
on a dirty tree, an unresolvable `--since` ref, or a non-git project.

## Contract

`schemas/json/review-export-output.schema.json` (also listed by
`rivet schema list-json`) is the machine-readable contract; a contract test
validates real output against it.
"#;

const TOOL_QUALIFICATION_DOC: &str =
    include_str!("../../docs/design/tool-qualification-dossier.md");

/// Embedded so `rivet docs release-status` works offline (#1002). The file is
/// also a rivet document (`DOC-RELEASE-STATUS`), so it carries YAML
/// frontmatter; `show_topic` strips that for display.
const RELEASE_STATUS_DOC: &str = include_str!("../../docs/release-status.md");

// Registered bridge topics — the source of truth for the overview and
// for the `all_registered_bridges_have_a_topic` test. Kept in sync with
// `rivet_core::embedded::BRIDGE_SCHEMAS`.
#[cfg(test)]
const BRIDGE_TOPIC_SLUGS: &[&str] = &[
    "schema/eu-ai-act-aspice.bridge",
    "schema/eu-ai-act-stpa.bridge",
    "schema/iso-8800-stpa.bridge",
    "schema/safety-case-eu-ai-act.bridge",
    "schema/safety-case-stpa.bridge",
    "schema/sotif-stpa.bridge",
    "schema/stpa-dev.bridge",
    "schema/supply-chain-dev.bridge",
];

const BRIDGES_OVERVIEW_DOC: &str = r#"# Bridge schemas

Bridge schemas add **cross-domain traceability rules** that fire when two
or more base schemas are loaded together. They are auto-discovered: when
every schema in a bridge's `extends` list is present, the bridge is
loaded and its rules run under `rivet coverage` and `rivet validate`.

Each bridge is documented on its own topic — open the one whose failing
rule you're chasing to see the `source-type`, `required-link`, and
`target-types` the rule needs.

## Built-in bridges

| Topic | Extends | Purpose |
|-------|---------|---------|
| `schema/eu-ai-act-aspice.bridge`    | `eu-ai-act` + `aspice`         | EU AI Act obligations ↔ ASPICE processes |
| `schema/eu-ai-act-stpa.bridge`      | `eu-ai-act` + `stpa`           | EU AI Act risks ↔ STPA hazards/losses |
| `schema/iso-8800-stpa.bridge`       | `iso-pas-8800` + `stpa` + `stpa-ai` | ISO/PAS 8800 AI safety ↔ STPA |
| `schema/safety-case-eu-ai-act.bridge` | `safety-case` + `eu-ai-act`   | GSN safety case ↔ EU AI Act evidence |
| `schema/safety-case-stpa.bridge`    | `safety-case` + `stpa`         | GSN safety case ↔ STPA hazards & constraints |
| `schema/sotif-stpa.bridge`          | `sotif` + `stpa`               | SOTIF (ISO 21448) ↔ STPA |
| `schema/stpa-dev.bridge`            | `stpa` + `dev`                 | STPA constraints ↔ dev requirements |
| `schema/supply-chain-dev.bridge`    | `supply-chain` + `dev`         | supply-chain evidence ↔ dev requirements |

## Reading a failing coverage row

If `rivet coverage` shows a row like:

```
constraint-has-requirement             system-constraint      0/11
```

that rule comes from a bridge whose extends list matches your loaded
schemas — most commonly `schema/stpa-dev.bridge` (which declares
`constraint-has-requirement` on `system-constraint`). Open the bridge
topic to see the exact link type it wants and which target types satisfy
it:

```
rivet docs schema/stpa-dev.bridge
```

The default `rivet coverage` text output also prints the required-link
inline under each failing row, so `grep <rule-name>` on the output
returns both the failing tally and its remediation info.

## See also

- `rivet coverage --help` — coverage output format and flags.
- `rivet docs schema/common` — how link types, backlinks, and
  `required-link` / `required-backlink` semantics work.
"#;

/// Return all registered topic slugs in declaration order.
///
/// Used by the subcommand-coverage gate to cross-reference clap subcommand
/// paths against documented topics.
pub fn topic_slugs() -> Vec<&'static str> {
    TOPICS.iter().map(|t| t.slug).collect()
}

/// Return every registered topic as `(slug, body)` pairs.
///
/// Used by the embedded-doc invariants in `rivet docs check`
/// (`EmbeddedVersionLiterals`, `EmbeddedFlagReferences`,
/// `EmbeddedTodoMarkers`) to scan the strings shipped in the binary
/// — the markdown scanner only sees files on disk.
pub fn topic_bodies() -> Vec<(&'static str, &'static str)> {
    TOPICS.iter().map(|t| (t.slug, t.content)).collect()
}

/// True iff a topic with this slug is registered.
#[allow(dead_code)]
pub fn has_topic(slug: &str) -> bool {
    TOPICS.iter().any(|t| t.slug == slug)
}

/// Return the raw content body of a topic, or `None` if no topic with
/// this slug is registered.
///
/// Used by the subcommand-coverage gate's umbrella rule to verify that a
/// parent topic actually mentions the child subcommand by name.
pub fn topic_content(slug: &str) -> Option<&'static str> {
    TOPICS.iter().find(|t| t.slug == slug).map(|t| t.content)
}

// ── Embedded documentation ──────────────────────────────────────────────

const ARTIFACT_FORMAT_DOC: &str = r#"# Artifact YAML Format

Artifacts are stored in YAML files under the `artifacts/` directory.
Each file contains an `artifacts:` key with a list of artifact objects.

## Structure

```yaml
artifacts:
  - id: REQ-001            # Unique identifier (required)
    type: requirement       # Artifact type from schema (required)
    title: Short title      # Human-readable title (required)
    status: draft           # Lifecycle status (optional)
    description: >          # Detailed description (optional, supports markdown)
      Multi-line description here.
    tags: [safety, core]    # Categorization tags (optional)
    links:                  # Traceability links (optional)
      - type: satisfies     # Link type from schema
        target: FEAT-001    # Target artifact ID
    fields:                 # Type-specific fields (defined by schema)
      priority: must
      category: functional
```

## ID Conventions

- Use uppercase prefix + number: `REQ-001`, `DD-002`, `FEAT-003`
- Prefix typically matches the artifact type abbreviation
- IDs must be unique across all artifact files in the project

## Multiple Files

Split artifacts across files by domain or lifecycle phase:
- `artifacts/requirements.yaml`
- `artifacts/architecture.yaml`
- `artifacts/verification.yaml`

All files under configured source paths are loaded and merged.

## Field Types

| Type       | Description                     | Example              |
|------------|---------------------------------|----------------------|
| string     | Single-line text                | `priority: must`     |
| text       | Multi-line text (use `>`)       | `description: >`     |
| number     | Numeric value                   | `latency-ms: 50`     |
| boolean    | True/false                      | `safety-relevant: true` |
| structured | Nested YAML object              | `properties: {}`     |
| enum       | One of allowed values           | `status: approved`   |
| list       | YAML list                       | `tags: [a, b]`       |

## Link Types

Links express traceability relationships between artifacts:

| Link Type      | Inverse        | Use Case                           |
|----------------|----------------|------------------------------------|
| satisfies      | satisfied-by   | Feature satisfies a requirement    |
| derives-from   | derived-into   | SW req derives from system req     |
| verifies       | verified-by    | Test verifies a requirement        |
| implements     | implemented-by | Decision implements a requirement  |
| allocated-to   | allocated-from | Req allocated to arch component    |
| traces-to      | traced-from    | General traceability               |
| mitigates      | mitigated-by   | Control mitigates a hazard         |
| constrained-by | constrains     | Action constrained by constraint   |
"#;

const RIVET_YAML_DOC: &str = r#"# rivet.yaml Configuration

The `rivet.yaml` file defines the project configuration.

## Structure

```yaml
project:
  name: my-project          # Project name
  version: "0.1.0"          # Version string
  schemas:                  # Schemas to load (merged in order)
    - common                # Always include — base fields, link types
    - dev                   # Development tracking types
    # - aspice              # ASPICE V-model types
    # - stpa                # STPA safety analysis types
    # - cybersecurity       # ISO 21434 types
    # - aadl                # AADL architecture types

sources:                    # Artifact sources
  - path: artifacts         # Directory or file path
    format: generic-yaml    # Adapter: generic-yaml, stpa-yaml, aadl, reqif
    # config:               # Adapter-specific config (optional)
    #   key: value

docs:                       # Documentation directories (for [[ID]] scanning)
  - docs                    # legacy: just a path
  - path: arch              # detailed: path + opt-out allowlist
    exclude:                # silently skip these (still scanned otherwise)
      - "generated/**"      # `**` matches any subtree
      - "*.draft.md"        # bare patterns match the file name only

results: results            # Test results directory (JUnit XML, LCOV)
```

### Loud-by-default doc scanning

The doc scanner emits a stderr warning for every `.md` file it declines
(no YAML front-matter, malformed front-matter). This is by design:
silently-skipped files don't participate in the link graph, so artifact
IDs in their prose go invisible. The warning includes a hint to add the
file to `docs[].exclude` if the silence was intentional. A summary line
at the end of the scan reports `<loaded> loaded, <warned> skipped,
<excluded> excluded by allowlist`.

## Available Schemas

| Name           | Types | Description                              |
|----------------|-------|------------------------------------------|
| common         | 0     | Base fields, 8 link types                |
| dev            | 3     | requirement, design-decision, feature    |
| stpa           | 10    | STPA losses through scenarios            |
| stpa-sec       | 6     | STPA-Sec adversarial threat extension    |
| stpa-ai        | 5     | STPA-for-AI ML lifecycle extension       |
| aspice         | 14    | ASPICE 4.0 SYS.1-5, SWE.1-6             |
| cybersecurity  | 10    | SEC.1-4, TARA, ISO 21434                 |
| aadl           | 3     | AADL components, analysis, flows         |
| score          | 20    | Eclipse SCORE metamodel (ISO 26262)      |
| eu-ai-act      | 8     | EU AI Act Annex IV, Articles 9-15        |
| safety-case    | 6     | GSN safety argument (Goal, Strategy, ...) |
| research       | 5     | Market analysis, patents, tech eval      |

See `rivet docs schemas-overview` for details on each schema, which presets
use them, and how bridge schemas connect domains.

## Available Adapters

| Format       | Description                         |
|--------------|-------------------------------------|
| generic-yaml | Canonical YAML artifact files       |
| stpa-yaml    | Meld STPA safety analysis YAML      |
| aadl         | AADL files via spar (library)       |
| reqif        | ReqIF 1.2 XML import/export         |
"#;

const CLI_DOC: &str = r#"# CLI Command Reference

## Project Commands

```
rivet validate              Validate all artifacts against schemas
rivet list [-t TYPE]        List artifacts (filter by type/status)
rivet get ID                Show a single artifact by ID (text/json/yaml)
rivet stats                 Summary statistics and orphan detection
rivet coverage              Traceability coverage report (incl. combined V-closure)
rivet verify ID             Advance implemented -> verified on test evidence
rivet matrix --from X --to Y  Traceability matrix between types
rivet diff                  Compare artifact versions
rivet export -f FORMAT      Export to reqif, generic-yaml, html, zola, or gherkin
rivet serve [-P PORT]       Start HTMX dashboard (default: 3000)
rivet commits [--since N]   Commit-artifact traceability analysis
rivet commit-msg-check F    Validate commit message trailers (hook)
rivet impact --since REF    Change impact analysis (transitive)
rivet review export --release V  Commit-pinned JSON snapshot of a release (rivet docs review-export)
```

## Query Commands

```
rivet query SEXPR           Run an s-expression filter (mirrors rivet_query)
rivet sql "SELECT ..."      SQL over the artifact store — no server/MCP needed
rivet sql "UPDATE artifacts SET status=... WHERE ..."   Validated write slice
```

`rivet sql` projects the store into in-memory SQLite (tables `artifacts`,
`links`, `fields`, `provenance`) so JOINs and aggregations the s-expression
filter can't express become one query. Reads are `SELECT`/`WITH`; the write
slice is `UPDATE artifacts SET {status|title|description}` only, validated
before any file is touched. See `rivet docs cli` examples in
`docs/getting-started.md`.

## Embed and Snapshot Commands

```
rivet embed QUERY           Resolve a computed embed (e.g. "stats:types")
rivet embed QUERY -f html   Render embed as HTML fragment
rivet snapshot capture      Capture current project state to JSON
rivet snapshot diff         Compare current state against a baseline
rivet snapshot list         List all captured snapshots
```

## MCP Server

```
rivet mcp                          Start the MCP server (stdio transport)
rivet mcp --list-tools             Print the registered tool catalog and exit
rivet mcp --list-tools -f json     Emit the JSON-RPC tools/list payload
rivet mcp --probe                  Run an in-process tools/call rivet_list smoke test
```

Exposes rivet tools to AI agents via the Model Context Protocol.
The server uses stdio transport and only binds to the local process.
See `rivet docs mcp` for the wire format, the 16-tool catalog, and the
3-message handshake.

## Oracle Subcommands (`rivet check`)

```
rivet check bidirectional           Verify every link with an inverse has it on the target
rivet check review-signoff ID       Verify a released artifact has a reviewer
rivet check gaps-json               Validation gaps as canonical JSON
rivet check sources                 List artifacts with cited-source + hash status
rivet check sources --update        Interactive y/N stamp refresh per drift
rivet check sources --update --apply  Batch refresh, non-interactive
```

`rivet check sources` and `rivet validate --strict-cited-sources` together
implement the deterministic external-source faithfulness check (issue
#237). Phase 1 only handles `kind: file`; remote backends ship in
Phase 2. See `rivet docs schema-cited-sources`.

## Schema Commands

```
rivet schema list           List all artifact types
rivet schema presets        List declarable built-in schema presets (no project needed)
rivet schema show TYPE      Show type details with example YAML
rivet schema links          List all link types with inverses
rivet schema rules          List all traceability rules
rivet schema sources        Show where each active schema resolves (on-disk vs embedded)
rivet schema migrate TGT    Plan + apply preset migration with snapshot
                            (see rivet docs schema-migrate)
```

## Documentation Commands

```
rivet docs                          List available documentation topics
rivet docs TOPIC                    Show a specific topic
rivet docs --grep PATTERN           Search across all documentation
rivet docs check                    Run doc-vs-reality invariants
rivet docs check --coverage         Subcommand-coverage gate (warn)
rivet docs check --coverage --strict  Fail-on-uncovered (CI gate)
```

`rivet docs check --coverage` walks the live clap CLI tree and asserts
every subcommand has an embedded `rivet docs <topic>` entry. See
`rivet docs docs-coverage` for the matching rules and the allow-list.

## Scaffolding

```
rivet init                  Initialize a new project (dev preset)
rivet init --preset aspice  Initialize with ASPICE schema + examples
rivet context               Generate .rivet/agent-context.md
rivet context --stdout      Print the same document to stdout (no file write)
rivet context --brief       Compact summary — project, counts, coverage gaps, verdict
```

Available presets: `dev`, `aspice`, `stpa`, `stpa-ai`, `cybersecurity`,
`aadl`, `eu-ai-act`, `safety-case`, `do-178c`, `en-50128`, `iec-61508`,
`iec-62304`, `iso-pas-8800`, `sotif`. Run `rivet schema presets` for the live
list with versions and type counts.

Init also accepts `--vendor-schemas` to write the resolved built-in schemas
(plus auto-discovered bridges) on-disk into `schemas/`, pinning a project's
validation against rivet upgrades. The loader prefers an on-disk schema or
bridge over the embedded copy, so what is vendored stays fixed across upgrades.
It is not a complete pin: a bridge rivet discovers for your schema set that is
not on disk, for example one a later release adds, still loads from the binary.
`rivet schema sources` (and the `Schemas:` line of `rivet validate`) shows
which schemas and bridges resolve on-disk and which from the binary.

## Mutation Commands

```
rivet add --type TYPE --title TITLE   Create a new artifact
rivet modify ID --set-status STATUS   Update artifact fields
rivet link SRC --type T --target DST  Add a traceability link
rivet unlink SRC --type T --target DST  Remove a link
rivet remove ID                       Remove an artifact
rivet next-id --type TYPE             Next available ID for a type
```

## Import Commands

```
rivet import-results --format junit FILE  Import JUnit XML test results
```

## Global Flags

```
-p, --project PATH   Project directory (default: .)
    --schemas PATH   Schemas directory override
-v, --verbose        Increase verbosity (-v info, -vv debug)
```

## JSON Output

Most commands support `--format json` for machine-readable output:

```
rivet schema list --format json
rivet schema show sw-req --format json
rivet validate --format json
rivet list --format json
rivet get ID --format json
rivet stats --format json
rivet coverage --format json
rivet embed QUERY --format html
rivet snapshot diff --format json
rivet docs --grep PATTERN --format json
```
"#;

const JSON_DOC: &str = r#"# JSON Output Format & jq Examples

Each `--format json` payload is a flat object: a `"command"` key naming the
command, alongside the payload keys at the TOP level (there is no `data`
wrapper). The payload keys vary by command — e.g. `diagnostics`/`errors` for
`validate`, `artifacts` for `list`, `artifact_types` for `schema list`,
`matches` for `docs --grep`:

```json
{
  "command": "validate",
  "diagnostics": [ ... ],
  "errors": 0
}
```

## jq Recipes

### List all artifact type names
```bash
rivet schema list --format json | jq -r '.artifact_types[].name'
```

### Show fields for a specific type
```bash
rivet schema show sw-req --format json | jq '.artifact_type.fields[]'
```

### Get required fields only
```bash
rivet schema show sw-req --format json | jq '[.artifact_type.fields[] | select(.required)]'
```

### List all link types and inverses
```bash
rivet schema links --format json | jq -r '.link_types[] | "\(.name) <-> \(.inverse // "none")"'
```

### Get validation errors only
```bash
rivet validate --format json | jq '[.diagnostics[] | select(.severity == "error")]'
```

### Count artifacts by type
```bash
rivet stats --format json | jq '.types'
```

### List artifacts of a specific type
```bash
rivet list -t requirement --format json | jq -r '.artifacts[].id'
```

### Get uncovered artifacts from coverage
```bash
rivet coverage --format json | jq '[.rules[] | select(.uncovered_ids | length > 0)]'
```

### Search docs and get matching lines
```bash
rivet docs --grep "verification" --format json | jq -r '.matches[] | "\(.topic):\(.line): \(.text)"'
```

### Generate a type reference table
```bash
rivet schema list --format json | jq -r '.artifact_types[] | [.name, .description] | @tsv'
```

### Check if validation passes
```bash
rivet validate --format json | jq -e '.errors == 0' > /dev/null && echo "PASS" || echo "FAIL"
```
"#;

const DOCUMENTS_DOC: &str = r#"# Documents

Rivet treats markdown files as first-class project documents. Documents are
loaded from directories listed under `docs:` in `rivet.yaml`, parsed for
YAML frontmatter, and scanned for artifact references.

## Directory Layout

```yaml
# rivet.yaml
docs:
  - docs        # loads docs/*.md (top level only)
  - arch        # loads arch/*.md (top level only)
```

Each `.md` file becomes a document in the dashboard's Documents view.
Subdirectories are not scanned: list one as its own entry (for example
`- docs/design`) to load it. `rivet validate` names any nested `.md` file
that has frontmatter but is not loaded, so a document placed one level too
deep is reported rather than dropped; add it to `exclude:` to silence that.

## Frontmatter

Every document should start with a YAML frontmatter block:

```yaml
---
id: DOC-SRS
title: Software Requirements Specification
type: specification
status: approved
tags: [requirements, safety]
---
```

| Field  | Required | Description                              |
|--------|----------|------------------------------------------|
| id     | yes      | Unique document identifier               |
| title  | yes      | Display title                            |
| type   | no       | Document type (specification, plan, etc.) |
| status | no       | Lifecycle status (draft, approved, etc.)  |
| tags   | no       | Categorization tags                      |

## Artifact References

Use `[[ID]]` syntax to reference artifacts anywhere in the document body:

```markdown
The latency requirement [[REQ-001]] is satisfied by design decision [[DD-005]].
```

These are rendered as clickable links in the dashboard and tracked in the
document-artifact linkage view. Broken references (IDs not found in the
artifact store) are visually flagged.

## Images

Embed images using standard markdown syntax:

```markdown
![Architecture diagram](images/arch-overview.png)
![Sequence flow](images/flow.svg)
```

Images are resolved relative to the document's `docs:` directory.
Place images in a subdirectory (e.g. `docs/images/`) and reference them
with a relative path.

Supported formats: PNG, JPEG, GIF, SVG, WebP.

In the dashboard, image paths are served via `/docs-asset/` — e.g.
`images/arch.png` in a doc becomes `/docs-asset/images/arch.png`.

## Mermaid Diagrams

Embed diagrams using fenced code blocks with the `mermaid` language tag:

````markdown
```mermaid
graph TD
    REQ-001 -->|satisfies| FEAT-001
    REQ-001 -->|derives-from| SYS-REQ-001
    DD-005 -->|implements| REQ-001
```
````

Mermaid diagrams are rendered client-side in the dashboard. Supported
diagram types include:

- **flowchart / graph** — dependency and flow diagrams
- **sequence** — interaction sequences
- **state** — state machines
- **class** — structure diagrams
- **gantt** — timeline views
- **C4** — architecture (C4 model)

### Tips

- Use artifact IDs as node names to match traceability
- Keep diagrams focused (10-20 nodes max) for readability
- The `mermaid` block is passed through as-is in CLI text output

## AADL Diagrams

If you have spar (AADL parser) integration, use `aadl` code blocks:

````markdown
```aadl
root: flight_controller
```
````

These are rendered as interactive architecture diagrams via the WASM runtime.

## Sections and TOC

Headings (`##`, `###`, etc.) are parsed into sections. Documents with more
than two sections automatically get a table of contents in the dashboard.
Section-level artifact reference counts are shown in the TOC.

## Computed Embeds

Use `{{name}}` syntax to embed computed project data inline in documents:

### Artifact embeds (legacy)

```markdown
{{artifact:REQ-001}}            — inline artifact card
{{artifact:REQ-001:full}}       — full card with description, tags, links
{{links:REQ-001}}               — incoming/outgoing link table
{{table:requirement:id,title}}  — filtered artifact table
```

### Stats embed

```markdown
{{stats}}                       — full stats table (types, status, validation)
{{stats:types}}                 — artifact counts by type only
{{stats:status}}                — counts by status only
{{stats:validation}}            — validation summary only
```

### Coverage embed

```markdown
{{coverage}}                    — all traceability rules with percentage bars
{{coverage:rule-name}}          — single rule with uncovered artifact IDs
```

### Diagnostics embed

```markdown
{{diagnostics}}                 — all validation issues
{{diagnostics:error}}           — errors only
{{diagnostics:warning}}         — warnings only
```

### Matrix embed

```markdown
{{matrix}}                      — one matrix per traceability rule
{{matrix:requirement:feature}}  — specific source→target matrix
```

### Error handling

Unknown or malformed embeds render as a visible error (`embed-error` class),
never an empty string. This ensures broken embeds are noticed during review.

### In HTML export

Computed embeds in exported HTML include a provenance footer with the git
commit hash and timestamp, so reviewers can trace when data was generated.

## Validation

Documents participate in validation:

- **Broken references**: `[[ID]]` pointing to nonexistent artifacts are warnings
- **Coverage**: The doc-linkage view shows which artifacts are referenced in docs
- **Orphan detection**: Artifacts with no incoming or outgoing links are flagged (documents are not consulted)
"#;

const COMMIT_TRACEABILITY_DOC: &str = r#"# Commit-to-Artifact Traceability

Rivet tracks which git commits implement, fix, verify, or otherwise relate
to artifacts using **git trailers** — standard key-value pairs in commit
message footers.

## Configuration

Add a `commits:` block to `rivet.yaml`:

```yaml
commits:
  format: trailers                # Only "trailers" is supported currently
  trailers:                       # Maps trailer key → link type
    Implements: implements
    Fixes: fixes
    Verifies: verifies
    Satisfies: satisfies
    Refs: traces-to
  exempt-types:                   # Conventional-commit types that skip checks
    - chore
    - style
    - ci
    - docs
    - build
  skip-trailer: "Trace: skip"    # Explicit opt-out trailer
  traced-paths:                   # Only commits touching these paths are orphans
    - src/
  trace-exempt-artifacts: []      # Artifacts that won't be flagged as unimplemented
```

## Commit Message Format

Reference artifacts using configured trailer keys in the commit footer:

```
feat(parser): add streaming token support

Reworked the parser to handle streaming tokens for better
memory efficiency in large files.

Implements: FEAT-042
Fixes: REQ-015
```

Multiple artifact IDs can be listed on one line, separated by commas:

```
Implements: FEAT-042, FEAT-043
Verifies: REQ-015, REQ-016
```

## Exemption Mechanisms

There are two ways to opt out of trailer requirements:

1. **Conventional-commit type exemption:** Commits whose type (the prefix
   before `:`) matches `exempt-types` are automatically exempt. For example,
   `chore: update deps` is exempt if `chore` is in the list.

2. **Explicit skip trailer:** Add the configured `skip-trailer` value to any
   commit message to skip validation:

   ```
   refactor: rename internal helper

   Trace: skip
   ```

## Pre-Commit Hook

Rivet provides a commit-msg hook for the [pre-commit](https://pre-commit.com)
framework. Add it to `.pre-commit-config.yaml`:

```yaml
- repo: local
  hooks:
    - id: rivet-commit-msg
      name: rivet commit-msg check
      entry: rivet commit-msg-check
      language: system
      stages: [commit-msg]
      always_run: true
```

The hook validates each commit message:
- Checks that at least one artifact trailer is present
- Verifies that referenced artifact IDs exist in the project
- Suggests close matches for typos (Levenshtein distance)
- Passes exempt commits and those with the skip trailer

## `rivet commits` Command

Analyze the full git history for commit-artifact traceability:

```
rivet commits                    # Analyze all commits
rivet commits --since 30        # Only last 30 days
rivet commits --range main..dev  # Specific commit range
rivet commits --format json      # Machine-readable output
rivet commits --strict           # Exit 1 if any orphan or broken ref
```

### Report Sections

1. **Linked commits** — Commits with valid artifact trailers
2. **Broken references** — Commits referencing non-existent artifact IDs
3. **Orphan commits** — Non-exempt commits touching `traced-paths` without trailers
4. **Artifact coverage** — How many artifacts have at least one linked commit
5. **Unimplemented artifacts** — Artifacts with no commit evidence (minus exemptions)

### Path-Based Orphan Detection

Only commits that modify files under `traced-paths` are flagged as orphans.
Commits that only touch documentation, CI config, or other non-traced paths
are not considered orphans even without trailers.

### Exempt Artifact Whitelist

Use `trace-exempt-artifacts` to list artifact IDs that should not appear in
the "unimplemented" report — useful when retrofitting traceability onto an
existing project where historical commits lack trailers.
"#;

const AUDIT_DOC: &str = r#"# rivet audit — AI-session/commit traceability gate

`rivet audit` is a read-only CI gate that closes the loop between git
commits authored by AI assistants and the `ai-session` artifacts that
document them. It is the operational TD1 (Tool error Detection per
ISO 26262-8 §11.4.5.4) primitive for AI-authored changes; see the v0.10
tool-qualification dossier, §3 layer 5.

## What it checks

`rivet audit` enforces two gates over the current branch's history.

### Gate 1 — Every AI-authored commit must have an `ai-session`

A commit is **AI-authored** when any of these trailer signals is present
in the commit message:

- `Co-Authored-By:` containing `noreply@anthropic.com` (the Claude Code
  convention).
- `Generated-With:` or `Created-By:` whose value starts with `ai` or
  `ai-assisted` (case-insensitive).

For every AI-authored commit, `rivet audit` looks for an `ai-session`
artifact whose `commit-sha` field matches the commit hash. Either a
short-SHA (≥7 chars) or full-SHA prefix match is accepted.

A violation looks like:
`audit.ai-commit-without-session` — emitted in the JSON envelope and
the text report.

### Gate 2 — Every `ai-session.commit-sha` must point at a real commit

For every `ai-session` artifact that has `commit-sha` set, `rivet audit`
verifies via `git cat-file -e` that the commit exists, and via
`git merge-base --is-ancestor` that it is reachable from HEAD (or from
`--until` if supplied).

A session pointing at a missing commit means either drift (a rebase or
force-push removed the commit), or a fabricated session record. Either
way it is a fail.

Violation rule: `audit.session-commit-missing`, with `reason` either
`not-found` or `unreachable`.

## CLI shape

```
rivet audit [--since <ref>] [--until <ref>] [--format text|json] [--strict]
```

- `--since` — starting git ref (default: `git merge-base origin/main HEAD`,
  fallback `HEAD~50`).
- `--until` — ending git ref (default: `HEAD`).
- `--format` — `text` (default) or `json`.
- `--strict` — exit non-zero when any violation is found. Without
  `--strict`, the audit still prints the report but exits 0, so local
  developers can see what's wrong without their working tree breaking.

## When to run it

- **CI (required check):** run `rivet audit --strict --format json` on
  every PR.
- **Locally:** run `rivet audit` (without `--strict`) before pushing if
  the branch has AI-authored commits — the text report tells you which
  commit needs an `ai-session` added.
- **Pre-release:** run `rivet audit --strict` on the release branch as
  part of the qualification-evidence snapshot.

## How it composes with the rest of the AI-provenance layer

- `rivet check ai-defects-open` (PR #295) gates release on the
  `ai-found-defect` triage state.
- `rivet audit` gates release on AI-session/commit coverage.

Together the two cover the "who authored it" and "what defects did rivet
catch" halves of the operational TD1 evidence. Both are required CI
checks in qualified projects.

## Example

```
$ rivet audit --strict
audit: FAIL — 1 violation(s)

AI-authored commits without ai-session artifact (1):
  abc1234 "feat(parser): add streaming tokens" — by Alice <alice@example.com>

Run `rivet add --type ai-session --field commit-sha=<sha> ...` for each
orphan commit, and update or remove sessions that point at vanished
commits.
```

To fix, add an `ai-session` artifact:

```
rivet add --type ai-session \
  --id AI-SESS-042 \
  --field session-id=<claude-session-uuid> \
  --field model-id=claude-opus-4-7 \
  --field commit-sha=abc1234 \
  --field invoker=alice@example.com
```

## Out of scope

- Auto-stamping `ai-session` from local Claude Code session logs is
  Phase 2.5 (a separate PR will scan `~/.claude/projects/*.jsonl`).
- `session-hash` verification — `rivet audit` will check the field for
  presence once Phase 2.5 lands; it does not currently recompute hashes.
- Git hook installation — see `rivet init --hooks` for the convenience
  installer.
"#;

const CROSS_REPO_DOC: &str = r#"# Cross-Repository Artifact Linking

## Overview

Rivet supports linking artifacts across multiple git repositories using
a mesh topology. Any rivet project can declare dependencies on other rivet
projects and reference their artifacts using prefixed IDs.

## Two cross-repo mechanisms — pick one per link

Rivet ships **two** distinct cross-repo mechanisms. They are not
interchangeable; choose per cross-link and document the choice
(AoU-X7 in docs/rivet-is-not.md).

| | `externals:` (this topic) | `external-anchor` + `cited-source` |
|---|---|---|
| Source | another **rivet** git repo | any file — incl. ReqIF, PDF, OSLC export |
| Pin | git commit SHA (`rivet lock`) | sha256 of the file's bytes |
| Reference | prefixed ID — `prefix:ID` | structured `derives-from-external` target / an `external-anchor` artifact |
| Fetch | `rivet sync` clones into `.rivet/repos/` | `rivet supplier pull` into `.rivet/supplier-cache/` |
| Use when | the supplier is a rivet project and you want to navigate its whole artifact graph | the supplier is non-rivet, or only a single delivered document needs anchoring |

`externals:` is git-aware federated traceability. `external-anchor` is
git-agnostic, content-hash-pinned traceability — see
`rivet docs schema-cited-sources` and `rivet docs cross-repo-ci`. The
question of whether one mechanism should eventually subsume the other
is the open architectural decision **DD-067**
(`artifacts/cross-git-investigation.yaml`); until it is decided, both
ship and the integrator owns the per-link choice.

## Configuration

Declare external dependencies in `rivet.yaml`:

```yaml
externals:
  rivet:
    git: https://github.com/pulseengine/rivet
    ref: main
    prefix: rivet
  meld:
    path: ../meld
    prefix: meld
```

- `git` — clone URL for the external repo
- `path` — local filesystem path (alternative to `git`)
- `ref` — git ref to checkout (branch, tag, or commit SHA)
- `prefix` — short alias used in cross-links; must be unique

## Cross-Link Syntax

In artifact YAML, reference external artifacts with `prefix:ID`:

```yaml
links:
  - type: traces-to
    target: rivet:REQ-001
  - type: mitigates
    target: meld:H-1
```

Resolution rules:
- Bare IDs (no colon) resolve locally as usual
- Prefixed IDs (`prefix:ID`) resolve against the named external
- Unknown prefixes are validation errors
- Missing IDs in the external are broken-reference errors

## Commands

### `rivet sync`

Fetches external repos into `.rivet/repos/` cache:

```
rivet sync
```

For `git` externals: clones or fetches the repo
For `path` externals: creates a symlink

When a link takes the place of a clone (`--local`, or `path:` instead of `git:`),
rivet deletes the clone only if every file in it is as rivet's last sync left it.
Otherwise it moves the clone to `.rivet/repos/.kept/<prefix>-<n>` and says so.
Delete that folder yourself when you no longer need it.

### `rivet lock`

Pins all externals to exact commit SHAs in `rivet.lock`:

```
rivet lock
rivet lock --update   # refresh to latest refs
```

### `rivet validate` (with externals)

Validates cross-repo links in addition to local validation:
- Loads external artifacts from `.rivet/repos/` cache
- Checks all prefixed references resolve correctly
- Detects circular dependencies between repos
- Reports version conflicts (same repo at different refs)
- Checks lifecycle completeness (V-model coverage)

### `rivet baseline verify <name>`

Verifies baseline consistency across repos:

```
rivet baseline verify v1.0
rivet baseline verify v1.0 --strict
```

Checks each external for `baseline/<name>` tag.
Without `--strict`: missing tags are warnings.
With `--strict`: missing tags are errors.

## Distributed Baselining

Repos participate in baselines by tagging: `git tag baseline/v1.0`

- Tags follow the convention `baseline/<name>`
- Each repo tags itself independently
- `rivet baseline verify` checks consistency across repos
- No central platform repository required

## Design Decisions

- **DD-014**: Prefixed IDs (`rivet:REQ-001`) over URI-style references
- **DD-015**: Mesh topology — any repo links to any other
- **DD-016**: Distributed baselining — repos tag themselves
- **DD-017**: Transitive dependency resolution — declare direct deps only
"#;

const CROSS_REPO_CI_DOC: &str = r#"# Cross-repo CI

How to gate a multi-repo Rivet workspace in CI. Single-repo CI is
covered by `rivet docs commit-traceability`; this topic is the
cross-repo sequence and the obligations it does NOT discharge for you.

## The recommended sequence

For a consumer project that links one or more externals, run, in order,
failing the job on any non-zero exit:

```bash
rivet sync                                  # 1. fetch externals into .rivet/repos/
rivet supplier pull <anchor> [<anchor> ...]  # 2. fetch each external-anchor's cited-source
rivet validate --strict-cited-sources --fail-on warning
                                             # 3. gate: drift is an error, warnings fail
rivet validate --with-externals-validate     # 4. surface the SUPPLIER's own diagnostics
```

Step 3 catches `cited-source` drift and tightens the local gate. Step 4
is the cross-repo diagnostic propagation (REQ-065): without it the
consumer's PASS says nothing about whether the supplier's own artifacts
are sound.

## Worked GitHub Actions example

```yaml
name: rivet-cross-repo
on: [push, pull_request]
jobs:
  validate:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Install rivet
        run: cargo install --path rivet-cli
      - name: Sync externals
        run: rivet sync
      - name: Pull supplier anchors
        run: |
          for a in $(rivet supplier list --format json | jq -r '.anchors[].id'); do
            rivet supplier pull "$a"
          done
      - name: Validate (gate)
        run: rivet validate --strict-cited-sources --fail-on warning
      - name: Surface supplier diagnostics (non-gating)
        run: rivet validate --with-externals-validate || true
```

## What this does NOT do — the integrator's Assumptions of Use

CI running the sequence above does not discharge the cross-org
obligations enumerated in `docs/rivet-is-not.md` §7a. In brief:

- **AoU-X1** — you must run validate in every linked external; absence
  of `cross_repo_diagnostics` is silence, not confirmation.
- **AoU-X2** — `rivet supplier pull` is a fetch, not an authorisation;
  always follow it with `validate --strict-cited-sources`.
- **AoU-X4** — Rivet does not bisect across repo boundaries; attribute
  cross-repo regressions in the supplier's repo yourself.

Read `docs/rivet-is-not.md` §7a for the full register before relying on
a green cross-repo CI run.
"#;

const STPA_DOC: &str = concat!(
    include_str!("../../schemas/stpa.yaml"),
    r#"

## References

- Leveson, N.G. & Thomas, J.P. (2018). *STPA Handbook*.
  MIT Partnership for Systems Approaches to Safety and Security (PSASS).
  https://psas.scripts.mit.edu/home/get_file.php?name=STPA_handbook.pdf
- Leveson, N.G. (2011). *Engineering a Safer World*.
  MIT Press. https://mitpress.mit.edu/9780262533690/
"#
);

const ASPICE_DOC: &str = concat!(
    include_str!("../../schemas/aspice.yaml"),
    r#"

## References

- Automotive SPICE Process Assessment / Reference Model v4.0.
  VDA Quality Management Center.
  https://www.automotivespice.com/
- intacs — International Assessor Certification Scheme.
  https://www.intacs.info/
"#
);

const CYBERSECURITY_DOC: &str = concat!(
    include_str!("../../schemas/cybersecurity.yaml"),
    r#"

## References

- ISO/SAE 21434:2021 — Road vehicles — Cybersecurity engineering.
  https://www.iso.org/standard/70918.html
- UNECE WP.29 Regulation No. 155 — Cyber security and cyber security
  management system.
  https://unece.org/transport/documents/2021/03/standards/un-regulation-no-155
"#
);

// ── Public API ──────────────────────────────────────────────────────────

/// List all available documentation topics.
pub fn list_topics(format: &str) -> String {
    if format == "json" {
        let items: Vec<serde_json::Value> = TOPICS
            .iter()
            .map(|t| {
                serde_json::json!({
                    "slug": t.slug,
                    "title": t.title,
                    "category": t.category,
                })
            })
            .collect();
        return serde_json::to_string_pretty(&serde_json::json!({
            "command": "docs-list",
            "topics": items,
        }))
        .unwrap_or_default();
    }

    let mut out = String::new();
    out.push_str("Available documentation topics:\n\n");

    let mut current_cat = "";
    for t in TOPICS {
        if t.category != current_cat {
            if !current_cat.is_empty() {
                out.push('\n');
            }
            out.push_str(&format!("  {}\n", t.category));
            current_cat = t.category;
        }
        out.push_str(&format!("    {:<24} {}\n", t.slug, t.title));
    }

    out.push_str("\nUsage:\n");
    out.push_str("  rivet docs <topic>          Show a topic\n");
    out.push_str("  rivet docs --grep <pat>     Search across all docs\n");
    out.push_str("  rivet docs <topic> -f json  Machine-readable output\n");
    out
}

/// List every registered computed embed token.
///
/// Sourced from `rivet_core::embed::EMBED_REGISTRY` so the listing never
/// drifts from what `resolve_embed` actually dispatches.
pub fn list_embeds(format: &str) -> String {
    let specs = rivet_core::embed::registry();

    if format == "json" {
        let items: Vec<serde_json::Value> = specs
            .iter()
            .map(|s| {
                serde_json::json!({
                    "name": s.name,
                    "args": s.args,
                    "summary": s.summary,
                    "example": s.example,
                    "legacy": s.legacy,
                })
            })
            .collect();
        return serde_json::to_string_pretty(&serde_json::json!({
            "command": "docs-embeds",
            "embeds": items,
        }))
        .unwrap_or_default();
    }

    // Plain-text: aligned columns with a short footer pointing to the
    // full syntax reference and to `rivet embed` for CLI rendering.
    let name_w = specs.iter().map(|s| s.name.len()).max().unwrap_or(4);
    let args_w = specs.iter().map(|s| s.args.len()).max().unwrap_or(6);
    let mut out = String::new();
    out.push_str("Registered computed embeds:\n\n");
    out.push_str(&format!(
        "  {:<nw$}  {:<aw$}  SUMMARY\n",
        "NAME",
        "ARGS",
        nw = name_w,
        aw = args_w
    ));
    for s in specs {
        let marker = if s.legacy { " (inline)" } else { "" };
        out.push_str(&format!(
            "  {:<nw$}  {:<aw$}  {}{}\n",
            s.name,
            s.args,
            s.summary,
            marker,
            nw = name_w,
            aw = args_w
        ));
    }
    out.push_str("\nExamples:\n");
    for s in specs {
        out.push_str(&format!("  {:<nw$}  {}\n", s.name, s.example, nw = name_w));
    }
    out.push_str("\nUsage:\n");
    out.push_str("  rivet embed <NAME>[:args]     Render any embed from the CLI\n");
    out.push_str("  rivet docs embed-syntax       Full {{...}} syntax reference\n");
    out
}

/// Whether `slug` names an embedded topic. The caller uses this to exit
/// non-zero on an unknown topic: previously "Unknown topic" was printed with
/// exit 0, so no script could detect a dangling `rivet docs <topic>` pointer.
pub fn topic_exists(slug: &str) -> bool {
    TOPICS.iter().any(|t| t.slug == slug)
}

/// Drop a leading YAML frontmatter block (`---` … `---`) from embedded
/// content. Documents that are also rivet artifacts carry one; it is metadata
/// for the store, not text for a reader.
fn strip_frontmatter(content: &str) -> &str {
    let Some(rest) = content.strip_prefix("---\n") else {
        return content;
    };
    match rest.find("\n---\n") {
        Some(end) => rest[end + "\n---\n".len()..].trim_start_matches('\n'),
        None => content,
    }
}

/// Show a specific topic.
pub fn show_topic(slug: &str, format: &str) -> String {
    let Some(topic) = TOPICS.iter().find(|t| t.slug == slug) else {
        let mut out = format!("Unknown topic: {slug}\n\nAvailable topics:\n");
        for t in TOPICS {
            out.push_str(&format!("  {:<24} {}\n", t.slug, t.title));
        }
        return out;
    };

    if format == "json" {
        return serde_json::to_string_pretty(&serde_json::json!({
            "command": "docs-show",
            "topic": topic.slug,
            "title": topic.title,
            "category": topic.category,
            "content": strip_frontmatter(topic.content),
        }))
        .unwrap_or_default();
    }

    let mut out = String::new();
    out.push_str(&format!("# {} — {}\n\n", topic.slug, topic.title));
    out.push_str(strip_frontmatter(topic.content));
    out
}

/// First line of every file `rivet docs --export` writes (REQ-396). It marks
/// the file as generated, and `rivet docs check` uses it to find the export.
pub const REFERENCE_EXPORT_BANNER: &str = "<!-- Generated by `rivet docs --export docs/reference` from the topics built into the rivet binary. Do not edit: `rivet docs check` fails when this file differs from them. -->\n\n";

/// Every topic as `(relative path, Markdown)`, exactly as `rivet docs
/// <topic>` prints it, plus a `README.md` index (REQ-396). The topics are
/// compiled into the binary, so without this export no documentation indexer
/// (Context7, a search engine, a GitHub reader) can see them.
pub fn reference_export() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = TOPICS
        .iter()
        .map(|t| {
            (
                format!("{}.md", t.slug),
                format!("{REFERENCE_EXPORT_BANNER}{}", show_topic(t.slug, "text")),
            )
        })
        .collect();
    let mut index = String::from(REFERENCE_EXPORT_BANNER);
    index.push_str(
        "# rivet reference\n\nThe documentation built into the `rivet` binary, one file per \
         topic. `rivet docs <topic>` prints the same text offline.\n",
    );
    let mut categories: Vec<&str> = TOPICS.iter().map(|t| t.category).collect();
    categories.dedup();
    let mut seen = std::collections::BTreeSet::new();
    for cat in categories {
        if !seen.insert(cat) {
            continue;
        }
        index.push_str(&format!("\n## {cat}\n\n"));
        for t in TOPICS.iter().filter(|t| t.category == cat) {
            index.push_str(&format!("- [`{}`]({}.md) — {}\n", t.slug, t.slug, t.title));
        }
    }
    out.push(("README.md".to_string(), index));
    out
}

/// Search across all documentation for a pattern (like rg).
pub fn grep_docs(pattern: &str, format: &str, context: usize) -> String {
    let pattern_lower = pattern.to_lowercase();

    let mut all_matches: Vec<GrepMatch> = Vec::new();

    for topic in TOPICS {
        for (i, line) in topic.content.lines().enumerate() {
            if line.to_lowercase().contains(&pattern_lower) {
                let lines: Vec<&str> = topic.content.lines().collect();
                let start = i.saturating_sub(context);
                let end = (i + context + 1).min(lines.len());
                let context_before: Vec<String> =
                    lines[start..i].iter().map(|l| l.to_string()).collect();
                let context_after: Vec<String> =
                    lines[(i + 1)..end].iter().map(|l| l.to_string()).collect();

                all_matches.push(GrepMatch {
                    topic: topic.slug,
                    line_num: i + 1,
                    text: line.to_string(),
                    context_before,
                    context_after,
                });
            }
        }
    }

    if format == "json" {
        let items: Vec<serde_json::Value> = all_matches
            .iter()
            .map(|m| {
                serde_json::json!({
                    "topic": m.topic,
                    "line": m.line_num,
                    "text": m.text,
                    "context_before": m.context_before,
                    "context_after": m.context_after,
                })
            })
            .collect();
        return serde_json::to_string_pretty(&serde_json::json!({
            "command": "docs-grep",
            "pattern": pattern,
            "match_count": items.len(),
            "matches": items,
        }))
        .unwrap_or_default();
    }

    if all_matches.is_empty() {
        return format!("No matches for: {pattern}\n");
    }

    let mut out = String::new();
    let mut prev_topic = "";
    for m in &all_matches {
        if m.topic != prev_topic {
            if !prev_topic.is_empty() {
                out.push_str("--\n");
            }
            prev_topic = m.topic;
        }
        for (j, cl) in m.context_before.iter().enumerate() {
            let ln = m.line_num - m.context_before.len() + j;
            out.push_str(&format!("{}:{}: {}\n", m.topic, ln, cl));
        }
        out.push_str(&format!("{}:{}> {}\n", m.topic, m.line_num, m.text));
        for (j, cl) in m.context_after.iter().enumerate() {
            out.push_str(&format!("{}:{}: {}\n", m.topic, m.line_num + 1 + j, cl));
        }
    }
    out.push_str(&format!(
        "\n{} matches across {} topics\n",
        all_matches.len(),
        {
            let mut topics: Vec<&str> = all_matches.iter().map(|m| m.topic).collect();
            topics.dedup();
            topics.len()
        }
    ));
    out
}

struct GrepMatch {
    topic: &'static str,
    line_num: usize,
    text: String,
    context_before: Vec<String>,
    context_after: Vec<String>,
}

// ── HTML export documentation ───────────────────────────────────────────

const HTML_EXPORT_DOC: &str = r#"# HTML Export — Deployment and Customization

## Overview

`rivet export --format html` generates a self-contained static site for
compliance evidence and audit publishing. The export produces 11+ HTML pages:

- **index.html** — dashboard with artifact counts, validation summary, coverage
- **requirements.html** — all artifacts grouped by type with anchor IDs
- **documents.html** — document index with links to individual document pages
- **doc-{ID}.html** — individual documents with resolved `[[ID]]` links
- **matrix.html** — traceability matrix (type x type)
- **coverage.html** — per-rule traceability coverage
- **validation.html** — diagnostics and rule check results
- **config.js** — runtime configuration (edit after deployment, no rebuild)

Pages are self-contained by default: CSS is embedded inline with no external
dependencies. The site works offline and can be served by any static HTTP server.

Runtime customization is done entirely through `config.js` — no rebuild needed.

## Generated Files

```
dist/
  config.js           # Runtime configuration (edit after deployment)
  index.html          # Dashboard with artifact counts, validation, coverage
  requirements.html   # All artifacts grouped by type with anchor IDs
  documents.html      # Document index with links to individual docs
  doc-{ID}.html       # Individual documents with resolved [[ID]] links
  matrix.html         # Traceability matrix (type x type)
  coverage.html       # Per-rule traceability coverage
  validation.html     # Diagnostics and rule check results
  README.html         # What this export is and how to customize it
```

## config.js Reference

The `config.js` file is a plain JavaScript file loaded by every page. It sets
deployment-specific values without rebuilding the HTML:

```javascript
var RIVET_EXPORT = {
  // Back-link to project portal (empty string to hide)
  homepage: "https://example.com/projects/",

  // Display name in the homepage back-link
  projectName: "My Project",

  // Current version label in the version switcher
  versionLabel: "v0.1.0",

  // Other versions for the dropdown (paths relative to this directory)
  versions: [
    { "label": "v0.1.0", "path": "../v0.1.0/" },
    { "label": "v0.2.0", "path": "../v0.2.0/" }
  ],

  // Optional: external CSS URL. Replaces the inline styles of the core
  // pages; on the multi-page export it loads after the shared stylesheet.
  // externalCss: "/main.css",
};
```

When `config.js` is missing or `RIVET_EXPORT` is undefined, pages degrade
gracefully: the homepage link and version switcher remain hidden, and
embedded styles are used.

## CSS Classes Reference

### Layout

| Class              | Description                                     |
|--------------------|-------------------------------------------------|
| `.export-header`   | Top navigation bar wrapper                      |
| `.home-link`       | Homepage back-link (populated by config.js)      |
| `.version-switcher`| Version dropdown container                       |
| `.nav-links`       | Navigation link group (Overview, Requirements…) |
| `.summary-grid`    | Dashboard summary cards grid                     |
| `.summary-card`    | Individual summary card                          |

### Artifacts

| Class              | Description                                     |
|--------------------|-------------------------------------------------|
| `.artifact-section`| Individual artifact block                        |
| `.artifact-id`     | Artifact ID heading                              |
| `.artifact-meta`   | Metadata line (type, status)                     |
| `.type-badge`      | Artifact type badge                              |
| `.status-badge`    | Status badge                                     |
| `.badge-approved`  | Status color: approved (green)                   |
| `.badge-draft`     | Status color: draft (amber)                      |
| `.badge-default`   | Status color: fallback (muted)                   |
| `.tag`             | Artifact tag pill                                |
| `.artifact-ref`    | Clickable artifact reference link                |

### Documents

| Class                    | Description                               |
|--------------------------|-------------------------------------------|
| `.doc-card`              | Document card on index page               |
| `.doc-meta`              | Document metadata                         |
| `.doc-body`              | Rendered document content                 |
| `.artifact-embed`        | Embedded artifact card in documents       |
| `.artifact-embed-header` | Embed header (ID + type)                  |
| `.artifact-embed-title`  | Embed title line                          |
| `.artifact-embed-desc`   | Embed description block                   |

### Matrix

| Class          | Description                                        |
|----------------|----------------------------------------------------|
| `.cell-green`  | Coverage-colored cell: linked (green)               |
| `.cell-yellow` | Coverage-colored cell: partially linked (yellow)    |
| `.cell-red`    | Coverage-colored cell: missing link (red)           |

### Validation

| Class              | Description                                     |
|--------------------|-------------------------------------------------|
| `.diag-list`       | Diagnostics list                                 |
| `.diag-rule`       | Rule name in diagnostic                          |
| `.severity-error`  | Severity color: error (red)                      |
| `.severity-warning`| Severity color: warning (amber)                  |
| `.severity-info`   | Severity color: info (accent blue)               |

### Table of Contents

| Class        | Description                                          |
|--------------|------------------------------------------------------|
| `.toc`       | Table of contents container                          |
| `.toc-item`  | Individual TOC entry                                 |

## Theming

CSS custom properties control all colors and fonts. Override them in an
external stylesheet to match your organization's branding:

```css
:root {
  --bg: #0f1117;
  --bg-card: rgba(26, 29, 39, 0.72);
  --border: #252836;
  --text: #e1e4ed;
  --text-muted: #8b90a0;
  --accent: #6c8cff;
  --green: #4ade80;
  --amber: #fbbf24;
  --red: #f87171;
  --font: "Atkinson Hyperlegible Next", system-ui, sans-serif;
  --font-mono: "Atkinson Hyperlegible Mono", monospace;
  --radius: 12px;
}
```

To use an external CSS file from a parent site:

```javascript
// In config.js
var RIVET_EXPORT = {
  externalCss: "/main.css",  // replaces embedded styles
};
```

When `externalCss` is set, all embedded `<style>` tags are removed and a
`<link rel="stylesheet">` is injected pointing to the given URL. This lets
you maintain a single CSS source for your entire site.

## Deployment Examples

### Static hosting (any web server)

```bash
rivet export --format html --output dist/
# Copy to web server
scp -r dist/ server:/var/www/compliance/
# Edit config.js on the server
```

### GitHub Pages

```bash
rivet export --format html --output docs/compliance/
git add docs/compliance/
git push  # GitHub Pages serves it
```

### Under a parent site (e.g., pulseengine.eu)

```bash
rivet export --format html --output dist/
cp -r dist/ /srv/pulseengine.eu/release/rivet/v0.1.0/compliance/
# Edit config.js:
# homepage: "https://pulseengine.eu/projects/"
# externalCss: "/main.css"
```

### Multiple versions side by side

```
/release/rivet/
  v0.1.0/compliance/  <- config.js has versions pointing to siblings
  v0.2.0/compliance/
  latest/compliance/   <- symlink to current
```

## CLI Flags

```
rivet export --format html [OPTIONS]

Options:
  --output <DIR>           Output directory (default: dist/)
  --single-page            All reports in one HTML file
  --theme <dark|light>     Color theme (default: dark)
  --offline                Use system fonts (no Google Fonts)
  --homepage <URL>         Homepage URL written to config.js
  --version-label <LABEL>  Version label written to config.js
  --versions <JSON>        Version entries written to config.js
```

When `--single-page` is used, all reports are combined into a single
`index.html` with internal anchors.  `config.js` is not generated in
single-page mode (everything is inline).
"#;

// ── MCP server documentation ────────────────────────────────────────────

const MCP_DOC: &str = r#"# MCP Server — Wire Format, Tool Catalog, and Smoke Tests

## Overview

`rivet mcp` exposes the typed-graph (artifacts, links, schemas, validation,
coverage, snapshots) to MCP-speaking clients — Claude Code, Cursor, custom
agents — via the [Model Context Protocol](https://modelcontextprotocol.io/).
The server runs in-process: it loads the project once, caches the store /
schema / link graph, and serves all subsequent tool calls from that cache.

The server has no network surface. Transport is stdio: the client launches
`rivet mcp` as a child process and exchanges JSON-RPC messages over the
child's stdin / stdout. Mutations land in the project's YAML files on disk;
the cache is refreshed on demand via the `rivet_reload` tool.

For a list of every tool the server advertises with one-line summaries, run
`rivet mcp --list-tools`. For a quick "is the server reachable from my
project?" smoke test, run `rivet mcp --probe`. Both are described below.

## Wire Format

The wire format is **line-delimited JSON-RPC 2.0** over stdio. Each message
is one line of JSON terminated by `\n`. There is **no** Content-Length
framing of the kind LSP uses — clients that wrap the transport with LSP
framing will see no responses and time out.

A message is either a request (has `id`), a response (has `id` and either
`result` or `error`), or a notification (no `id`, no response expected).

```
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{...}}\n
{"jsonrpc":"2.0","id":1,"result":{...}}\n
{"jsonrpc":"2.0","method":"notifications/initialized"}\n
{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}\n
```

Anything emitted on stderr is diagnostic / log output; clients should
forward it to their own logs but never parse it as JSON-RPC.

## The 3-Message Handshake

Every session starts with the same handshake. The middle message is a
**notification** — no `id`, no response — and is easy to forget. Servers
that follow the spec strictly will reject `tools/list` until they see it.

1. **Client → server**: `initialize` request. The client declares its
   protocol version and capabilities.

   ```json
   {
     "jsonrpc": "2.0",
     "id": 1,
     "method": "initialize",
     "params": {
       "protocolVersion": "2024-11-05",
       "capabilities": {},
       "clientInfo": {"name": "my-client", "version": "0.1.0"}
     }
   }
   ```

2. **Server → client**: `initialize` response. Lists the server's
   capabilities (rivet advertises `tools` and `resources`).

   ```json
   {
     "jsonrpc": "2.0",
     "id": 1,
     "result": {
       "protocolVersion": "2024-11-05",
       "capabilities": {"tools": {...}, "resources": {...}},
       "serverInfo": {"name": "rivet", "version": "<rmcp-version>"}
     }
   }
   ```

   The `version` field reflects the underlying [rmcp](https://crates.io/crates/rmcp)
   crate version — not rivet's. It changes with `rmcp` upgrades and is not
   tied to the rivet release line.

3. **Client → server**: `notifications/initialized` notification. **No
   id, no response.** This is the gate — the server treats it as the
   client's signal that it is ready to receive tool calls.

   ```json
   {"jsonrpc": "2.0", "method": "notifications/initialized"}
   ```

After the notification, the client may freely send `tools/list`,
`tools/call`, `resources/list`, and `resources/read` requests.

## The 16-Tool Catalog

The server registers sixteen tools. The authoritative listing — including
the full input schema for each — is `rivet mcp --list-tools` (text) or
`rivet mcp --list-tools --format json` (the JSON-RPC `tools/list` payload).

| Tool                    | Purpose                                                  | Inputs (required first)                |
|-------------------------|----------------------------------------------------------|----------------------------------------|
| `rivet_validate`        | Run validators, return PASS / FAIL with diagnostics      | (none)                                 |
| `rivet_list`            | List artifacts, optional type / status filters           | `type_filter?`, `status_filter?`       |
| `rivet_get`             | Fetch one artifact (fields, links, metadata)             | `id`                                   |
| `rivet_stats`           | Counts by type, orphans, broken-link totals              | (none)                                 |
| `rivet_bundle`          | An artifact plus its link-graph closure, as one document | `id`, `depth?`, `format?`              |
| `rivet_coverage`        | Per-rule traceability coverage                           | `rule?`                                |
| `rivet_schema`          | Artifact types, link types, traceability rules           | `type?`                                |
| `rivet_query`           | S-expression filter; matches with full bodies            | `filter`, `limit?`                     |
| `rivet_embed`           | Resolve a `{{...}}` embed (e.g. `coverage:matrix`)       | `query`                                |
| `rivet_snapshot_capture`| Persist a validation snapshot for delta tracking         | `name?`                                |
| `rivet_add`             | Insert a new artifact via CST mutation                   | `type`, `title`, `status?`, ...        |
| `rivet_modify`          | Mutate fields / status / tags on an existing artifact    | `id`, then any of the setters          |
| `rivet_link`            | Add a typed link between two artifacts                   | `source`, `link_type`, `target`        |
| `rivet_unlink`          | Remove a typed link                                      | `source`, `link_type`, `target`        |
| `rivet_remove`          | Delete an artifact (refuses if backlinked unless force)  | `id`, `force?`                         |
| `rivet_reload`          | Reload the cache from disk after external file changes   | (none)                                 |

The first nine tools are read-only and run against the cache.
`rivet_snapshot_capture` writes a snapshot file but no artifact. The next
five mutate YAML on disk and require a `rivet_reload` afterwards (see
"Mutation Convention" below). `rivet_reload` itself is the cache primitive.

In addition to tools, the server publishes two **resources**:

- `rivet://diagnostics` — the JSON of the latest validation run.
- `rivet://coverage` — the JSON of the latest coverage report.
- `rivet://artifacts/{id}` — the JSON of a single artifact (computed on read).

## Response Envelope Gotcha

`tools/call` replies look like:

```json
{
  "jsonrpc": "2.0",
  "id": 17,
  "result": {
    "content": [
      {"type": "text", "text": "{\"count\": 759, \"artifacts\": [...]}"}
    ],
    "isError": false
  }
}
```

The structured payload — the actual artifact list, diagnostic dump, etc. —
arrives as a **stringified JSON document inside `result.content[0].text`**.
Clients must parse that string a second time to get a usable object. This
is intentional on the MCP side (the `text` content type is reserved for
LLM-readable strings), but it surprises everyone the first time. A
typed-content variant is on the MCP roadmap; until then, every client
that wants structured output writes:

```python
result = call_tool("rivet_list", {})
payload = json.loads(result["content"][0]["text"])
```

`rivet mcp --probe` does this parse for you and prints the inner JSON
directly, which is one of the reasons it exists.

## Smoke-Test Recipes

Three ways to verify a server is reachable, in order of effort.

### 1. `rivet mcp --list-tools`

The fastest sanity check — does not start the server, does not need a
project. Just enumerates the tool catalog the server would advertise.

```
$ rivet mcp --list-tools
rivet MCP server — 16 registered tools

  rivet_add
    Add a new artifact to the project via CST mutation. Call rivet_reload after.
    params: description?, fields?, links?, status?, tags?, title, type
  ...
```

For the JSON-RPC `tools/list` payload exactly as the wire server would
return it (useful for unit-testing client code without a subprocess):

```
$ rivet mcp --list-tools --format json | jq '.result.tools[].name'
"rivet_add"
"rivet_coverage"
...
```

### 2. `rivet mcp --probe`

Runs the in-process equivalent of `tools/call rivet_list` (no arguments)
against the current project and prints the decoded payload. Confirms the
project loads, the schema parses, and the cache populates — i.e. that
the same code path a real MCP client would hit actually returns artifacts.

```
$ rivet mcp --probe
{
  "count": 759,
  "artifacts": [
    {"id": "REQ-001", "type": "requirement", ...},
    ...
  ]
}
```

Exits non-zero if the project fails to load. Pair with `--project <path>`
to probe a project other than the current directory.

### 3. Bash-Only Wire Test

For clients that want to verify the wire shape directly, pipe JSON-RPC
into `rivet mcp` and read the responses back out. This is the only
recipe that exercises the actual stdio transport:

```bash
{
  printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"sh","version":"0"}}}'
  printf '%s\n' '{"jsonrpc":"2.0","method":"notifications/initialized"}'
  printf '%s\n' '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}'
  sleep 0.5
} | rivet mcp 2>/dev/null | head -3
```

You should see three JSON lines: an `initialize` response, no body for
the notification (the server emits nothing for notifications), then a
`tools/list` response with the sixteen tools embedded in
`result.tools`. The `sleep` is needed because the server reads stdin
until EOF and would otherwise block waiting for the next request.

## Mutation Convention

The five mutation tools — `rivet_add`, `rivet_modify`, `rivet_link`,
`rivet_unlink`, `rivet_remove` — write directly to the project's YAML
files via the same CST-preserving mutator the CLI uses. They do **not**
update the in-memory cache that the read tools serve from.

Right after a successful mutation, the client must call `rivet_reload`
to refresh the cache. Otherwise subsequent `rivet_list`, `rivet_get`,
`rivet_validate`, etc. will return stale data — they will not see the
artifact that was just added, or will still see the link that was just
removed.

```
rivet_add { ... }       → file changes on disk, cache stale
rivet_reload            → cache repopulates from disk
rivet_validate          → fresh diagnostics, includes the new artifact
```

This split exists by design: the mutator runs in milliseconds, while
`rivet_reload` walks the full project (parser, schema check, link graph
rebuild). Batching N mutations + 1 reload at the end is much cheaper
than reloading after each one. Audit log entries (under
`.rivet/mcp-audit.jsonl`) are written immediately by the mutators
regardless — reload state does not affect the audit trail.

## Pointers

- MCP specification: <https://modelcontextprotocol.io/>
- Crate used by rivet: `rmcp` — <https://crates.io/crates/rmcp>
- Integration tests: `rivet-cli/tests/mcp_integration.rs`
- CLI reference: `rivet docs cli`
- Mutation semantics: `rivet docs mutation`

Related: [[FEAT-010]], [[REQ-007]], [[REQ-047]]
"#;

// ── Diagnostics topics (rule-keyed; REQ-124) ────────────────────────────

const DIAG_LINK_TARGET_TYPE_DOC: &str = r#"# Diagnostic: link-target-type

```
ERROR: [TE-008] link 'traces-to' targets 'FEAT-019' (type 'feature'),
       allowed target types: ["requirement", "design-decision"]
```

## What it means

A link on the artifact points at a target whose **artifact type** is not in
the `target-types` allow-list the schema declares for that link field. The link
*resolves* (the target exists) — it just points at the wrong *kind* of thing.

In the example: `TE-008` has a `traces-to` link to `FEAT-019`, but `FEAT-019`
is a `feature`, while the schema only allows `traces-to` to reach a
`requirement` or a `design-decision`.

## How to fix it — pick the RIGHT fix, do not just silence the error

There are two genuine fixes. **The artifact is wrong far more often than the
schema.** Decide which is true here before changing anything.

### A. Fix the artifact (usual)

Repoint the link to an artifact of an allowed type, or remove it:

```bash
# repoint to a real requirement/design-decision
rivet unlink TE-008 --type traces-to --target FEAT-019
rivet link   TE-008 --type traces-to --target REQ-042

# or, if the trace was simply wrong, just drop it
rivet unlink TE-008 --type traces-to --target FEAT-019
```

> Anti-pattern (observed in the wild): do **NOT** "fix forward" by adding
> `traces-to` links onto *other* artifacts to make the graph look balanced.
> That converts one honest error into several, and corrupts traceability.
> Each `link-target-type` error is local to the one link named in it.

### B. Adjust the schema (rare)

Only if a `feature` really *is* a legitimate `traces-to` target in your
methodology, widen the link field in your schema:

```yaml
# in your schema's artifact-type definition for TE's type
link-fields:
  - name: traces-to
    link-type: traces-to
    target-types: [requirement, design-decision, feature]   # added: feature
```

This relaxes the rule for **every** artifact of that type — so prefer fixing
the link unless the schema is genuinely too narrow for your process.

## Why rivet enforces this

`target-types` is what makes a trace *mean* something: "this test traces to a
requirement" is a verifiable claim; "this test traces to anything" is not. The
allow-list is how a safety/SDLC reviewer (and the coverage math) can trust that
a `verifies` edge lands on a verifiable artifact, not a folder label.
"#;

const DIAG_BROKEN_LINK_DOC: &str = r#"# Diagnostic: broken-link

```
ERROR: [REQ-007] link 'satisfies' targets 'REQ-999' which does not exist
```

## What it means

A link points at an id that is **not present in the store**. Unlike
`link-target-type` (wrong *kind* of existing target), here the target cannot be
found at all — a typo, a deleted artifact, or an unresolved cross-repo id.

## How to fix it — always artifact-side, never the schema

### A. Fix or remove the link

```bash
# typo: correct the target id
rivet unlink REQ-007 --type satisfies --target REQ-999
rivet link   REQ-007 --type satisfies --target REQ-099

# genuinely missing: create it (the id is auto-generated)
rivet add --type requirement --title "..."

# obsolete: drop the link
rivet unlink REQ-007 --type satisfies --target REQ-999
```

### B. Cross-repo target — declare the external

If the target lives in another repository, it must be reachable as a
`prefix:ID` external, not treated as a local id:

```yaml
# rivet.yaml
externals:
  - prefix: platform
    repo: https://github.com/acme/platform
    rev: <pinned-sha>
```

```bash
rivet sync          # fetch + pin the external
# then link with the prefixed id
rivet link REQ-007 --type satisfies --target platform:REQ-099
```

There is **no schema fix** for a broken link — a schema change cannot conjure a
missing target. If validate reports `broken-link`, the data (or the externals
config) is what needs to change.
"#;

const DIAG_UNKNOWN_LINK_TYPE_DOC: &str = r#"# Diagnostic: unknown-link-type

```
ERROR: [DD-002] link type 'satisfies' is not defined in the schema
       — declare it in link-types: or remove the link
```

## What it means

A link uses a `type:` that the schema never declares under `link-types:`.
Unlike `broken-link` (the *target* is missing) or `link-target-type` (the
target is the wrong *kind*), here the **relationship itself** is unknown to the
schema. Both the artifact and the schema are plausibly at fault.

## How to fix it — both surfaces are legitimate

### A. Fix the artifact (typo / wrong relationship)

```bash
# switch to a declared link type
rivet unlink DD-002 --type satisfies --target REQ-001
rivet link   DD-002 --type derives-from --target REQ-001

# or drop it
rivet unlink DD-002 --type satisfies --target REQ-001
```

`rivet schema links` (or the validate error itself) lists the declared link
types for your schema.

### B. Declare the link type in the schema

If `satisfies` is a real relationship your methodology needs, add it under
`link-types:` (with its inverse, so backlinks resolve):

```yaml
link-types:
  - name: satisfies
    inverse: satisfied-by
    description: This artifact satisfies the target.
```

Then every artifact may use it. Prefer this only when the relationship is
genuinely part of your process — not just to silence one link.

## Why rivet enforces this

An undeclared link type is invisible to traceability rules, coverage, and the
graph — it would silently *not* count. Forcing every relationship to be
declared is what keeps "satisfies" meaning one fixed, queryable thing across
the whole project.
"#;

const DIAG_REQUIRED_FIELD_DOC: &str = r#"# Diagnostic: required-field

```
ERROR: [DD-001] missing required field 'rationale' for type 'design-decision'
```

## What it means

The schema marks a field `required: true` for this artifact type, and the
artifact does not have it. (The base fields `description` and `status` count if
present.)

## How to fix it

### A. Add the field to the artifact (usual)

```bash
rivet modify DD-001 --set-field rationale="We chose X because ..."
# or edit the YAML directly
```

### B. Make the field optional (if it should not be mandatory)

Only if `rationale` genuinely should not be required for this type, set
`required: false` on that field in the schema. This relaxes it for **all**
artifacts of the type — prefer filling the field in.

```yaml
fields:
  - name: rationale
    type: text
    required: false   # was true
```
"#;

const DIAG_ALLOWED_VALUES_DOC: &str = r#"# Diagnostic: allowed-values

```
WARN: [REQ-001] field 'priority' has value 'urgent', allowed: ["must", "should", "could", "wont"]
```

## What it means

The field declares an `allowed-values` set and the artifact's value is not in
it. A controlled vocabulary keeps the value queryable and comparable across the
project.

## How to fix it

### A. Use an allowed value (usual)

```bash
rivet modify REQ-001 --set-field priority=must
```

### B. Extend the vocabulary (if the value is legitimate)

Only if `urgent` is genuinely a valid member, add it to the field's
`allowed-values` in the schema — this changes the vocabulary for every artifact
of the type:

```yaml
fields:
  - name: priority
    type: string
    allowed-values: [must, should, could, wont, urgent]
```

## Severity and lists

The diagnostic is a warning unless the field sets `allowed-values-severity:
error`, which makes a value outside the set fail `rivet validate`. A field
that holds a list is checked item by item, and each item outside the set is
reported on its own:

```yaml
fields:
  - name: serves
    type: string
    allowed-values: [O1, O2, O3, O4]
    allowed-values-severity: error
```
"#;

const DIAG_CARDINALITY_DOC: &str = r#"# Diagnostic: cardinality

```
ERROR: [DD-001] link 'satisfies' requires at least 1 target, found 0
ERROR: [X] link 'owns' requires exactly 1 target, found 2
WARN:  [X] link 'parent' allows at most 1 target, found 3
```

## What it means

A link field declares how many links of its type an artifact may have
(`exactly-one`, `one-or-many`, `zero-or-one`, `zero-or-many`), and the artifact
violates it.

## How to fix it — both surfaces are legitimate

### A. Fix the links

```bash
# too few — add one
rivet link DD-001 --type satisfies --target REQ-042
# too many — remove the extras
rivet unlink X --type owns --target SECONDARY
```

### B. Change the cardinality (if the rule is wrong)

If the constraint itself is wrong for this type, change the link field's
`cardinality` in the schema:

```yaml
link-fields:
  - name: satisfies
    link-type: satisfies
    cardinality: zero-or-many   # was one-or-many
```
"#;

const DIAG_UNKNOWN_FIELD_DOC: &str = r#"# Diagnostic: unknown-field

```
INFO: [REQ-001] field 'piority' is not defined in schema for type 'requirement'
```

## What it means

The artifact carries a field the schema does not declare for its type. Often a
typo (`piority` → `priority`); sometimes a genuinely new field the schema has
not caught up with. It is INFO, not ERROR — unknown fields are preserved, not
dropped — but they are invisible to schema-aware queries and rendering.

## How to fix it

### A. Remove or rename (typo / stray field)

```bash
# rename to the intended field, or drop it
rivet modify REQ-001 --set-field priority=must
# then remove the stray one by editing the YAML
```

### B. Declare the field (if it is real)

If the field is a real attribute for this type, declare it under the type's
`fields:` so it validates and renders:

```yaml
fields:
  - name: priority
    type: string
```
"#;

const DIAG_KNOWN_TYPE_DOC: &str = r#"# Diagnostic: known-type

```
ERROR: [REQ-001] unknown artifact type 'requirment'
```

## What it means

The artifact's `type:` is not declared in any loaded schema. Either the type is
misspelled (`requirment` → `requirement`), or the schema that defines it is not
loaded.

## How to fix it

### A. Fix the type on the artifact (typo / wrong type)

Edit the artifact's `type:` in its YAML directly — `modify` changes fields,
not the artifact type, so there is no CLI flag for this:

```yaml
- id: REQ-001
  type: requirement   # was: requirment
```

### B. Load or extend the schema

If the type is real but undeclared:

- add it to your schema's `artifact-types:`, or
- add the schema that defines it to `project.schemas` in `rivet.yaml`:

```yaml
project:
  schemas: [dev, my-custom-schema]
```
"#;

// ── Phase 3 documentation topics ────────────────────────────────────────

const MUTATION_DOC: &str = r#"# CLI Mutation Commands

Schema-validated artifact management from the command line.
All mutations are validated against the loaded schema BEFORE any file is written.
If validation fails, no file is touched.

## Commands

### `rivet add`

Create a new artifact with auto-generated ID:

    rivet add --type requirement --title "My requirement" --status draft --tags safety,core
    # → Created REQ-032

Options: `--type` (required), `--title` (required), `--status`, `--tags t1,t2`,
`--field key=value` (repeatable), `--file <target.yaml>`.

### `rivet modify`

Update an existing artifact's fields:

    rivet modify REQ-023 --set-status approved --add-tag verified
    rivet modify DD-018 --set-field rationale="Updated rationale"

### `rivet link`

Add a traceability link between artifacts:

    rivet link REQ-023 --type satisfies --target SC-12
    # Validates: both IDs exist, link type valid for source→target types

### `rivet unlink`

Remove an existing link:

    rivet unlink REQ-023 --type satisfies --target SC-12

### `rivet remove`

Remove an artifact (checks for incoming links):

    rivet remove FEAT-042          # Refuses if other artifacts link to it
    rivet remove FEAT-042 --force  # Removes anyway, warns about broken links

### `rivet next-id`

Compute the next available ID for a type or prefix:

    rivet next-id --type requirement   # → REQ-032
    rivet next-id --prefix FEAT        # → FEAT-058
    rivet next-id --type requirement --format json

## Validation

Every mutation validates against the loaded schema:
- **add**: type exists, ID unique, required fields present, status in allowed values
- **link**: source and target exist, link type exists, valid for source→target types
- **modify**: artifact exists, new values conform to schema
- **remove**: artifact exists, no incoming links (unless --force)

Related: [[REQ-031]], [[DD-028]], [[FEAT-052]]..[[FEAT-056]]
"#;

const CONDITIONAL_RULES_DOC: &str = r#"# Conditional Validation Rules

Schema extension for state-dependent validation using `when`/`then` syntax.

## Schema Syntax

```yaml
conditional-rules:
  - name: approved-requires-verification-criteria
    description: Approved requirements must have verification criteria
    when:
      field: status
      equals: approved
    then:
      required-fields: [verification-criteria]
    severity: error

  - name: asil-requires-mitigation
    when:
      field: safety
      matches: "ASIL_.*"
    then:
      required-links: [mitigated_by]
    severity: warning
```

## Condition Types

- **equals**: `{ field: <name>, equals: <value> }` — exact string match
- **matches**: `{ field: <name>, matches: <regex> }` — regex pattern match
- **exists**: `{ field: <name>, exists: true }` — field is present and non-empty

## Requirement Types

- **required-fields**: `{ required-fields: [field1, field2] }` — fields must be present
- **required-links**: `{ required-links: [link_type1] }` — outgoing links of type must exist

## Rule Consistency

When validating, rivet checks the conditional rules themselves. Two rules
with the same condition and overlapping requirements, a rule defined twice,
and a rule whose condition no allowed value can satisfy (so it can never
fire) each produce a **warning** — the schema is still loaded.

Related: [[REQ-023]], [[DD-018]], [[FEAT-040]]
"#;

const VERIFY_CLAUSES_DOC: &str = r#"# Clause discharge (`rivet verify --clauses-discharged`)

A requirement is often a numbered list of clauses, while a `verifies` link or
a `// rivet: verifies <ID>` marker attaches to the whole requirement. Evidence
for one clause then reads as evidence for all of them. When the description
states a numbered clause list, `rivet verify` makes you say which clauses the
evidence discharges, and records that on the artifact (#838).

## When it applies

Detection reads the description:

- Lines that open with `1.`, `2.`, ... (or `1)`, `2)`, ...) followed by a space
  form the clause list. They must run exactly 1 to N, in order.
- A last line `# rivet: clauses = N` sets the count directly; `N = 0` means
  "no clauses". It must be the description's last non-blank line, and there
  may be only one. It can raise the count, never lower it: N below what the
  numbering shows (the lines opening with a number, fenced or not, their
  highest label, or an inline `1. ... 2. ... 3.` run) is ambiguous, so a count
  left stale after a clause was added cannot undercount.
- Anything detection cannot count with certainty is **ambiguous**, and
  `rivet verify` refuses rather than guess a lower count: a gap, a repeat, a
  second list, a nested `1.1.` list, numbering inside a sentence that runs
  past the list (`1. ... 2. ...`, which is what a folded `>` description makes
  of a list, or a clause line carrying more clauses),
  or a code fence (a line of three or more backticks or tildes) anywhere in a
  description that also has a line opening with a number. Detection does not
  read inside fences, because getting their scope wrong hides clauses. End
  the description with `# rivet: clauses = N` to settle it.

A description with no clause list keeps the plain flow: evidence alone
advances it.

```
rivet verify <ID> --explain-clauses     # what detection sees; writes nothing
```

## Recording a discharge

```
rivet verify <ID> --clauses-discharged 1-3
rivet verify <ID> --clauses-discharged 1,2 --note "3 pending: <issue>"
```

`--clauses-discharged` takes numbers and inclusive ranges. `rivet verify`
refuses:

| Case | Why |
|------|-----|
| clauses stated, no `--clauses-discharged` | the judgement must be stated |
| some clauses not named, no `--note` | a partial discharge needs a reason |
| a clause number that does not exist | it discharges nothing |
| the flags on a description with no clause list | nothing to discharge |
| a full discharge over an earlier note, no `--note` | the old note would still call clauses pending |

The evidence check still runs: the flags never stand in for a
`verifies` link or marker.

The discharge is written into the artifact's `fields:` with the status:

```yaml
fields:
  discharged-clauses: [1, 2]
  discharge-note: "3 pending: <issue>"
  discharge-fingerprint: sha256:…
```

`discharge-fingerprint` is the sha256 of the clause opening lines. Under the
`# rivet: clauses = N` override rivet does not know which lines are the
clauses, so it fingerprints the whole description instead, and any edit to it
makes the record stale. The fingerprint is what makes clause numbers safe to
record.

## When the clauses change

Prose clauses renumber on any edit. When the clauses no longer match the
fingerprint, `rivet validate` reports **`discharge-stale`** (warning): the
recorded judgement is about text that is gone. Re-run `rivet verify` with the
flags to record it again. A verified artifact can be recorded again at any
time, for instance when a pending clause lands; the evidence is checked again
each time.

If an edit removes the clause list altogether, the record stays stale and
`rivet verify` has nothing to record against: delete the three `discharge-*`
fields from the artifact, or restore the list.

## In the reports

`rivet coverage --tests` prints the recorded discharge next to each
requirement's marker count, and `rivet trace` / `rivet trace-results` print it
for the requirement traced (#1168):

```
  REQ-1  1 test marker  clauses 2/3
  REQ-2  1 test marker  clauses —
```

| Cell | Meaning |
|------|---------|
| `2/3` | the recorded discharge names 2 of the 3 clauses the description states |
| `0/3` | the description states 3 clauses and no discharge is recorded |
| `stale` | the clauses changed since the record (`discharge-stale`); the old fraction is not shown |
| `—` (or no line in `trace`) | detection finds no clause list it can count: none at all, or ambiguous numbering (`rivet verify --explain-clauses` tells which) |

In `--format json`, `coverage --tests` adds a `discharge` object keyed by
artifact id, and `trace-results` adds `discharge` for the root, each as
`{"discharged": 2, "total": 3, "stale": false}`. A stale record has
`"discharged": null`, and `"total": null` too when the clause list is gone.
A requirement with no countable clause list and no discharge record has no
entry.

## Not covered

Only lines that OPEN with a number are read. A list behind another marker
(`- 1) ...`, a `> 1. ...` blockquote) or numbered as `(1)` is not detected, and
such a description verifies as one with no clause list; end it with
`# rivet: clauses = N` to state its clauses.

Per-clause markers (`verifies <ID> clause 3`) and a blocking
`partially-verifies` are out of scope; the discharge is a recorded human
judgement, not a proof that each clause is tested.
"#;

const VERIFICATION_CRITERIA_DOC: &str = r#"# Verification criteria — wishes vs gaps

A requirement is verifiable only if its text says what could fail it. ASPICE
PAM 4.1 makes this a property of the requirement itself: "verifiability (i.e.,
verification criteria being inherent in the requirements text)" (SYS.2.BP1
Note 2). An agreed requirement that states no criteria cannot be challenged by
anything. It is a **wish**.

`rivet coverage --tests` reports requirements with no test markers, but that
list mixes three different things:

| Kind | Shape | What to do |
|---|---|---|
| **Wish** | approved or later, no `verification-criteria` | state the criteria, or move it back to `proposed` |
| **Gap** | has `verification-criteria`, no test or result yet | write the test the criteria describe |
| **Design element** | `design-decision`, `feature` | verified through the code tests of what it satisfies |

## The rule

`dev` (0.6.0+) and `aspice` (0.3.0+) ship a validation rule,
`V-requirement-has-verification-criteria`. It fires at **info** severity on:

- `dev`: `requirement`
- `aspice`: `system-req` and `sw-req` (stakeholder requirements are not
  covered; the PAM asks for verification criteria from the system level down)

when the status is `approved`, `implemented`, `verified`, `released` or
`accepted`, and `verification-criteria` is missing, empty, or only whitespace.
`draft` and `proposed` requirements may still be wishes, so they are not
reported.

It is `info`, not `warning`, deliberately: every agreed requirement in an
existing project fires on the first run, and a project whose CI fails on
warnings must not turn red because it picked up a schema minor version.

## Stating criteria

```yaml
- id: REQ-042
  type: requirement
  title: Export is reproducible
  status: approved
  fields:
    verification-criteria: >
      Exporting the same store twice produces byte-identical HTML;
      a test exports twice and compares the trees.
```

## Listing and gating on wishes

```sh
# every wish, from validate's JSON (no result cap)
rivet validate --format json \
  | jq -r '.diagnostics[] | select(.rule == "V-requirement-has-verification-criteria") | .artifact_id'

# every requirement with no criteria, drafts included (no status filter);
# `rivet query` caps at 100 results, so pass --limit
rivet query --limit 100000 \
  '(and (= type "requirement") (not (matches verification-criteria "[[:graph:]]")))'
```

To make wishes fail CI, count the first command's output and fail on a non-zero
count. `rivet validate --fail-on info` would also fail, but on every info
diagnostic, not just this rule.

`has-field "verification-criteria"` alone is not enough: it is true for a field
that is present but empty. `matches … "[[:graph:]]"` is false for a missing
field, `""`, and whitespace alike.
"#;

const RECORDED_RESULTS_DOC: &str = r#"# Recorded test results as evidence

A source marker (`// rivet: verifies REQ-042`) says a test *exists*. A recorded
result says it *ran* and how it came out. Some requirements can only be
verified in a run: a hardware-in-the-loop bench, silicon, a field
measurement. They have no source marker to find.

## Where results live

Declare the directory once in `rivet.yaml`:

```yaml
results: results
```

Each file in it is one test run. `rivet import-results --format junit` writes
them from JUnit XML; a bench or silicon run can be written by hand or by the
rig's own tooling:

```yaml
run:
  id: hitl-2026-10-27
  timestamp: "2026-10-27T10:00:00Z"
  source: with-device              # optional: what produced the run
  environment: hitl-pixhawk-6x     # optional: CI, bench, silicon lot, ...
  commit: 8d92f189                 # optional: firmware / code under test
results:
  - artifact: REQ-PIX-001          # the requirement itself, or a verification
    status: pass                   # pass | fail | skip | error | blocked
  - artifact: REQ-PIX-002
    status: fail
    message: failsafe engaged after 3.4 s (limit 2 s)
```

## How a result counts

For a requirement, rivet reads the **latest** result (newest `timestamp`) of
the requirement itself and of every artifact that traces to it (the same walk
as `rivet trace-results`, up to 4 hops), one per `environment`: a newer pass on
one environment does not replace a failure on another, and a run with no
environment is one more environment. Then it classifies:

| State | When |
|---|---|
| **passing** | some latest result is `pass`, and none is `fail` or `error` |
| **failing** | a latest result is `fail` or `error`. A failure outweighs any pass |
| **not exercised** | results exist, but every one is `skip` or `blocked` |
| **no results** | nothing recorded |

A skip did not exercise the requirement, so it reads like having no result,
not like a failure. Only **passing** counts as evidence.

## Where it must pass: `verify-on`

A requirement verified on several targets can list them:

```yaml
- id: REQ-PIX-001
  type: requirement
  fields:
    verify-on: [hitl-pixhawk-6x, rpi5]   # or one name: verify-on: rpi5
```

Each name is matched exactly against a run's `environment`. A pass on
`hitl-pixhawk-6x` then says nothing about `rpi5`: the requirement reads **not
exercised** until a latest result on `rpi5` passes too, and the release gate
names what is missing ("not exercised on rpi5"). A pass recorded with no
environment matches no listed name. A failure still reads **failing**. A
non-text entry matches nothing, so a malformed list withholds the requirement
instead of being ignored. Without `verify-on`, a pass in any environment
counts, as before. `rivet import-results --format junit --environment <name>`
records where a JUnit run happened.

## Used by

- `rivet coverage --tests`: a requirement with no source marker but a passing
  recorded result is listed under "Covered by recorded results" with the run
  and environment that covered it. A failing or only-skipped record leaves it
  uncovered, and the line says why. The JSON gains `covered_by_results` and
  `uncovered_evidence`, both omitted when empty.
- `rivet release status` / `release check` under `release: { require:
  results }`: a release-scoped artifact is ready only with a passing recorded
  result, and with one in each `verify-on` environment, on top of everything
  `require: evidence` checks. See `rivet docs release-status`.

`rivet trace-results <ID>` shows the same results as a tree. Its exit code
still treats a skip as failing.
"#;

const SCHEMA_CITED_SOURCES_DOC: &str = r#"# Cited-source typed field

The `cited-source` field is a first-class typed schema construct that
stamps an artifact with a hash-verifiable reference to an external
source. Run `rivet validate` to detect drift; run `rivet check sources
--update` to refresh the stamps.

It is a `common` base field, so **any** artifact type can carry it without
tripping `unknown-field` — including verification artifacts (`sw-req`,
`unit`, `sys-verification`), which is exactly where a tamper-evident citation
on the requirement→test→evidence chain is wanted. The drift checker discovers
the field by name, so it runs on those types too.

Phase 1 (current) implements the `kind: file` backend only. Remote kinds
(`url`, `github`, `oslc`, `reqif`, `polarion`) are recognised by the
schema and round-trip cleanly, but their backends ship in Phase 2.

## Field shape

```yaml
- id: REQ-001
  type: requirement
  fields:
    cited-source:
      uri: ./testdata/source.txt           # required
      kind: file                           # required: file | url | github | oslc | reqif | polarion
      sha256: ba78…                        # optional but warned-on if missing
      last-checked: 2026-04-27T00:00:00Z   # optional ISO-8601 UTC
```

## Per-kind backend behaviour

| kind     | Phase 1 behaviour                                        | Phase 2 (planned)                       |
|----------|----------------------------------------------------------|-----------------------------------------|
| file     | re-read file on disk, recompute sha256, compare          | unchanged                               |
| url      | accepted by schema, skipped at validate                  | HTTP fetch with `--check-remote-sources`|
| github   | accepted by schema, skipped at validate                  | GitHub API with `GITHUB_TOKEN`          |
| oslc     | accepted by schema, skipped at validate                  | gated by `oslc` feature flag            |
| reqif    | accepted by schema, skipped at validate                  | gated by `reqif` feature flag           |
| polarion | accepted by schema, skipped at validate                  | gated by `polarion` feature flag        |

## URI resolution (kind: file)

- Bare relative paths (`./doc.md`, `testdata/x.txt`) are resolved
  against the project root (the directory containing `rivet.yaml`).
- Absolute paths (`/etc/hosts`) are used as-is.
- The `file://` scheme is honoured: `file:///abs/path` is absolute,
  `file://relative/path` is joined to the project root.

## Diagnostics

Rule names emitted by `rivet validate`:

- `cited-source-shape` (Error) — the field is malformed (missing uri /
  kind, unknown kind, scheme outside the allowlist).
- `cited-source-drift` (Warning by default; Error with
  `--strict-cited-sources`) — sha256 stamp does not match the file on
  disk, or the stamp is missing entirely.
- `cited-source-stale` (Info by default; Error with
  `--strict-cited-source-stale`) — `last-checked` is missing,
  unparseable, or older than 30 days. The 30-day threshold is a global
  default; per-schema overrides are deferred to a follow-up feature.
- `cited-source-skipped` (Info, only with `--check-remote-sources`) —
  remote kind acknowledged but not yet verified (Phase 1).

## Security model — URI scheme allowlist

The cited-source field rejects any URI scheme outside this allowlist at
validate time:

    file, http, https, github, oslc, reqif, polarion

Bare relative paths (no scheme) are accepted only for `kind: file`.
Arbitrary schemes (`javascript:`, `ftp:`, custom protocols) are blocked
before any backend touches them — defence against exfiltration / SSRF
from untrusted YAML.

Network-touching backends (`url`, `github`, `oslc`, `reqif`, `polarion`)
remain opt-in via `--check-remote-sources` (Phase 2 work).

## CLI surface

```bash
# Default validate — checks kind: file only, no network.
rivet validate

# Treat cited-source-drift as a hard failure (CI gate).
rivet validate --strict-cited-sources

# Treat cited-source-stale (last-checked > 30d, missing, or unparseable)
# as a hard failure. Pair with --strict-cited-sources for a full audit
# gate.
rivet validate --strict-cited-source-stale

# Phase 2 — flag accepted by Phase 1, no-op for now.
rivet validate --check-remote-sources

# Audit & refresh workflow.
rivet check sources                       # list every cited-source + status
rivet check sources --update              # interactive y/N per drift
rivet check sources --update --apply      # batch refresh

# Read-only audit gate. Exit 1 on any drift / missing-hash / read-error
# / shape-error / stale (last-checked > 30d). Never modifies any YAML.
# Mutually exclusive with --update — audit and fix are separate
# invocations so CI never sees a "ran-then-fixed" mutation pattern.
rivet check sources --strict
```

## Audit gate pattern (issue #249)

For platform engineers who want a clean read-only audit gate in CI:

```bash
# In CI: read-only check. Fails if any cited-source has drifted, is
# missing a hash, has a read error, or has a stale last-checked.
rivet check sources --strict

# Equivalent gate via `rivet validate`:
rivet validate --strict-cited-sources --strict-cited-source-stale
```

The `check sources --strict` form emits a richer per-artifact table
(useful for debugging which file drifted); the `validate` form is
preferred when you want a single command to gate the whole project.

## last-checked semantics

`last-checked` is a stamp **and** a freshness signal. The
`cited-source-stale` Info diagnostic fires when `last-checked` is
missing, unparseable, or older than the threshold (30 days by default
in v0.7.x). Per-schema thresholds are deferred to a follow-up feature.

The `rivet check sources --update --apply` flow always rewrites
`last-checked` to the current UTC time when it touches an artifact.

## Migration note (Phase 1 caveat)

Existing schemas declaring `upstream-ref: string` (currently `dev`'s
`requirement` plus references in `aadl` and `supply-chain`) are NOT
migrated by Phase 1. The migration recipe needs the `rivet schema
migrate` machinery from issue #236. Phase 1 simply adds `cited-source`
as an additional optional field next to `upstream-ref` — projects can
opt in incrementally.

## Related

- Issue #237 — feature design and rollout phases.
- Issue #236 — `rivet schema migrate` (required for the upstream-ref
  migration recipe).
- `rivet docs cli` for the full flag reference.
"#;

const IMPACT_DOC: &str = r#"# Change Impact Analysis

Detect which artifacts changed and compute the transitive set of affected
artifacts via the link graph.

## Usage

    rivet impact --since main           # Compare against main branch
    rivet impact --since vX.Y.Z         # Compare against a release tag
    rivet impact --baseline ./old/      # Compare against a directory
    rivet impact --since HEAD~5 --depth 2  # Limit traversal depth
    rivet impact --since main --format json

## How It Works

1. **Content hashing**: Each artifact gets a deterministic hash of its
   title, description, status, fields, tags, and links.
2. **Diff**: Changed artifacts are those with different hashes between
   current state and baseline.
3. **BFS traversal**: From each changed artifact, walks the link graph
   (both forward and backward links) to find affected artifacts.
4. **Depth separation**: Direct dependents (depth 1) vs transitive (depth 2+).

## Output

    Changed artifacts (2):
      REQ-023  (status: draft → approved)
      DD-018   (description modified)

    Directly affected (1):
      FEAT-040 (← satisfies REQ-023)

    Impact summary: 2 changed, 1 direct, 0 transitive, 3 total

Related: [[REQ-024]], [[DD-019]], [[FEAT-041]]
"#;

const NEEDS_JSON_DOC: &str = r#"# sphinx-needs JSON Import

Import artifacts from sphinx-needs `needs.json` export files. Provides a
migration path for projects using sphinx-needs-based toolchains like
Eclipse SCORE.

## Configuration

```yaml
sources:
  - path: imported/needs.json
    format: needs-json
    config:
      type-mapping.stkh_req: stkh-req
      type-mapping.comp_req: comp-req
      type-mapping.sw_req: sw-req
      id-transform: underscores-to-dashes
      link-type: satisfies
```

## Options

- **type-mapping.<src>: <dst>** — Map sphinx-needs type names to rivet schema
  types. Unmapped types default to underscore-to-dash conversion.
- **id-transform** — `underscores-to-dashes` (default) or `preserve`.
- **link-type** — Link type for the `links` array (default: `satisfies`).

## How It Works

1. Parses the `needs.json` structure (versions → needs map)
2. Applies type mapping and ID transform to each need
3. Converts `links` arrays to rivet `Link` structs
4. Preserves extra fields (excluding sphinx-needs display metadata)
5. Returns `Vec<Artifact>` ready for the standard pipeline

## Migrating from sphinx-needs

1. Export: `sphinx-build -b needs . _build` (produces `needs.json`)
2. Add to rivet.yaml with type mappings matching your sphinx-needs types
3. Run `rivet validate` to check all links resolve
4. Iterate on type mappings until validation passes

Related: [[REQ-025]], [[DD-020]], [[FEAT-042]]
"#;

const BAZEL_DOC: &str = r#"# Bazel MODULE.bazel Integration

Parse Bazel MODULE.bazel files to discover cross-repo dependencies for
traceability validation without requiring Bazel to be installed.

## Supported Constructs

The parser handles the MODULE.bazel subset of Starlark:

- `module(name, version, compatibility_level)`
- `bazel_dep(name, version, dev_dependency)`
- `git_override(module_name, remote, commit)`
- `archive_override(module_name, urls, strip_prefix, integrity)`
- `local_path_override(module_name, path)`
- `single_version_override(module_name, version)`

Unsupported constructs (`load()`, variable assignments, conditionals) emit
diagnostics and parsing continues with error recovery.

## Architecture

Three-layer parser using rowan for lossless CST:

1. **Lexer** — Hand-written tokenizer producing `(SyntaxKind, &str)` pairs
2. **Parser** — Recursive descent building rowan `GreenNode` CST
3. **HIR** — Typed extraction: `BazelModule` with deps and overrides

## Usage

```rust
use rivet_core::bazel::parse_module_bazel;

let module = parse_module_bazel(source);
for dep in &module.deps {
    println!("{} @ {}", dep.name, dep.version);
}
for d in &module.diagnostics {
    eprintln!("warning: {}", d);
}
```

Related: [[REQ-027]], [[REQ-028]], [[DD-023]], [[FEAT-046]]
"#;

const FORMAL_VERIFICATION_DOC: &str = r#"# Formal Verification

Rivet uses a three-layer verification pyramid to prove correctness of its
validation engine, supporting ISO 26262 tool qualification at TCL 1.

## Layer 1: Kani (Bounded Model Checking)

Proof harnesses in `rivet-core/src/proofs.rs` behind `#[cfg(kani)]`.
Proves absence of panics and basic properties for core algorithms:

- `parse_artifact_ref()` — no panics for any string input
- `Store::insert()` — no panics, duplicates return error
- `Schema::merge()` — idempotent, no panics
- `compute_coverage()` — percentage always in [0.0, 100.0]
- `LinkGraph` — orphan detection, cycle detection correctness

Run: `cargo kani -p rivet-core` (requires Kani installation)

## Layer 2: Verus (Functional Correctness) — Planned

Inline `requires`/`ensures` annotations proving:
- Soundness: PASS implies all rules satisfied
- Completeness: rule violated implies diagnostic emitted
- Backlink symmetry: forward A→B implies backward B←A

## Layer 3: Rocq (Metamodel Proofs) — Planned

Schema semantics modeled in Rocq via coq-of-rust:
- Schema satisfiability (rules not contradictory)
- ASPICE V-model completeness
- Validation termination

Related: [[REQ-030]], [[DD-025]]..[[DD-027]], [[FEAT-049]]..[[FEAT-051]]
"#;

// ── Embed syntax documentation ─────────────────────────────────────────

const EMBED_SYNTAX_DOC: &str = r#"# Computed Embed Syntax

Rivet documents and the CLI support `{{name}}` syntax for embedding live
project data. Embeds are resolved at render time (dashboard, HTML export)
or via `rivet embed QUERY`.

## CLI Usage

```
rivet embed stats              # full stats table (text)
rivet embed stats:types        # artifact counts by type
rivet embed coverage -f html   # coverage bars as HTML fragment
```

## Embed Types

### {{stats}} — Project statistics

```markdown
{{stats}}               Full stats table (types, status, validation)
{{stats:types}}         Artifact counts by type only
{{stats:status}}        Counts by status only
{{stats:validation}}    Validation summary only
```

### {{coverage}} — Traceability coverage

```markdown
{{coverage}}            All traceability rules with percentage bars
{{coverage:rule-name}}  Single rule with uncovered artifact IDs
```

### {{diagnostics}} — Validation diagnostics

```markdown
{{diagnostics}}         All validation issues (errors + warnings)
{{diagnostics:error}}   Errors only
{{diagnostics:warning}} Warnings only
```

### {{matrix}} — Traceability matrix

```markdown
{{matrix}}                          One matrix per traceability rule
{{matrix:requirement:feature}}      Specific source-to-target matrix
```

### {{artifact:ID}} — Inline artifact card

```markdown
{{artifact:REQ-001}}          Compact artifact card (ID, type, title)
{{artifact:REQ-001:full}}     Full card with description, tags, links
```

### {{links:ID}} — Link table for an artifact

```markdown
{{links:REQ-001}}             Incoming and outgoing link table
```

### {{table:TYPE:FIELDS}} — Filtered artifact table

```markdown
{{table:requirement:id,title,status}}         Table of requirements
{{table:hazard:id,title,description}}         Table of hazards
```

Generates an HTML/text table listing all artifacts of TYPE with the
specified FIELDS as columns. Fields are resolved from the artifact's
standard properties (id, title, status, type, tags) and custom fields.

## Error Handling

- Unknown embed names render as a visible `embed-error` element
- Malformed queries (missing colon separator, unknown sub-key) produce
  a descriptive error message in the output
- Embeds never silently produce empty output

## In HTML Export

Computed embeds in exported HTML include a provenance footer with the
git commit hash and timestamp, so reviewers can trace when the data
was generated.

## In the Dashboard

Embeds are resolved server-side and injected into the document view.
They update live when artifacts change (no page reload needed in the
HTMX dashboard).

## Security

- Embed names are a fixed allow-list; no user-defined embeds
- No embed can trigger file I/O, shell execution, or unbounded computation
- See STPA-Sec constraint SSC-IMPL-003
"#;

// ── Schemas overview documentation ─────────────────────────────────────

const SCHEMAS_OVERVIEW_DOC: &str = r#"# Schemas Overview

Rivet ships 13 built-in schemas covering safety, automotive, AI compliance,
cybersecurity, supply chain, and general development. Schemas are loaded by
name in `rivet.yaml` and merged in order.

## Core Schemas

| Schema         | Types | Preset           | Description                              |
|----------------|-------|------------------|------------------------------------------|
| common         | 0     | (all presets)    | Base fields (id, title, status, tags, links) and 8 link types |
| dev            | 3     | `dev`            | requirement, design-decision, feature    |
| research       | 5     | —                | market-analysis, patent, tech-eval, competitor-analysis, academic-ref |
| supply-chain   | 4     | —                | sbom-component, build-attestation, vulnerability, release-artifact (CRA, SBOM, SLSA) |
| manifest       | 2     | —                | provides, consumes — repository boundary manifest, exported by `rivet manifest export` (see `rivet docs manifest`) |

## Safety Schemas

| Schema         | Types | Preset           | Description                              |
|----------------|-------|------------------|------------------------------------------|
| stpa           | 10    | `stpa`           | STPA Steps 1-4: losses, hazards, system-constraints, control-structure, UCAs, controller-constraints, loss-scenarios |
| stpa-sec       | 6     | —                | STPA-Sec extension: sec-loss, sec-hazard, sec-constraint, sec-uca, sec-scenario, sec-control-action (CIA triad, attacker model) |
| stpa-ai        | 5     | `stpa-ai`        | STPA-for-AI: ml-data-source, ml-hazard, ml-uca, ml-scenario, ml-monitor (training provenance, retraining loops) |
| safety-case    | 6     | `safety-case`    | GSN v3: goal, strategy, solution, context, justification, away-goal |

## Automotive and Industrial Schemas

| Schema         | Types | Preset           | Description                              |
|----------------|-------|------------------|------------------------------------------|
| aspice         | 14    | `aspice`         | Automotive SPICE 4.0: SYS.1-5, SWE.1-6 (V-model from stakeholder req to verification) |
| cybersecurity  | 10    | `cybersecurity`  | ISO 21434 / UNECE R155: SEC.1-4, TARA, cybersecurity goals, claims, controls |
| aadl           | 3     | `aadl`           | AADL architecture: aadl-component, aadl-analysis, aadl-flow (via spar integration) |
| score          | 20    | —                | Eclipse SCORE metamodel: ISO 26262 V-model, FMEA, DFA, process support |

## Regulatory Schemas

| Schema         | Types | Preset           | Description                              |
|----------------|-------|------------------|------------------------------------------|
| eu-ai-act      | 8     | `eu-ai-act`      | EU AI Act Annex IV: risk-assessment, risk-mitigation, data-governance, human-oversight, accuracy-spec, robustness-spec, transparency-doc, post-market-plan |

## Bridge Schemas

Bridge schemas add cross-domain link types and traceability rules between
two schemas. They are loaded automatically when both schemas are present,
or can be added explicitly.

| Bridge                          | Connects              | Key link types                          |
|---------------------------------|-----------------------|-----------------------------------------|
| eu-ai-act-stpa.bridge           | eu-ai-act + stpa      | risk-identified-by-stpa, mitigation-from-constraint |
| eu-ai-act-aspice.bridge         | eu-ai-act + aspice    | ai-req-traces-to-stkh, ai-verified-by   |
| safety-case-stpa.bridge         | safety-case + stpa    | goal-supported-by-analysis, solution-from-constraint |
| safety-case-eu-ai-act.bridge    | safety-case + eu-ai-act | goal-for-compliance, solution-from-assessment |
| stpa-dev.bridge                 | stpa + dev            | hazard-traces-to-req, constraint-implements-req |
| supply-chain-dev.bridge         | supply-chain + dev    | requirement-addresses-vulnerability, feature-produces-release |

Bridge files live in `schemas/` with the `.bridge.yaml` extension.

## Presets

`rivet init --preset NAME` configures schemas automatically:

| Preset         | Schemas loaded                  |
|----------------|---------------------------------|
| dev            | common, dev                     |
| aspice         | common, aspice                  |
| stpa           | common, stpa                    |
| stpa-ai        | common, stpa, stpa-ai           |
| cybersecurity  | common, cybersecurity           |
| aadl           | common, dev, aadl               |
| eu-ai-act      | common, eu-ai-act               |
| safety-case    | common, safety-case             |

## Combining Schemas

Schemas are additive. List multiple schemas to combine domains:

```yaml
project:
  schemas:
    - common
    - stpa
    - stpa-sec
    - eu-ai-act       # adds AI Act types
    # Bridge loaded automatically when both eu-ai-act and stpa are present
```

## Validation Features

Schemas drive validation. Key diagnostic rules include:

- **unknown-type** — artifact uses a type not defined in any loaded schema
- **unknown-link-type** — link uses a type not in the schema
- **unknown-field** — artifact has a field not declared for its type
- **type-aware coercion** — field values are coerced to the declared type
  (e.g., `"42"` to `42` for number fields) before validation
- **conditional rules** — `when`/`then` rules enforce state-dependent requirements
  (see `rivet docs conditional-rules`)
- **traceability rules** — schemas define required link chains (e.g., every
  requirement must be verified-by at least one test)
"#;

// ── Schema doc constants (concat with references) ──────────────────────

const EU_AI_ACT_DOC: &str = concat!(
    include_str!("../../schemas/eu-ai-act.yaml"),
    r#"

## References

- EU AI Act full text: https://artificialintelligenceact.eu/
- Annex IV (Technical Documentation): https://artificialintelligenceact.eu/annex/4/
- Article 9 (Risk Management): https://artificialintelligenceact.eu/article/9/
"#
);

const SAFETY_CASE_DOC: &str = concat!(
    include_str!("../../schemas/safety-case.yaml"),
    r#"

## References

- GSN Community Standard v3 (2021).
  https://scsc.uk/gsn
- Kelly, T.P. (1998). *Arguing Safety — A Systematic Approach to
  Managing Safety Cases*. PhD thesis, University of York.
"#
);

const STPA_AI_DOC: &str = concat!(
    include_str!("../../schemas/stpa-ai.yaml"),
    r#"

## References

- Leveson, N.G. & Thomas, J.P. (2018). *STPA Handbook*.
- Abdulkhaleq, A. et al. STPA for ML-based systems.
- ISO/IEC 23894:2023 — AI Risk Management.
"#
);

const STPA_SEC_DOC: &str = concat!(
    include_str!("../../schemas/stpa-sec.yaml"),
    r#"

## References

- Leveson, N.G. & Thomas, J.P. (2018). *STPA Handbook*, Chapter 2
  (security extension).
- Young, W. & Leveson, N.G. (2014). *An Integrated Approach to Safety
  and Security Based on Systems Theory*. CACM 57(2).
"#
);

const SUPPLY_CHAIN_DOC: &str = concat!(
    include_str!("../../schemas/supply-chain.yaml"),
    r#"

# Supply Chain Schema

## What it covers

The supply-chain schema tracks four categories of software supply chain
artifacts for regulatory compliance (EU Cyber Resilience Act, NTIA SBOM,
SLSA):

- **SBOM components** (`sbom-component`) — software bill of materials entries
  with name, version, license (SPDX), package URL (purl), and supplier.
- **Build attestations** (`build-attestation`) — SLSA-style provenance
  linking a release artifact to its builder, source repo, commit ref, and
  cryptographic digest.
- **Vulnerabilities** (`vulnerability`) — known CVEs with severity (CVSS),
  remediation status, and links to affected components.
- **Release artifacts** (`release-artifact`) — binaries, containers, or
  packages with digest, signing status, and SBOM component manifest.

## Enabling the schema

Add `supply-chain` to the `schemas` list in `rivet.yaml`:

```yaml
project:
  name: my-project
  schemas:
    - common
    - dev
    - supply-chain         # adds SBOM, attestation, vuln, release types
```

To also bridge supply chain artifacts to dev requirements and features,
loading both schemas auto-loads the `supply-chain-dev.bridge`, which adds
`requirement-addresses-vulnerability` and `feature-produces-release` link
types.

Auto-discovery covers rivet's BUILT-IN bridges only. A bridge file you
drop into `schemas/` is never auto-discovered, however complete its
`extends:` list — an on-disk file can only OVERRIDE a built-in name. Name
your own bridge in `schemas:` to load it; `rivet init` lists any it finds
on disk, and a declared bridge whose bases are not all loaded is an error
rather than a silent no-op (REQ-356).

## Example artifacts

### SBOM component

```yaml
artifacts:
  - id: SBOM-001
    type: sbom-component
    title: serde
    status: active
    fields:
      component-name: serde
      version: "1.0.200"
      license: MIT OR Apache-2.0
      purl: pkg:cargo/serde@1.0.200
      supplier: David Tolnay
```

### Build attestation

```yaml
artifacts:
  - id: BA-001
    type: build-attestation
    title: v1.2.3 release build
    status: active
    fields:
      builder: github-actions
      source-repo: https://github.com/org/repo
      source-ref: abc123def456
      digest: sha256:deadbeef...
      build-timestamp: "2026-03-15T10:30:00Z"
      slsa-level: "3"
    links:
      - type: attests-build-of
        target: REL-001
```

### Vulnerability

```yaml
artifacts:
  - id: VULN-001
    type: vulnerability
    title: "CVE-2025-12345: buffer overflow in libfoo"
    status: active
    fields:
      cve-id: CVE-2025-12345
      severity: high
      cvss-score: "8.1"
      vuln-status: investigating
      remediation: Upgrade libfoo to >= 2.1.0
    links:
      - type: affects
        target: SBOM-042
```

### Release artifact

```yaml
artifacts:
  - id: REL-001
    type: release-artifact
    title: myapp-v1.2.3-linux-x86_64.tar.gz
    status: active
    fields:
      artifact-name: myapp-v1.2.3-linux-x86_64.tar.gz
      version: "1.2.3"
      digest: sha256:deadbeef...
      signing-status: signed
      artifact-type: archive
    links:
      - type: contains
        target: SBOM-001
      - type: contains
        target: SBOM-002
```

## Link types

| Link type              | Inverse              | Description                                     |
|------------------------|----------------------|-------------------------------------------------|
| `attests-build-of`     | `build-attested-by`  | Build attestation certifies provenance of release |
| `affects`              | `affected-by`        | Vulnerability affects an SBOM component          |
| `contains`             | `contained-in`       | Release artifact contains an SBOM component      |

With the `supply-chain-dev` bridge:

| Link type                            | Inverse                              | Description                                       |
|--------------------------------------|--------------------------------------|---------------------------------------------------|
| `requirement-addresses-vulnerability`| `vulnerability-addressed-by-requirement` | Requirement addresses a known vulnerability   |
| `feature-produces-release`           | `release-produced-by-feature`        | Feature produces a release artifact               |

## Traceability rules

| Rule                               | Severity | Description                                          |
|------------------------------------|----------|------------------------------------------------------|
| `release-has-attestation`          | warning  | Every release artifact should have a build attestation |
| `vulnerability-has-affected-component` | error | Every vulnerability must link to an affected component |
| `critical-vuln-has-requirement`    | warning  | Critical/high vulns should be addressed by a requirement (bridge) |

## References

- EU Cyber Resilience Act (CRA):
  https://digital-strategy.ec.europa.eu/en/policies/cyber-resilience-act
- NTIA SBOM Minimum Elements:
  https://www.ntia.gov/page/software-bill-materials
- SLSA (Supply-chain Levels for Software Artifacts):
  https://slsa.dev/
- in-toto attestation framework:
  https://in-toto.io/
"#
);

const QUICKSTART_DOC: &str = include_str!("quickstart.md");

const SCHEMA_MIGRATE_DOC: &str = r#"# rivet schema migrate

`rivet schema migrate` rewrites artifact YAML when you switch presets or
upgrade a preset version. Phase 1 (issue #236) shipped the mechanical
diff + snapshot/abort. Phase 2 added the git-rebase-style conflict
resolution flow: when `--apply` hits a value-mapping conflict it writes
markers into the affected artifact YAML, sets state to CONFLICT, and
exits non-zero so CI catches an unfinished migration. The user resolves
the conflict in-place and runs `--continue`, or drops the artifact with
`--skip`.

## Quick start

```
rivet schema migrate --list                  # enumerate available recipes
rivet schema migrate --list --format json    # same, machine-readable
rivet schema migrate aspice                  # plan only (dry-run)
rivet schema migrate aspice --apply          # apply; pause on first conflict
rivet schema migrate aspice --continue       # resume after editing markers
rivet schema migrate aspice --skip           # drop the current conflicted artifact
rivet schema migrate aspice --edit ID        # re-open a previously-resolved conflict
rivet schema migrate aspice --status         # show state machine pointer
rivet schema migrate aspice --finish         # validate + delete snapshot
rivet schema migrate aspice --abort          # restore everything from snapshot
```

The default invocation is plan-only and never modifies the project tree.

`--apply` edits the lines of the files, so comments and the way a value is
written stay. It works out every file before it changes the first one. An
artifact it cannot edit by lines, for example one with `fields: {…}` over
several lines, is named, and no file is changed.

## Discovering recipes (`--list`)

`rivet schema migrate --list` walks the recipe registry and prints one
row per available recipe (built-in + every YAML under
`<schemas-dir>/migrations/`). Project-local recipes shadow built-ins
of the same name. The flag is target-free and read-only — always exits
0.

```
NAME                   ORIGIN     SOURCE         TARGET         DESCRIPTION
dev-to-aspice          built-in   dev            aspice         Mechanical mapping for the most common dev -> aspice transition.
dev-to-stpa            project-local  dev        stpa           Custom recipe for our STPA workflow.
    path: schemas/migrations/dev-to-stpa.yaml

Total: 2 (built-in: 1, project-local: 1)
```

JSON output (`--format json`) emits the same data in the
`schema-migrate-recipes` oracle shape:

```json
{
  "oracle": "schema-migrate-recipes",
  "recipes": [
    {
      "name": "dev-to-aspice",
      "source_preset": "dev",
      "target_preset": "aspice",
      "description": "...",
      "origin": "built-in",
      "path": null
    }
  ],
  "warnings": [],
  "total": 1
}
```

`--list` is mutually exclusive with the action flags (`--apply`,
`--abort`, `--status`, `--finish`, `--continue`, `--skip`, `--edit`).

## State machine

```
            (no migration)
                  │
                  ▼  rivet schema migrate <target>
              [PLANNED]
                  │
                  ▼  --apply
            [IN_PROGRESS]
                  │           ┌── conflict?
                  ▼           ▼
              [COMPLETE]   [CONFLICT]──┬── --continue ──▶ next conflict / [COMPLETE]
                  │                    ├── --skip     ──▶ next conflict / [COMPLETE]
                  │  --finish          ├── --edit     ──▶ stay [CONFLICT] on chosen artifact
                  ▼                    └── --abort    ──▶ snapshot restore (any state)
              (deleted)
```

`--abort` from any state restores the project tree from the snapshot
captured before `--apply` and deletes the migration directory.

## Conflict resolution flow (Phase 2)

When `--apply` encounters a value-mapping conflict (e.g. `priority: 5`
on a target type whose `priority` field is enum `[must|should|could|wont]`),
it:

1. Applies all mechanical / decidable-with-policy changes for that file.
2. Splices rebase-style markers into the conflicted artifact's
   field, like:

   ```yaml
   - id: REQ-001
     type: sw-req       # was: requirement (auto-renamed)
     fields:
       priority: <<<<<<< source: dev (priority: 5)
         5
         ======= target: aspice (sw-req.priority: [must|should|could|wont])
         <choose one>
         >>>>>>>
   ```
3. Sets state to `CONFLICT`, writes the artifact ID to
   `.rivet/migrations/<id>/current-conflict`, and exits non-zero.

You then:

* Open the file. Replace the marker block with a single value.
  (Anything that lands inside `<<<<<<<` … `>>>>>>>` is fine; the
  important part is removing all three marker lines.)
* Run `rivet schema migrate <target> --continue`. The CLI verifies no
  markers remain in the file, re-parses it as YAML, marks the artifact
  resolved in `manifest.yaml`, and moves to the next conflict (or
  `COMPLETE`).

If you'd rather drop the conflicted artifact from the migration entirely
(restoring its pre-migration form), run `--skip` instead. The artifact
is replaced by its snapshot copy; the rest of the migration carries on.

To revisit a previously-resolved conflict (e.g. you picked the wrong
value), run `rivet schema migrate <target> --edit <ID>`. The state
returns to `CONFLICT` with markers re-stamped on that artifact, ready
for another `--continue` / `--skip`.

A `MigrationConflict` invariant in `rivet docs check` flags any artifact
YAML that still contains marker lines, so you can't accidentally commit
an unresolved conflict.

## Storage layout

A migration is stored under `.rivet/migrations/<YYYYMMDD-HHMM>-<source>-to-<target>/`:

| File                  | Purpose                                                              |
|-----------------------|----------------------------------------------------------------------|
| `plan.yaml`           | Full diff: per-artifact, per-field action class.                     |
| `manifest.yaml`       | Recipe + state + change counts + per-artifact resolution status.     |
| `state`               | Single-line: `PLANNED | IN_PROGRESS | CONFLICT | COMPLETE`.          |
| `current-conflict`    | (Phase 2) Artifact ID `--apply` paused on. Absent when not in CONFLICT. |
| `snapshot/`           | Full pre-migration `artifacts/` + `rivet.yaml`.                      |

Only one migration may be in flight per project. The directory survives
across sessions — multi-day migrations are fine.

## Recipe format

Recipes live in `schemas/migrations/<source>-to-<target>.yaml` (or are
embedded in the binary). Phase 1 ships exactly one recipe:
`dev-to-aspice`. Adding more is just YAML.

```yaml
migration:
  name: dev-to-aspice
  source: { preset: dev }
  target: { preset: aspice }
  description: |
    Mechanical mapping for the most common dev -> aspice transition.

  type-rewrites:
    - from: requirement
      to: sw-req
    - from: feature
      to: sw-arch-component
    - from: design-decision
      to: design-decision     # identity rewrite

  link-rewrites:
    - from: satisfies
      to: derives-from

  policies:
    unmapped-fields: keep-as-orphan   # drop | keep-as-orphan | strict
    unmapped-link-types: drop         # keep | drop | strict
```

### Action classes

The diff engine assigns each per-artifact change to one of three
classes (mirrors `git rebase --interactive`'s pick / edit / drop):

| Class                   | Examples                                    | Auto-applied? |
|-------------------------|---------------------------------------------|---------------|
| `mechanical`            | `requirement` -> `sw-req`; `satisfies` -> `derives-from` | yes (always) |
| `decidable-with-policy` | Source field with no target mapping; resolved by `policies.unmapped-fields` | yes |
| `conflict`              | Field needs value-mapping (`priority: 5` -> enum); link target type changed | NO in Phase 1 |

### Policy: `unmapped-fields`

| Value             | Behaviour                                                         |
|-------------------|-------------------------------------------------------------------|
| `drop` (default)  | Silently drop the field. Loses data — use only for known throwaway fields. |
| `keep-as-orphan`  | Stash under `fields.legacy.<original-name>`. Recommended for production. |
| `strict`          | Treat as a conflict. `--apply` will bail.                        |

### Policy: `unmapped-link-types`

| Value          | Behaviour                                                              |
|----------------|------------------------------------------------------------------------|
| `keep` (default) | Keep the link as-is; `rivet validate` may flag it later if the type isn't declared in the new schema. |
| `drop`         | Drop the link.                                                         |
| `strict`       | Treat as a conflict. `--apply` will bail.                             |

## What is still deferred

- No dashboard `/migrations/<id>` surface (Phase 3)
- No `rivet recipes` subcommand / recipe distribution (Phase 3)
- No interactive TUI wizard
- No automatic rivet.yaml update — after the migration completes you
  still need to swap your loaded schemas (e.g. dev -> aspice). Migration
  touches artifacts, not config.
- No provenance entries auto-stamped on migrated artifacts (post-MVP)
- No automatic recipe registration beyond the shipped `dev-to-aspice`
  recipe; add new recipes under `<schemas-dir>/migrations/`.

## Tips

- Always run plan-only first and read `plan.yaml` before `--apply`.
- The snapshot is byte-faithful for `artifacts/` and `rivet.yaml`.
  `--abort` produces a byte-identical restore. (`docs/`, `.rivet/`,
  test results, etc. are not snapshotted because the migration doesn't
  touch them.)
- `--finish` is destructive (it deletes the snapshot). Run `rivet
  validate` first to convince yourself the migrated tree is healthy.
- If you need to redo a migration: `--abort` and start over.
- `rivet docs check` runs the `MigrationConflict` invariant — committing
  artifact YAML with `<<<<<<<` / `=======` / `>>>>>>>` lines fails the
  gate, so don't worry about pushing a half-resolved migration.
"#;

const DOCS_COVERAGE_DOC: &str = r#"# rivet docs check --coverage

The subcommand-coverage gate walks the live clap CLI tree and asserts that
every subcommand path has a documented topic in the embedded `rivet docs`
registry. It complements the existing `SubcommandReferences` invariant —
which catches docs referencing non-existent subcommands — by checking the
reverse direction: every subcommand that EXISTS should be DOCUMENTED.

## Quick start

```
rivet docs check --coverage              # local exploration: print, exit 0, no annotations
rivet docs check --coverage --warn-only  # CI rollout: print + emit ::warning:: annotations, exit 0
rivet docs check --coverage --strict     # enforcing CI: print, exit 1 on any uncovered
rivet docs check --coverage --format json
```

`--warn-only` and `--strict` are mutually exclusive. Pick one for CI
based on rollout phase:

| Mode | Exit code | GitHub Actions annotations | Use for |
|------|-----------|----------------------------|---------|
| `--coverage` (default) | 0 | none | local exploration |
| `--coverage --warn-only` | 0 | `::warning::` per gap | CI rollout — surface gaps inline on PRs without failing the build |
| `--coverage --strict` | 1 if any gap | none (use `--warn-only` for those) | enforcing CI once the inventory is clean |

The `::warning file=…::…` lines emitted by `--warn-only` are GitHub
Actions' workflow-command syntax — the runner picks them up from stdout
and renders them as PR review comments without failing the job.

## Coverage rules

A subcommand path X (e.g. `schema/show`) is covered if any of:

1. A topic with the same slug exists — slashes become dashes for slug
   lookup, so `schema/show` is covered by a topic slugged `schema-show`.
2. The path itself is a top-level subcommand whose name has a topic
   (e.g. `mcp` is covered by the `mcp` topic).
3. The parent subcommand has a topic, found by walking up the path (e.g.
   `schema/show` falls back to a `schema` topic when no `schema-show`
   topic exists).
4. The top-level subcommand has an entry in `COVERAGE_TOPIC_MAP` AND the
   referenced topic body actually mentions the subcommand name as a
   whole word (case-insensitive). This rule lets a single umbrella
   topic (typically `cli`) cover a family of subcommands — but only if
   the topic genuinely documents them. A catch-all entry pointing to a
   topic that never references the family is no coverage at all (issue
   #248 B5).
5. The subcommand is in the explicit allow-list (built-in commands like
   `help` that are inherently undocumented).

The body-mention check (rule 4) prevents the umbrella from quietly
papering over real gaps: if `lsp` maps to `cli` but the `cli` topic
body never says `lsp`, the path is reported as uncovered.

## Report format

Plain text:

```
rivet docs check --coverage

  Top-level subcommands:
    ✓ init               (doc: quickstart)
    ✓ validate           (doc: cli)
    ✗ variant            MISSING DOC
    ...

  Coverage: 42/55 (76%)
  Uncovered: variant, baseline, snapshot, runs, pipelines, templates,
             close-gaps, mcp
```

JSON output (`--format json`) matches the `docs check` envelope and lists
each subcommand path with `covered: bool` plus the topic slug that
provides coverage (when applicable).

## CI integration

Initial rollout — surface gaps without failing the build:

```yaml
- name: Subcommand-coverage gate (warn-only)
  run: cargo run --release -p rivet-cli -- docs check --coverage --warn-only
```

Once the inventory is clean, switch to enforcing:

```yaml
- name: Subcommand-coverage gate (strict)
  run: cargo run --release -p rivet-cli -- docs check --coverage --strict
```

The CI step is idempotent: it re-derives the subcommand tree from clap's
runtime metadata, so adding a new subcommand without a doc topic will
fail the gate immediately under `--strict`, or surface as a PR-review
warning under `--warn-only`.

## Allow-list

The following clap subcommands are exempt from the gate because they
ship no user-facing documentation surface:

| Subcommand          | Reason                                                       |
|---------------------|--------------------------------------------------------------|
| `help`              | clap-builtin help renderer                                    |
| `commit-msg-check`  | Internal pre-commit hook — usage is documented by the hook    |

Add new exemptions only when there's a real reason — the goal of the gate
is to surface gaps, not paper over them.
"#;

const DOCS_CHECK_DOC: &str = r#"# rivet docs check — invariant engine

`rivet docs check` runs a set of doc-vs-reality invariants over the
project's markdown docs and the binary's embedded `rivet docs <topic>`
bodies. Each invariant emits a typed violation describing the claim
(what the doc says) and reality (what the code or store says). Used as
a CI gate, it catches drift before users do.

## Quick start

```
rivet docs check                   # text report
rivet docs check --format json     # JSON report
rivet docs check --fix             # apply auto-fixes (currently
                                   # only ancillary package.json
                                   # version bumps)
```

## Markdown invariants

These invariants scan files on disk under `docs/`, plus README.md,
CHANGELOG.md, AGENTS.md, and CLAUDE.md (and any roots configured via
`rivet.yaml` `docs:`).

| Invariant                | Catches                                                    |
|--------------------------|------------------------------------------------------------|
| `SubcommandReferences`   | `rivet <word>` prose mentions for non-existent subcommands |
| `EmbedTokenReferences`   | `{{name:...}}` for unknown embed kinds                     |
| `VersionConsistency`     | Future versions mentioned in prose; package.json drift     |
| `ArtifactCounts`         | "N requirements" claims with no `{{stats}}` or AUDIT marker |
| `SchemaReferences`       | `schemas/foo.yaml` references that resolve nowhere          |
| `SoftGateHonesty`        | "X enforced in CI" prose for `continue-on-error: true` jobs |
| `ConfigExampleFreshness` | ```yaml fenced blocks that fail to parse                    |
| `ArtifactIdValidity`     | `REQ-NNN`-shaped IDs not in the artifact store              |
| `MigrationConflict`      | rebase-style markers in artifact YAML (`<<<<<<<` etc.)      |

## Embedded-doc invariants

Three invariants scan the strings shipped in the `rivet docs <topic>`
registry — the bodies the binary prints, not files on disk. The
markdown scanner does not see those strings, so without these checks
stale literals shipped in a release are invisible until a user
complains.

### `EmbeddedVersionLiterals`

Every `vX.Y.Z` / `X.Y.Z` token in a topic body must equal the workspace
version or appear in `rivet.yaml` `docs-check.allowed-version-literals`.
Use the allowlist for legitimate references:

```yaml
docs-check:
  allowed-version-literals:
    - "1.3.0"        # rmcp crate pin
    - "0.1.0"        # shipped schema header version
```

Entries without a leading `v` also match the `v`-prefixed form, so a
single `0.1.0` covers both shapes.

### `EmbeddedFlagReferences`

Every `rivet <subcmd> --<flag>` token in a topic body must reference a
flag declared on that subcommand in the live clap tree. Walks
parent-up so a flag declared on the root or on an intermediate
subcommand resolves correctly. When the *subcommand* itself is
unknown, the violation is left to `SubcommandReferences` to report —
not double-counted here.

### `EmbeddedTodoMarkers`

Embedded topic bodies must not contain `TODO`, `FIXME`, or `XXX`
markers. Author notes belong in commits or issue trackers, not in
user-facing doc strings shipped in release binaries.

## CI integration

```yaml
- name: Doc-check
  run: cargo run --release -p rivet-cli -- docs check
```

The gate exits non-zero on any violation. Run with `--format json` for
machine-readable output (the same envelope the dashboard ingests).
"#;

const COVERAGE_MATRIX_DOC: &str = r#"# rivet coverage --matrix

The V&V coverage view: a per-repo × per-technique matrix of which
verification techniques the project applies and which subset is gated
in CI. Reads `repo-status` artifacts (schema `vv-coverage`, see
`rivet docs schema/vv-coverage`) from the local project.

This is sub-issue 2 of [rivet#188](https://github.com/pulseengine/rivet/issues/188).
Sub-issue 1 (the schema) shipped in PR #232; sub-issue 3 (cross-repo
aggregator) is still open.

## Quick start

```sh
# Pretty-print the matrix in the terminal.
rivet coverage --matrix

# Markdown for pasting into a PR description or wiki.
rivet coverage --matrix --format markdown

# HTML fragment for embedding in a dashboard.
rivet coverage --matrix --format html > matrix.html

# Structured JSON for downstream tooling.
rivet coverage --matrix --format json | jq '.repos[].repo'
```

## What gets rendered

One row per `repo-status` artifact, sorted by `repo`. Columns are the
sorted union of `techniques-applied` ∪ `techniques-gated-in-ci`
across every row, so the matrix only contains techniques at least one
repo cares about.

Each cell is one of:

| State | Glyph | JSON       | Meaning                                  |
|-------|-------|------------|------------------------------------------|
| absent  | `·` | `"absent"`   | Technique not in `techniques-applied`. |
| applied | `○` | `"applied"`  | Applied but not gated in CI.           |
| gated   | `●` | `"gated"`    | Applied **and** gated in CI.           |

## Authoring `repo-status`

```yaml
- id: RS-RIVET
  type: repo-status
  title: rivet
  status: valid
  fields:
    repo: pulseengine/rivet
    techniques-applied: [proptest, miri, kani, mutation]
    techniques-gated-in-ci: [proptest, miri]
    notes: Reference V&V repo for the pulseengine workspace.
```

`repo` is the canonical `owner/name` form and is the join key the
cross-repo aggregator (sub-issue 3) will use. Techniques are open-ended
strings; see `rivet docs schema/vv-coverage` for the recommended set
(verus, kani, rocq, lean, proptest, loom, miri, fuzz, mutation, …).

## Output formats

- **`text`** (default) — fixed-width table with the legend on top.
  Designed for terminal eyeballing.
- **`markdown`** — pipe table with a separator row. Pastes verbatim into
  a PR body or `docs/` page.
- **`html`** — `<section><table>` fragment with `cell-{absent,applied,gated}`
  classes you can style from the dashboard's CSS. The matrix is escaped
  for safe inline embedding.
- **`json`** — structured `{command, columns, repos[]}` envelope. Each
  repo carries its raw `techniques_applied`/`techniques_gated_in_ci`
  lists plus a precomputed `cells[]` list (one entry per column) so
  consumers don't have to recompute set membership.

## Exit codes

`rivet coverage --matrix` is a report, not a gate — it always exits
`0` when invocation succeeds. CI gating belongs in the cross-repo
aggregator (sub-issue 3) where policy lives.

## Limitations

- Single-repo only. Aggregating across pulseengine repos is sub-issue 3.
- `--filter` and `--fail-under` apply to the traceability coverage
  view, not the matrix; combining them with `--matrix` is silently
  ignored.
- `--matrix` and `--tests` are mutually exclusive.
"#;

#[cfg(test)]
mod bridge_topic_tests {
    // #895: bridge-schema coverage rules were reachable via `rivet coverage`
    // long before their definitions were reachable via `rivet docs`. These
    // tests pin the bridge topic set to the embedded bridge registry so a
    // new bridge cannot ship without a discoverable topic — the failure
    // mode that made this issue.
    use super::*;
    use rivet_core::embedded::BRIDGE_SCHEMAS;

    #[test]
    fn every_embedded_bridge_has_a_docs_topic() {
        let slugs: Vec<&str> = topic_slugs();
        for bridge in BRIDGE_SCHEMAS {
            let expected = format!("schema/{}", bridge.filename);
            assert!(
                slugs.contains(&expected.as_str()),
                "bridge `{}` has no `rivet docs` topic (expected slug `{}`). \
                 Add a DocTopic entry in TOPICS under the `Bridges` category \
                 (see #895).",
                bridge.filename,
                expected
            );
        }
    }

    #[test]
    fn bridge_topic_slug_registry_matches_topics() {
        // Cross-check the local slug list against actual TOPICS registration
        // so a topic added but forgotten in the overview stays visible.
        let slugs: Vec<&str> = topic_slugs();
        for slug in BRIDGE_TOPIC_SLUGS {
            assert!(
                slugs.contains(slug),
                "BRIDGE_TOPIC_SLUGS lists `{slug}` but TOPICS does not",
            );
        }
    }

    #[test]
    fn bridge_topics_are_categorized_as_bridges() {
        // The AC asks bridges appear under a `bridges/` group in the topic
        // list. Categories drive that grouping, so every bridge topic must
        // carry the `Bridges` category — not `Schemas`.
        for topic in TOPICS {
            if topic.slug.starts_with("schema/") && topic.slug.ends_with(".bridge") {
                assert_eq!(
                    topic.category, "Bridges",
                    "bridge topic `{}` must live under the `Bridges` category, got `{}`",
                    topic.slug, topic.category
                );
            }
        }
    }

    #[test]
    fn bridge_topic_content_carries_the_coverage_rule_shape() {
        // The user-visible payload of a bridge topic is the coverage-rule
        // definitions — a failing `rivet coverage` row needs the rule's
        // source-type / required-link / target-types to be actionable. This
        // pins that the topic body exposes those keys verbatim, so
        // `rivet docs schema/<bridge>` cannot regress into a title-only page.
        let stpa_dev = topic_content("schema/stpa-dev.bridge")
            .expect("schema/stpa-dev.bridge topic must be registered");
        assert!(
            stpa_dev.contains("traceability-rules:"),
            "stpa-dev bridge topic must expose traceability-rules; got:\n{stpa_dev}"
        );
        assert!(
            stpa_dev.contains("source-type"),
            "stpa-dev bridge topic must name source-type; got:\n{stpa_dev}"
        );
        assert!(
            stpa_dev.contains("required-backlink") || stpa_dev.contains("required-link"),
            "stpa-dev bridge topic must name the required link; got:\n{stpa_dev}"
        );
    }
}

#[cfg(test)]
mod docs_pointer_tests {
    // #1002, fixed as a class rather than an instance. `rivet release status
    // --help` pointed at `rivet docs release-status` and an embedded topic
    // pointed at `rivet docs coverage`; neither topic existed, and an unknown
    // topic exited 0, so nothing noticed. This scans everything a user reads —
    // every embedded topic and the CLI's `///` help text — and requires each
    // `rivet docs <topic>` pointer to resolve.
    use super::*;

    // rivet: verifies REQ-382
    // rivet: partially-verifies REQ-284
    #[test]
    fn every_rivet_docs_pointer_in_user_facing_text_resolves() {
        // `rivet docs` also accepts these, which are not topics.
        const NON_TOPIC_TARGETS: &[&str] = &["check", "embeds"];

        let help: String = include_str!("main.rs")
            .lines()
            .filter(|l| l.trim_start().starts_with("///"))
            .collect::<Vec<_>>()
            .join("\n");
        let mut sources: Vec<(String, &str)> = TOPICS
            .iter()
            .map(|t| (format!("topic `{}`", t.slug), t.content))
            .collect();
        sources.push(("rivet-cli --help text".to_string(), help.as_str()));

        let mut checked = 0usize;
        let mut dangling = Vec::new();
        for (origin, text) in &sources {
            let mut rest = *text;
            while let Some(i) = rest.find("rivet docs ") {
                rest = &rest[i + "rivet docs ".len()..];
                let token: String = rest
                    .chars()
                    .take_while(|c| {
                        c.is_ascii_alphanumeric() || matches!(c, '-' | '/' | '_' | '.' | '<' | '>')
                    })
                    .collect();
                let token = token.trim_end_matches('.');
                // Flags (`--grep`) and placeholders — `schema/<bridge>`, or an
                // uppercase metavariable like `TOPIC` in clap's usage style —
                // are not pointers to a specific topic.
                let metavar = token.chars().all(|c| c.is_ascii_uppercase() || c == '_');
                if token.is_empty() || token.starts_with('-') || token.contains('<') || metavar {
                    continue;
                }
                checked += 1;
                if !topic_exists(token) && !NON_TOPIC_TARGETS.contains(&token) {
                    dangling.push(format!("{origin}: `rivet docs {token}`"));
                }
            }
        }
        // A scanner that found nothing would pass vacuously.
        assert!(
            checked >= 10,
            "expected many `rivet docs` pointers, found {checked} — the scan is broken"
        );
        assert!(
            dangling.is_empty(),
            "these point at topics that do not exist, and print `Unknown topic` \
             on an air-gapped install:\n  {}",
            dangling.join("\n  ")
        );
    }

    // rivet: verifies REQ-382
    #[test]
    fn frontmatter_is_stripped_for_display_and_only_when_present() {
        assert_eq!(strip_frontmatter("---\nid: X\n---\n# Title\n"), "# Title\n");
        assert_eq!(
            strip_frontmatter("# No frontmatter\n"),
            "# No frontmatter\n"
        );
        // An unterminated block is left alone rather than eating the document.
        assert_eq!(
            strip_frontmatter("---\nid: X\n# Title\n"),
            "---\nid: X\n# Title\n"
        );
        let shown = show_topic("release-status", "text");
        assert!(
            shown.contains("Release readiness"),
            "the embedded release-status topic must render"
        );
        assert!(
            !shown.contains("id: DOC-RELEASE-STATUS"),
            "frontmatter must not reach the reader"
        );
    }
}

#[cfg(test)]
mod mcp_catalog_tests {
    use super::*;

    /// REQ-388 / #958 item 7: the documented MCP catalog is the registry.
    /// It said "fifteen tools" and omitted `rivet_bundle` while the server
    /// registered sixteen; this pins the table, the heading and the prose to
    /// `RivetServer::tool_catalog()` so the next tool added cannot go missing.
    // rivet: verifies REQ-388
    #[test]
    fn documented_mcp_catalog_matches_the_registered_tools() {
        let registered: std::collections::BTreeSet<String> =
            crate::mcp::RivetServer::tool_catalog()
                .into_iter()
                .map(|(name, _, _)| name)
                .collect();
        let table: std::collections::BTreeSet<String> = MCP_DOC
            .lines()
            .filter_map(|l| l.strip_prefix("| `"))
            .filter_map(|l| l.split('`').next())
            .filter(|n| n.starts_with("rivet_"))
            .map(str::to_string)
            .collect();
        assert_eq!(
            table, registered,
            "the catalog table lists exactly the registered tools"
        );
        let n = registered.len();
        assert!(
            MCP_DOC.contains(&format!("## The {n}-Tool Catalog")),
            "the heading states the registered count ({n})"
        );
        let words = [
            "zero",
            "one",
            "two",
            "three",
            "four",
            "five",
            "six",
            "seven",
            "eight",
            "nine",
            "ten",
            "eleven",
            "twelve",
            "thirteen",
            "fourteen",
            "fifteen",
            "sixteen",
            "seventeen",
            "eighteen",
            "nineteen",
            "twenty",
        ];
        // Total-count phrasings only: "The first nine tools are read-only"
        // is a claim about a subset, checked below against the table.
        for (i, w) in words.iter().enumerate() {
            for phrase in [
                format!("registers {w} tools"),
                format!("with the {w} tools"),
            ] {
                assert!(
                    i == n || !MCP_DOC.contains(&phrase),
                    "the prose says \"{phrase}\" but {n} are registered"
                );
            }
        }
        // "The first nine tools are read-only": the first nine table rows are
        // exactly the tools that write nothing.
        let order: Vec<&str> = MCP_DOC
            .lines()
            .filter_map(|l| l.strip_prefix("| `"))
            .filter_map(|l| l.split('`').next())
            .filter(|n| n.starts_with("rivet_"))
            .collect();
        assert!(MCP_DOC.contains("The first nine tools are read-only"));
        assert_eq!(
            &order[..9],
            &[
                "rivet_validate",
                "rivet_list",
                "rivet_get",
                "rivet_stats",
                "rivet_bundle",
                "rivet_coverage",
                "rivet_schema",
                "rivet_query",
                "rivet_embed"
            ]
        );
    }
}

#[cfg(test)]
mod context7_tests {
    /// REQ-396: `context7.json` hands its `rules` to coding agents as
    /// guidance for using rivet, so every command it names must be real.
    /// Each backticked `rivet …` snippet must name an existing subcommand
    /// path, each `--flag` must exist on it, and each filter example must
    /// parse. The Context7 schema's length limits are checked too.
    // rivet: verifies REQ-396
    #[test]
    fn context7_rules_name_only_real_commands_flags_and_filters() {
        // rivet's clap tree overflows the default 2 MiB test-thread stack in
        // debug builds; the binary builds it on the (larger) main thread.
        std::thread::Builder::new()
            .stack_size(64 * 1024 * 1024)
            .spawn(check_context7_rules)
            .unwrap()
            .join()
            .unwrap();
    }

    fn check_context7_rules() {
        use clap::CommandFactory;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let raw = std::fs::read_to_string(root.join("context7.json")).expect("context7.json");
        let cfg: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let desc = cfg["description"].as_str().unwrap();
        assert!(
            (10..=200).contains(&desc.chars().count()),
            "description length"
        );
        assert!(cfg["projectTitle"].as_str().unwrap().chars().count() <= 100);
        for f in cfg["excludeFolders"].as_array().unwrap() {
            let f = f.as_str().unwrap();
            if !["target", "node_modules"].contains(&f) {
                assert!(root.join(f).is_dir(), "excluded folder {f} does not exist");
            }
        }
        let cli = crate::Cli::command();
        let rules = cfg["rules"].as_array().unwrap();
        assert!(!rules.is_empty());
        let mut commands = 0;
        for rule in rules {
            let rule = rule.as_str().unwrap();
            assert!(rule.chars().count() <= 255, "rule too long: {rule}");
            for snippet in rule.split('`').skip(1).step_by(2) {
                let Some(rest) = snippet.strip_prefix("rivet ") else {
                    continue;
                };
                commands += 1;
                let mut cmd = &cli;
                let mut words = rest.split_whitespace().peekable();
                while let Some(w) = words.peek() {
                    match cmd.find_subcommand(w) {
                        Some(sub) => {
                            cmd = sub;
                            words.next();
                        }
                        None => break,
                    }
                }
                assert_ne!(cmd.get_name(), cli.get_name(), "`{snippet}`: no subcommand");
                for w in rest.split_whitespace().filter(|w| w.starts_with("--")) {
                    let long = w.trim_start_matches("--");
                    assert!(
                        cmd.get_arguments().any(|a| a.get_long() == Some(long))
                            || cli.get_arguments().any(|a| a.get_long() == Some(long)),
                        "`{snippet}`: `{w}` is not a flag of `{}`",
                        cmd.get_name()
                    );
                }
                if let Some(f) = snippet.split("--filter ").nth(1) {
                    let expr = f.trim().trim_matches('\'');
                    rivet_core::sexpr_eval::parse_filter(expr)
                        .unwrap_or_else(|e| panic!("`{snippet}`: filter does not parse: {e:?}"));
                }
            }
        }
        assert!(
            commands >= 5,
            "the rules name real commands: found {commands}"
        );
    }
}
