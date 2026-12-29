// SAFETY-REVIEW (SCRC Phase 1, DD-058): Integration test / bench code.
// Tests legitimately use unwrap/expect/panic/assert-indexing patterns
// because a test failure should panic with a clear stack. Blanket-allow
// the Phase 1 restriction lints at crate scope; real risk analysis for
// these lints is carried by production code in rivet-core/src and
// rivet-cli/src, not by the test harnesses.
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

//! CLI integration tests — exercise the `rivet` binary end-to-end.
//!
//! Uses `std::process::Command` to invoke the built binary and verify
//! stdout/stderr content and exit codes.

use std::process::Command;
/// Absolute path to the `rivet` binary under test.
///
/// `env!` (compile time), NOT `std::env::var` (run time). Cargo sets
/// `CARGO_BIN_EXE_<name>` for an integration test and substitutes the real
/// path at build time. Reading it at RUN time works under `cargo test`,
/// which happens to leave the variable in the test process environment, but
/// nextest spawns test processes itself and does not — so the old code fell
/// through to a hardcoded `<workspace>/target/debug/rivet` that ignores
/// `CARGO_TARGET_DIR` entirely. See REQ-314.
fn rivet_bin() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_BIN_EXE_rivet"))
}

/// Project root (one level up from rivet-cli/).
fn project_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

// ── rivet docs ──────────────────────────────────────────────────────────

/// `rivet docs` (no args) lists all available topics.
#[test]
fn docs_list_topics() {
    let output = Command::new(rivet_bin())
        .args(["docs"])
        .output()
        .expect("failed to execute rivet docs");

    assert!(output.status.success(), "rivet docs must exit 0");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("artifact-format"),
        "topic list must include 'artifact-format', got:\n{stdout}"
    );
    assert!(
        stdout.contains("rivet-yaml"),
        "topic list must include 'rivet-yaml', got:\n{stdout}"
    );
}

/// `rivet docs --list` explicitly lists all available topics.
#[test]
fn docs_list_flag() {
    let output = Command::new(rivet_bin())
        .args(["docs", "--list"])
        .output()
        .expect("failed to execute rivet docs --list");

    assert!(output.status.success(), "rivet docs --list must exit 0");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("artifact-format"),
        "topic list must include 'artifact-format', got:\n{stdout}"
    );
    assert!(
        stdout.contains("rivet-yaml"),
        "topic list must include 'rivet-yaml', got:\n{stdout}"
    );
}

/// `rivet docs artifact-format` shows the topic content.
#[test]
fn docs_show_topic() {
    let output = Command::new(rivet_bin())
        .args(["docs", "artifact-format"])
        .output()
        .expect("failed to execute rivet docs artifact-format");

    assert!(
        output.status.success(),
        "rivet docs artifact-format must exit 0"
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Artifact YAML Format"),
        "topic content must include 'Artifact YAML Format', got:\n{stdout}"
    );
}

/// `rivet docs --grep verification` finds matches across documentation.
#[test]
fn docs_grep_finds_matches() {
    let output = Command::new(rivet_bin())
        .args(["docs", "--grep", "verification"])
        .output()
        .expect("failed to execute rivet docs --grep");

    assert!(output.status.success(), "rivet docs --grep must exit 0");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("verification") || stdout.contains("Verification"),
        "grep output must contain 'verification', got:\n{stdout}"
    );
    // Should show match counts or individual matches
    assert!(
        stdout.contains("match"),
        "grep output must mention matches, got:\n{stdout}"
    );
}

/// `rivet docs --format json` produces valid JSON output.
#[test]
fn docs_list_json() {
    let output = Command::new(rivet_bin())
        .args(["docs", "--format", "json"])
        .output()
        .expect("failed to execute rivet docs --format json");

    assert!(
        output.status.success(),
        "rivet docs --format json must exit 0"
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("docs list JSON must be valid");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("docs-list"),
        "JSON envelope must have command 'docs-list'"
    );
    assert!(
        parsed.get("topics").and_then(|v| v.as_array()).is_some(),
        "JSON must contain a 'topics' array"
    );
}

/// `rivet docs --list` groups the bridge schemas under a "Bridges" heading
/// so a user chasing a failing coverage rule can find its bridge without
/// knowing the bridge filename in advance (#895).
#[test]
fn docs_list_groups_bridges() {
    let output = Command::new(rivet_bin())
        .args(["docs", "--list"])
        .output()
        .expect("failed to execute rivet docs --list");

    assert!(output.status.success(), "rivet docs --list must exit 0");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Bridges"),
        "topic list must include a 'Bridges' group, got:\n{stdout}"
    );
    assert!(
        stdout.contains("schema/stpa-dev.bridge"),
        "topic list must include 'schema/stpa-dev.bridge', got:\n{stdout}"
    );
    assert!(
        stdout.contains("schema/safety-case-stpa.bridge"),
        "topic list must include 'schema/safety-case-stpa.bridge', got:\n{stdout}"
    );
}

/// `rivet docs schema/stpa-dev.bridge` shows the bridge's coverage-rule
/// definitions so a failing rule row is actionable (#895).
#[test]
fn docs_show_bridge_topic() {
    let output = Command::new(rivet_bin())
        .args(["docs", "schema/stpa-dev.bridge"])
        .output()
        .expect("failed to execute rivet docs schema/stpa-dev.bridge");

    assert!(
        output.status.success(),
        "rivet docs schema/stpa-dev.bridge must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    // The topic must expose the shape a user needs to satisfy a failing
    // rule: name + source-type + required-link + target-types. Match on
    // the YAML keys the bridge file uses, not on a rendered format that
    // could be reshuffled without notice.
    assert!(
        stdout.contains("traceability-rules:"),
        "bridge topic must include traceability-rules block; got:\n{stdout}"
    );
    assert!(
        stdout.contains("constraint-has-requirement"),
        "bridge topic must name the constraint-has-requirement rule; got:\n{stdout}"
    );
    assert!(
        stdout.contains("source-type") && stdout.contains("system-constraint"),
        "bridge topic must expose the rule's source-type; got:\n{stdout}"
    );
    assert!(
        stdout.contains("required-backlink") || stdout.contains("required-link"),
        "bridge topic must expose the required link; got:\n{stdout}"
    );
}

/// `rivet docs --grep verification --format json` produces valid JSON with matches.
#[test]
fn docs_grep_json() {
    let output = Command::new(rivet_bin())
        .args(["docs", "--grep", "verification", "--format", "json"])
        .output()
        .expect("failed to execute rivet docs --grep --format json");

    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("grep JSON must be valid");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("docs-grep"),
    );
    assert!(
        parsed
            .get("match_count")
            .and_then(|v| v.as_u64())
            .unwrap_or(0)
            > 0,
        "grep must find at least one match for 'verification'"
    );
}

// ── rivet schema ────────────────────────────────────────────────────────

/// `rivet schema list` (run against the project) lists artifact types.
#[test]
fn schema_list() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "schema",
            "list",
        ])
        .output()
        .expect("failed to execute rivet schema list");

    assert!(
        output.status.success(),
        "rivet schema list must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Artifact types"),
        "schema list must contain 'Artifact types', got:\n{stdout}"
    );
}

/// `rivet schema list --format json` produces valid JSON with artifact_types.
#[test]
fn schema_list_json() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "schema",
            "list",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet schema list --format json");

    assert!(
        output.status.success(),
        "rivet schema list --format json must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("schema list JSON must be valid");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("schema-list"),
    );
    assert!(
        parsed
            .get("artifact_types")
            .and_then(|v| v.as_array())
            .is_some(),
        "JSON must contain 'artifact_types' array"
    );
    assert!(
        parsed.get("count").and_then(|v| v.as_u64()).unwrap_or(0) > 0,
        "schema list must report at least one type"
    );
}

/// REQ-213 / #510: `rivet schema presets` lists the declarable embedded
/// schemas — needs NO project (the user runs it before one exists) and must
/// include the standards that prompted the report.
#[test]
fn schema_presets_lists_declarable_standards_without_a_project() {
    // Deliberately run from a temp dir with no rivet.yaml.
    let tmp = tempfile::tempdir().expect("temp dir");
    let output = Command::new(rivet_bin())
        .args(["schema", "presets", "--format", "json"])
        .current_dir(tmp.path())
        .output()
        .expect("failed to execute rivet schema presets");

    assert!(
        output.status.success(),
        "rivet schema presets must exit 0 with no project. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let parsed: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("schema presets JSON must be valid");
    let presets = parsed
        .get("presets")
        .and_then(|v| v.as_array())
        .expect("presets array");
    let names: Vec<&str> = presets
        .iter()
        .filter_map(|p| p.get("name").and_then(|v| v.as_str()))
        .collect();
    for standard in ["do-178c", "iso-26262", "iec-61508", "en-50128", "common"] {
        assert!(
            names.contains(&standard),
            "schema presets must list '{standard}'; got {names:?}"
        );
    }
    // Each preset carries a version and a type count.
    for p in presets {
        assert!(p.get("version").and_then(|v| v.as_str()).is_some());
        assert!(p.get("types").and_then(|v| v.as_u64()).is_some());
    }
}

// ── rivet init ──────────────────────────────────────────────────────────

/// #431: `rivet init --vendor-schemas` writes the resolved built-in schemas
/// on-disk so validation is pinned against rivet upgrades (the loader prefers
/// `schemas/<name>.yaml` over the embedded copy), and is idempotent (won't
/// clobber an existing/edited schema file).
/// REQ-401 item 4: `--vendor-schemas` pins what it vendors, bridges
/// included, and nothing more. A vendored bridge loads from disk (an edited
/// version is what validate reports); a bridge that auto-discovery finds and
/// that is not on disk falls back to the binary and is labelled `(embedded)`.
/// The docs no longer claim immunity to release-to-release drift.
///
/// rivet: verifies REQ-401
#[test]
fn vendored_bridges_load_on_disk_and_missing_ones_fall_back_to_the_binary() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args([
                "init",
                "--schema",
                "stpa,dev",
                "--vendor-schemas",
                "--dir",
                dirs
            ])
            .output()
            .expect("init")
            .status
            .success()
    );
    let bridge = dir.join("schemas/stpa-dev.bridge.yaml");
    let text = std::fs::read_to_string(&bridge).expect("the bridge must be vendored");
    let edited = text.replacen("version: \"0.1.0\"", "version: \"9.9.9\"", 1);
    assert_ne!(edited, text, "the vendored bridge must carry version 0.1.0");
    std::fs::write(&bridge, edited).unwrap();
    let schemas_line = || {
        let out = Command::new(rivet_bin())
            .args(["--project", dirs, "validate"])
            .output()
            .expect("validate");
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
        .lines()
        .find(|l| l.starts_with("Schemas:"))
        .unwrap_or_default()
        .to_string()
    };

    let line = schemas_line();
    assert!(
        line.contains("stpa-dev.bridge@9.9.9 (on-disk)"),
        "the vendored, edited bridge must be the one loaded; got: {line}"
    );

    std::fs::remove_file(&bridge).unwrap();
    let line = schemas_line();
    assert!(
        line.contains("stpa-dev.bridge@0.1.0 (embedded)"),
        "a bridge that is not on disk falls back to the binary, labelled; got: {line}"
    );
}

// rivet: verifies REQ-220
#[test]
fn init_vendor_schemas_pins_schemas_on_disk() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "init",
            "--preset",
            "aspice",
            "--vendor-schemas",
            "--dir",
            dirs,
        ])
        .output()
        .expect("run rivet init --vendor-schemas");
    assert!(
        out.status.success(),
        "init --vendor-schemas must exit 0. stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // The resolved set (common + aspice) must be written on-disk.
    let schemas_dir = dir.join("schemas");
    let common = schemas_dir.join("common.yaml");
    let aspice = schemas_dir.join("aspice.yaml");
    assert!(common.exists(), "common.yaml must be vendored");
    assert!(aspice.exists(), "aspice.yaml must be vendored");

    // validate must now resolve schemas from on-disk (pinned), not embedded.
    let val = Command::new(rivet_bin())
        .args(["--project", dirs, "validate"])
        .output()
        .expect("run rivet validate");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&val.stdout),
        String::from_utf8_lossy(&val.stderr)
    );
    assert!(
        combined.contains("on-disk"),
        "validate must report schemas resolved on-disk after vendoring; got:\n{combined}"
    );

    // Idempotent: a locally-edited schema must survive a re-vendor. `init`
    // refuses when rivet.yaml exists, so remove it (keeping schemas/) to let the
    // vendor path run again and exercise its exists-guard.
    std::fs::write(&common, "# locally edited sentinel\n").expect("edit vendored schema");
    std::fs::remove_file(dir.join("rivet.yaml")).expect("remove rivet.yaml");
    let out2 = Command::new(rivet_bin())
        .args([
            "init",
            "--preset",
            "aspice",
            "--vendor-schemas",
            "--dir",
            dirs,
        ])
        .output()
        .expect("re-run init --vendor-schemas");
    assert!(
        out2.status.success(),
        "re-run init must exit 0. stderr: {}",
        String::from_utf8_lossy(&out2.stderr)
    );
    let kept = std::fs::read_to_string(&common).expect("read vendored schema");
    assert!(
        kept.contains("locally edited sentinel"),
        "re-vendoring must not overwrite an existing schema file"
    );
}

/// `rivet init --preset stpa` creates rivet.yaml and artifacts in a temp dir.
#[test]
fn init_stpa_preset() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    let output = Command::new(rivet_bin())
        .args(["init", "--preset", "stpa", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("failed to execute rivet init");

    assert!(
        output.status.success(),
        "rivet init --preset stpa must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    // rivet.yaml must exist
    let config_path = dir.join("rivet.yaml");
    assert!(config_path.exists(), "rivet.yaml must be created");

    // Read and verify config content
    let config_content = std::fs::read_to_string(&config_path).expect("read rivet.yaml");
    assert!(
        config_content.contains("stpa"),
        "rivet.yaml must reference 'stpa' schema, got:\n{config_content}"
    );
    assert!(
        config_content.contains("common"),
        "rivet.yaml must reference 'common' schema"
    );

    // artifacts/ directory must exist with sample file
    let artifacts_dir = dir.join("artifacts");
    assert!(
        artifacts_dir.exists(),
        "artifacts/ directory must be created"
    );

    // Should have a safety.yaml sample file (STPA preset creates safety.yaml)
    let safety_path = artifacts_dir.join("safety.yaml");
    assert!(
        safety_path.exists(),
        "artifacts/safety.yaml must be created for stpa preset"
    );

    // docs/ directory should exist
    let docs_dir = dir.join("docs");
    assert!(docs_dir.exists(), "docs/ directory must be created");
}

/// `rivet init` with default preset creates a dev project.
#[test]
fn init_dev_preset() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    let output = Command::new(rivet_bin())
        .args(["init", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("failed to execute rivet init");

    assert!(
        output.status.success(),
        "rivet init must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let config_path = dir.join("rivet.yaml");
    assert!(config_path.exists(), "rivet.yaml must be created");

    let config_content = std::fs::read_to_string(&config_path).expect("read rivet.yaml");
    assert!(
        config_content.contains("dev"),
        "default rivet.yaml must reference 'dev' schema"
    );

    // Should have requirements.yaml sample
    let req_path = dir.join("artifacts").join("requirements.yaml");
    assert!(
        req_path.exists(),
        "artifacts/requirements.yaml must be created for dev preset"
    );
}

/// Regression test for REQ-063: the four safety-critical industry-standard
/// presets (`do-178c`, `en-50128`, `iec-61508`, `iec-62304`) must produce
/// projects that `rivet validate` accepts.
///
/// Before the fix, `rivet init --preset iec-61508` exited 0 and wrote a
/// `rivet.yaml` naming a schema that was neither embedded in the binary nor
/// written to disk; the next `rivet validate` failed with
/// `Schema error: schema '<name>' not found on disk or as embedded schema`.
/// The fix embeds the four schemas in the binary alongside the working five.
///
/// This test is itself a mechanical oracle: it drives the real `rivet`
/// binary end-to-end (`init` then `validate`) and asserts both exit 0,
/// mirroring the `init_stpa_preset` pattern.
#[test]
fn init_safety_critical_presets_produce_validating_projects() {
    for preset in ["do-178c", "en-50128", "iec-61508", "iec-62304"] {
        let tmp = tempfile::tempdir().expect("create temp dir");
        let dir = tmp.path();

        // init must exit 0
        let init_out = Command::new(rivet_bin())
            .args(["init", "--preset", preset, "--dir", dir.to_str().unwrap()])
            .output()
            .expect("failed to execute rivet init");
        assert!(
            init_out.status.success(),
            "rivet init --preset {preset} must exit 0. stderr:\n{}",
            String::from_utf8_lossy(&init_out.stderr)
        );

        // rivet.yaml must reference the preset's schema
        let config_path = dir.join("rivet.yaml");
        assert!(
            config_path.exists(),
            "rivet.yaml must be created for {preset}"
        );

        // validate the freshly-initialized project — must exit 0 with no errors
        let validate_out = Command::new(rivet_bin())
            .args([
                "--project",
                dir.to_str().unwrap(),
                "validate",
                "--format",
                "json",
            ])
            .output()
            .expect("failed to execute rivet validate");
        assert!(
            validate_out.status.success(),
            "rivet validate must exit 0 for preset {preset}. stderr:\n{}",
            String::from_utf8_lossy(&validate_out.stderr)
        );

        let stdout = String::from_utf8_lossy(&validate_out.stdout);
        let parsed: serde_json::Value = serde_json::from_str(&stdout)
            .unwrap_or_else(|e| panic!("validate JSON must be valid for {preset}: {e}"));
        let errors = parsed.get("errors").and_then(|v| v.as_u64()).unwrap_or(999);
        assert_eq!(
            errors, 0,
            "freshly-initialized {preset} project must have 0 validation errors, got {errors}"
        );
    }
}

// ── rivet validate ──────────────────────────────────────────────────────

/// `rivet validate --format json` produces valid JSON with "command":"validate".
#[test]
fn validate_json() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "validate",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet validate --format json");

    // validate may exit non-zero if there are errors, but JSON output should
    // still be valid.
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("validate JSON must be valid");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("validate"),
        "JSON envelope must have command 'validate'"
    );
    assert!(
        parsed
            .get("diagnostics")
            .and_then(|v| v.as_array())
            .is_some(),
        "JSON must contain a 'diagnostics' array"
    );
    // errors/warnings fields should be present
    assert!(
        parsed.get("errors").is_some(),
        "JSON must contain 'errors' count"
    );
    assert!(
        parsed.get("warnings").is_some(),
        "JSON must contain 'warnings' count"
    );
}

/// #1049: `rivet validate` on the same inputs must produce byte-identical
/// output across runs — otherwise any diff-based or golden check is noisy
/// and a real regression can hide among reordered diagnostics. The
/// conditional-rule pass used to iterate a hash-ordered store, so warnings
/// moved between runs. The test exercises the real project (which has
/// many `ai-generated-needs-review` conditional-rule hits) in both the
/// default text format and `--format json`.
#[test]
fn validate_output_is_byte_identical_across_runs() {
    let project = project_root();
    let project_s = project.to_str().unwrap();

    for format in ["text", "json"] {
        let args: &[&str] = if format == "json" {
            &["--project", project_s, "validate", "--format", "json"]
        } else {
            &["--project", project_s, "validate"]
        };

        let out1 = Command::new(rivet_bin())
            .args(args)
            .output()
            .expect("rivet validate (1)");
        let out2 = Command::new(rivet_bin())
            .args(args)
            .output()
            .expect("rivet validate (2)");

        assert_eq!(
            out1.stdout, out2.stdout,
            "`rivet validate` ({format}) stdout must be byte-identical across runs"
        );
        assert_eq!(
            out1.status.code(),
            out2.status.code(),
            "`rivet validate` ({format}) exit code must be stable across runs"
        );
    }
}

/// REQ-062 / F2: `rivet validate` must surface a malformed artifact file
/// as an Error diagnostic — not swallow it to a stderr log line under a
/// green PASS. A file with top-level `id:`/`type:` (an artifact written
/// without the `artifacts:` wrapper) must fail validation. A legitimate
/// non-artifact file (`bindings.yaml`) must NOT add an error (F2b).
///
/// rivet: verifies REQ-062
#[test]
fn validate_surfaces_parse_error_on_malformed_artifact_file() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("failed to execute rivet init");
    assert!(
        init.status.success(),
        "rivet init must exit 0. stderr: {}",
        String::from_utf8_lossy(&init.stderr)
    );

    // F2a: an artifact written WITHOUT the required `artifacts:` wrapper.
    std::fs::write(
        dir.join("artifacts").join("malformed.yaml"),
        "id: REQ-OOPS\ntype: requirement\ntitle: Forgot the artifacts wrapper\n",
    )
    .expect("write malformed.yaml");

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "validate",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet validate");

    assert!(
        !out.status.success(),
        "validate must exit non-zero when an artifact file fails to parse"
    );
    let parsed: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("validate JSON must be valid");
    assert_eq!(
        parsed.get("result").and_then(|v| v.as_str()),
        Some("FAIL"),
        "result must be FAIL; got: {parsed}"
    );
    assert!(
        parsed.get("errors").and_then(|v| v.as_u64()).unwrap_or(0) >= 1,
        "errors must be >= 1; got: {parsed}"
    );
    let diags = parsed
        .get("diagnostics")
        .and_then(|v| v.as_array())
        .expect("diagnostics array");
    let parse_err = diags
        .iter()
        .find(|d| d.get("rule").and_then(|r| r.as_str()) == Some("artifact-parse-error"));
    let parse_err = parse_err.unwrap_or_else(|| {
        panic!("expected a diagnostic with rule 'artifact-parse-error'; got: {parsed}")
    });
    assert!(
        parse_err
            .get("message")
            .and_then(|m| m.as_str())
            .is_some_and(|m| m.contains("malformed.yaml")),
        "the artifact-parse-error message must name the malformed file; got: {parse_err}"
    );

    // F2b: a legitimate non-artifact file under the same source path must
    // NOT contribute an error. Capture the error count, add bindings.yaml,
    // and assert the count does not grow.
    let errors_before = parsed.get("errors").and_then(|v| v.as_u64()).unwrap_or(0);
    std::fs::write(
        dir.join("artifacts").join("bindings.yaml"),
        "bindings:\n  - feature: core\n    artifact: REQ-001\n",
    )
    .expect("write bindings.yaml");

    let out2 = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "validate",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet validate (2)");
    let parsed2: serde_json::Value =
        serde_json::from_slice(&out2.stdout).expect("validate JSON (2) must be valid");
    assert_eq!(
        parsed2.get("errors").and_then(|v| v.as_u64()).unwrap_or(0),
        errors_before,
        "a legitimate non-artifact file (bindings.yaml) must not add an error; got: {parsed2}"
    );
}

/// #350 / #652 (REQ-237): the lifecycle completeness gap for an implemented
/// sw-req must NAME the verification types the author can attach. REQ-237's
/// goal (#350, "direct test -> sw-req link without full ASPICE chain") is
/// completed by #652, which made `unit-verification` /
/// `sw-integration-verification` reach `sw-req` via `verifies`. So the gap now
/// names all three directly-linkable verification types and no longer routes
/// through the `sw-detail-design` chain — the chain hint was the stopgap for
/// the pre-#652 schema where direct linking was impossible.
///
/// rivet: verifies REQ-237
#[test]
fn lifecycle_gap_names_the_aspice_verification_chain() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, aspice]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    // An implemented sw-req with an upstream link (so the gap lists specific
    // missing verification types rather than "no downstream artifacts").
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: SYS-001\n    type: system-req\n    title: sys\n    status: approved\n  \
         - id: SL-TR-003\n    type: sw-req\n    title: sw\n    status: implemented\n    \
             links:\n      - type: derives-from\n        target: SYS-001\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "validate"])
        .output()
        .expect("validate");
    // The gap hints are emitted on stderr alongside the gap list.
    let err = String::from_utf8_lossy(&out.stderr);
    // Post-#652 the hint names every directly-linkable verification type for the
    // sw-req, instead of routing through the design chain.
    assert!(
        err.contains("unit-verification")
            && err.contains("sw-integration-verification")
            && err.contains("sw-verification"),
        "the lifecycle gap must name the directly-linkable verification types for \
         the sw-req; stderr:\n{err}"
    );
}

/// #556 (REQ-236): `rivet check verification-evidence` flags a verification
/// step whose `cargo test <filter>` names a test that does not exist — the
/// silent-drift case (`cargo test typo` exits 0 with "0 passed", keeping the
/// requirement falsely `verified`). A step naming a real test passes; a
/// non-cargo step is ignored.
///
/// rivet: verifies REQ-236
#[test]
fn check_verification_evidence_flags_missing_named_test() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/lib.rs"),
        "#[test]\nfn real_relocation_test() { assert!(true); }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: FV-001\n    type: requirement\n    title: v\n    status: implemented\n    \
             fields:\n      steps:\n        \
             - run: \"cargo test -p p real_relocation_test\"\n        \
             - run: \"cargo test -p p renamed_or_typod_test\"\n        \
             - run: \"make lint\"\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "check",
            "verification-evidence",
            "--format",
            "json",
        ])
        .output()
        .expect("check");
    assert!(
        !out.status.success(),
        "must exit non-zero when a named test is missing"
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    // 2 cargo-test steps checked (the `make lint` step is ignored).
    assert_eq!(v["named_test_steps_checked"], 2);
    let missing: Vec<&str> = v["missing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["filter"].as_str().unwrap())
        .collect();
    assert_eq!(missing, vec!["renamed_or_typod_test"]);
}

/// REQ-283: `rivet validate --strict` is compliance-gate mode — it promotes the
/// field-correctness lint rules (`allowed-values`: a value outside the schema
/// enum; `unknown-field`: a typo'd/undeclared field name) from Warning/Info to
/// ERROR, so the gate FAILS on them. The default run stays lenient (PASS), since
/// a project may carry pre-existing violations. Without this, `validate` PASS
/// proved link integrity + required-fields but said nothing about field values.
///
/// rivet: verifies REQ-283
#[test]
fn validate_strict_escalates_allowed_values_and_unknown_field_to_errors() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    // `category` is an allowed-values enum field on the base `requirement` type.
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: REQ-1\n    type: requirement\n    title: t\n    status: draft\n    \
             fields:\n      category: banana\n      bogus_field: x\n",
    )
    .unwrap();

    // Default: lenient — the enum violation is a Warning, the unknown field Info.
    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "validate"])
        .output()
        .expect("validate");
    assert!(
        out.status.success(),
        "default validate must PASS over an out-of-enum value + unknown field"
    );

    // --strict: both are promoted to Error → the gate FAILS.
    let strict = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "validate",
            "--strict",
            "--format",
            "json",
        ])
        .output()
        .expect("validate --strict");
    assert!(
        !strict.status.success(),
        "validate --strict must FAIL when a field value is out-of-enum or a field is unknown"
    );
    let v: serde_json::Value = serde_json::from_slice(&strict.stdout).expect("json");
    let empty = vec![];
    let rules: Vec<&str> = v["diagnostics"]
        .as_array()
        .unwrap_or(&empty)
        .iter()
        .filter(|d| d["severity"] == "error")
        .filter_map(|d| d["rule"].as_str())
        .collect();
    assert!(
        rules.contains(&"allowed-values"),
        "allowed-values must be an ERROR under --strict, got errors: {rules:?}"
    );
    assert!(
        rules.contains(&"unknown-field"),
        "unknown-field must be an ERROR under --strict, got errors: {rules:?}"
    );
}

/// REQ-280: a verification step that selects tests via a `cargo nextest run -E`
/// FILTERSET (`test(/regex/)`, set operators) must NOT be reported as a missing
/// test — the earlier parser leaked the filterset (quotes and all) as a bogus
/// positional substring filter, false-erroring against Ford's linc-mesh. Such a
/// step is reported as SKIPPED (not verified) and the check still exits 0.
///
/// rivet: verifies REQ-280
#[test]
fn check_verification_evidence_skips_nextest_filterset_not_errors() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/lib.rs"),
        "#[test]\nfn decode_message() { assert!(true); }\n",
    )
    .unwrap();
    // A filterset step (must be skipped, not errored) + a real positional step.
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: FV-001\n    type: requirement\n    title: v\n    status: implemented\n    \
             fields:\n      steps:\n        \
             - run: \"cargo nextest run -p p --lib -E 'test(/message::/)'\"\n        \
             - run: \"cargo test -p p decode_message\"\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "check",
            "verification-evidence",
            "--format",
            "json",
        ])
        .output()
        .expect("check");
    assert!(
        out.status.success(),
        "a nextest filterset must be skipped, not false-errored"
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(v["ok"], true);
    // The filterset step is not counted as a checked positional filter.
    assert_eq!(v["named_test_steps_checked"], 1);
    assert!(v["missing"].as_array().unwrap().is_empty());
    let skipped = v["skipped"].as_array().unwrap();
    assert_eq!(
        skipped.len(),
        1,
        "the filterset step is reported as skipped"
    );
    assert_eq!(skipped[0]["artifact"], "FV-001");
}

/// #770 (REQ-290): the empty-scan case must not render as a pass. The pre-fix
/// text was `✓ verification-evidence: 0 named-test step(s) all reference an
/// existing test.` — a checkmark over nothing checked, the same weak-green
/// shape the check exists to kill. On a project whose verification steps carry
/// no `cargo test <filter>` invocations (or has no verification steps at all),
/// stdout must NOT read as a ✓ / "all reference an existing test", and JSON
/// must expose `empty_scan: true` so a machine can tell the vacuous case from
/// a genuine pass. Exit code stays 0 (nothing was violated), matching the
/// pre-fix contract used by callers.
///
/// rivet: verifies REQ-290
#[test]
fn check_verification_evidence_empty_scan_reads_as_vacuous_not_pass() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    // An artifact with a `steps` block that carries only non-cargo-test runs
    // (make, python, etc.). The scanner parses none as a cargo/nextest filter,
    // so `named_test_steps_checked` is 0 with no skipped-filterset entries —
    // the vacuous-scan case #770 flagged.
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: FV-001\n    type: requirement\n    title: v\n    status: implemented\n    \
             fields:\n      steps:\n        \
             - run: \"make lint\"\n        \
             - run: \"pytest -k something\"\n",
    )
    .unwrap();

    // ── text output ───────────────────────────────────────────────────────
    let text_out = Command::new(rivet_bin())
        .args(["--project", dirs, "check", "verification-evidence"])
        .output()
        .expect("check");
    assert!(
        text_out.status.success(),
        "empty-scan case must exit 0 — the check found nothing to violate"
    );
    let text = String::from_utf8_lossy(&text_out.stdout);
    assert!(
        !text.contains("\u{2713}") && !text.contains("all reference an existing test"),
        "empty scan must NOT render as ✓ / 'all reference an existing test'; \
         stdout was:\n{text}"
    );
    assert!(
        text.contains("no named-test step(s) found") && text.contains("nothing was verified"),
        "empty scan must state plainly that nothing was verified; stdout was:\n{text}"
    );

    // ── JSON output ───────────────────────────────────────────────────────
    let json_out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "check",
            "verification-evidence",
            "--format",
            "json",
        ])
        .output()
        .expect("check --format json");
    assert!(json_out.status.success(), "empty-scan case must exit 0");
    let v: serde_json::Value = serde_json::from_slice(&json_out.stdout).expect("json");
    assert_eq!(v["named_test_steps_checked"], 0);
    assert!(v["missing"].as_array().unwrap().is_empty());
    assert!(v["skipped"].as_array().unwrap().is_empty());
    assert_eq!(
        v["empty_scan"], true,
        "empty_scan must be true so a machine can distinguish the vacuous case \
         from a genuine pass; JSON was:\n{v}"
    );
}

/// #770 (REQ-290): a non-empty scan (real cargo-test steps, all pointing at
/// existing tests) keeps the pre-fix ✓ / "all reference an existing test"
/// wording and `empty_scan: false`. Guards against the new empty-scan branch
/// accidentally shadowing the genuine-pass shape.
///
/// rivet: verifies REQ-290
#[test]
fn check_verification_evidence_non_empty_scan_still_reads_as_pass() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/lib.rs"),
        "#[test]\nfn a_real_test() { assert!(true); }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: FV-001\n    type: requirement\n    title: v\n    status: implemented\n    \
             fields:\n      steps:\n        \
             - run: \"cargo test -p p a_real_test\"\n",
    )
    .unwrap();

    let text_out = Command::new(rivet_bin())
        .args(["--project", dirs, "check", "verification-evidence"])
        .output()
        .expect("check");
    assert!(text_out.status.success());
    let text = String::from_utf8_lossy(&text_out.stdout);
    assert!(
        text.contains("\u{2713}") && text.contains("all reference an existing test"),
        "a real pass must still render as ✓ / 'all reference an existing test'; \
         stdout was:\n{text}"
    );

    let json_out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "check",
            "verification-evidence",
            "--format",
            "json",
        ])
        .output()
        .expect("check --format json");
    let v: serde_json::Value = serde_json::from_slice(&json_out.stdout).expect("json");
    assert_eq!(v["named_test_steps_checked"], 1);
    assert_eq!(v["empty_scan"], false);
    assert_eq!(v["ok"], true);
}

/// #807 Defect 1 (REQ-236): a step's `cargo test --manifest-path <p> <filter>`
/// used to false-fail with "no test matching found" when the crate at `<p>`
/// lived in a nested workspace outside the default scan (`./src` + `./tests`).
/// The `--manifest-path` value was parsed only to prevent it being read as the
/// filter — then discarded. The fix threads it back through: the manifest's
/// parent directory is scanned for that step only, so the check no longer
/// hides the crate that cargo would have compiled.
///
/// A step without `--manifest-path`, in the same project, still fails on a
/// test that only exists in the nested workspace — proving the widening is
/// scoped to the flag and does not blanket-expand every step's scan.
///
/// rivet: verifies REQ-236
/// rivet: verifies REQ-295
#[test]
fn check_verification_evidence_scans_the_crate_named_by_manifest_path() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    // Nested independent workspace outside `./src` and `./tests`.
    std::fs::create_dir_all(dir.join("compat/mudp-dataformats/src")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    // Root `./src` carries an unrelated fn — enough to make
    // `default_marker_scan_paths` return `./src` (confining the base scan) so
    // the nested `compat/` is genuinely invisible without the fix.
    std::fs::write(dir.join("src/lib.rs"), "pub fn helper() {}\n").unwrap();
    // The real test lives only in the nested crate.
    std::fs::write(
        dir.join("compat/mudp-dataformats/Cargo.toml"),
        "[package]\nname = \"mudp-dataformats\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("compat/mudp-dataformats/src/lib.rs"),
        "#[test]\nfn decode_roundtrip() { assert!(true); }\n",
    )
    .unwrap();
    // Two steps: one carries `--manifest-path` (must pass); one names the
    // same nested-only test without the flag (must still fail — the widening
    // is per-step, not global).
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: FV-001\n    type: requirement\n    title: v\n    status: implemented\n    \
             fields:\n      steps:\n        \
             - run: \"cargo test --manifest-path compat/mudp-dataformats/Cargo.toml decode_roundtrip\"\n  \
         - id: FV-002\n    type: requirement\n    title: v\n    status: implemented\n    \
             fields:\n      steps:\n        \
             - run: \"cargo test -p p decode_roundtrip\"\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "check",
            "verification-evidence",
            "--format",
            "json",
        ])
        .output()
        .expect("check");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(v["named_test_steps_checked"], 2);
    let missing: Vec<&str> = v["missing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["artifact"].as_str().unwrap())
        .collect();
    // FV-001 (with --manifest-path) resolves against the nested scan and passes.
    // FV-002 (without) still fails — its default scan cannot see the test.
    assert_eq!(
        missing,
        vec!["FV-002"],
        "the --manifest-path widening must be per-step, not global"
    );
    assert!(
        !out.status.success(),
        "the without-flag step still legitimately fails"
    );
}

/// #547 (REQ-238): `rivet trace-results <req>` walks FORWARD from a requirement
/// to the test results that cover it (the reverse of the authored `verifies`
/// direction) and rolls up a pass/fail verdict — the data behind the graphical
/// dashboard trace view. Exits non-zero when a covering test failed.
///
/// rivet: verifies REQ-238
#[test]
fn trace_results_forward_from_requirement_to_test_outcome() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::create_dir_all(dir.join("results")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\nresults: results\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: REQ-1\n    type: requirement\n    title: r\n    status: approved\n  \
         - id: TEST-1\n    type: test\n    title: t\n    status: approved\n    \
             links:\n      - type: verifies\n        target: REQ-1\n",
    )
    .unwrap();
    let write_result = |status: &str| {
        std::fs::write(
            dir.join("results/run1.yaml"),
            format!(
                "run:\n  id: run-1\n  timestamp: \"2026-07-01T00:00:00Z\"\n\
                 results:\n  - artifact: TEST-1\n    status: {status}\n"
            ),
        )
        .unwrap();
    };

    // Passing result → verdict passing, exit 0, TEST-1 reached with status.
    write_result("pass");
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "trace-results",
            "REQ-1",
            "--format",
            "json",
        ])
        .output()
        .expect("trace-results");
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    assert_eq!(v["verdict"], "passing");
    assert_eq!(v["nodes"][0]["artifact_id"], "TEST-1");
    assert_eq!(v["nodes"][0]["status"], "pass");

    // Failing result → exit non-zero (gate-usable).
    write_result("fail");
    let out2 = Command::new(rivet_bin())
        .args(["--project", dirs, "trace-results", "REQ-1"])
        .output()
        .expect("trace-results");
    assert!(
        !out2.status.success(),
        "a failing covering test must make trace-results exit non-zero"
    );
}

/// #620 (REQ-241): `rivet validate` (default salsa path) and
/// `rivet validate --direct` (library path) must produce IDENTICAL results
/// on the same project. A user reported them disagreeing — one flagging
/// errors the other didn't. The substantive divergence (self-links counted
/// as closing a rule) was fixed in #627; the last residual difference was
/// the `--explain <id>` hint naming a different example artifact because the
/// two paths collect artifacts in different orders. Both are now covered.
///
/// rivet: verifies REQ-241
#[test]
fn validate_and_direct_produce_identical_output() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    // A project that exercises coverage gaps, a self-satisfying link (the
    // #627 case), and multiple artifacts (so any order-dependent hint or
    // list would diverge between the two paths).
    std::fs::write(
        dir.join("artifacts").join("reqs.yaml"),
        "artifacts:\n  \
         - id: REQ-001\n    type: requirement\n    title: self-sat\n    status: approved\n    \
           links:\n      - type: satisfies\n        target: REQ-001\n  \
         - id: REQ-002\n    type: requirement\n    title: second\n    status: approved\n  \
         - id: REQ-003\n    type: requirement\n    title: third\n    status: approved\n",
    )
    .unwrap();

    let run = |extra: &[&str]| -> String {
        let mut args = vec!["--project", dirs, "validate"];
        args.extend_from_slice(extra);
        let out = Command::new(rivet_bin())
            .args(&args)
            .output()
            .expect("validate");
        // Drop the `Schemas:` provenance footer (identical here, but not the
        // subject of the test) and sort so ordering of independent diagnostic
        // lines is not itself the assertion — the content must match.
        let mut lines: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| !l.starts_with("Schemas:"))
            .map(str::to_string)
            .collect();
        lines.sort();
        lines.join("\n")
    };

    let salsa = run(&[]);
    let direct = run(&["--direct"]);
    assert_eq!(
        salsa, direct,
        "`validate` and `validate --direct` must produce identical results (#620)"
    );
}

/// REQ-064: a `derives-from-external` link (the cross-org variant of
/// `derives-from`, terminating at an `external-anchor`) must satisfy a
/// required `derives-from` link-field. Before the fix the cardinality
/// check counted only exact `derives-from` links, so a sw-req that
/// derived from an external anchor failed with a spurious
/// `link 'derives-from' requires at least 1 target, found 0` Error.
///
/// rivet: verifies REQ-064
#[test]
fn validate_accepts_derives_from_external_structured_target() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "aspice", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("rivet init");
    assert!(
        init.status.success(),
        "init: {}",
        String::from_utf8_lossy(&init.stderr)
    );

    std::fs::write(
        dir.join("artifacts").join("ext.yaml"),
        "artifacts:\n\
         \x20 - id: ANCHOR-X\n\
         \x20   type: external-anchor\n\
         \x20   title: ACME anchor\n\
         \x20   status: approved\n\
         \x20   fields:\n\
         \x20     source-of-truth: {org: acme, contract: PO-1, doc-id: D-1}\n\
         \x20     expected-derived-types: [sw-req]\n\
         \x20     received-status: received-other\n\
         \x20 - id: SWREQ-X\n\
         \x20   type: sw-req\n\
         \x20   title: Derives from an external anchor\n\
         \x20   status: draft\n\
         \x20   fields: {req-type: functional, priority: must}\n\
         \x20   links:\n\
         \x20     - type: derives-from-external\n\
         \x20       target: {org: acme, contract: PO-1, doc-id: D-1, anchor: ANCHOR-X}\n",
    )
    .expect("write ext.yaml");

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "validate",
            "--format",
            "json",
        ])
        .output()
        .expect("rivet validate");
    let parsed: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("validate JSON must be valid");
    let diags = parsed
        .get("diagnostics")
        .and_then(|v| v.as_array())
        .expect("diagnostics array");
    let spurious = diags.iter().any(|d| {
        d.get("artifact_id").and_then(|a| a.as_str()) == Some("SWREQ-X")
            && d.get("rule").and_then(|r| r.as_str()) == Some("cardinality")
            && d.get("message")
                .and_then(|m| m.as_str())
                .is_some_and(|m| m.contains("requires at least 1 target"))
    });
    assert!(
        !spurious,
        "a derives-from-external link must satisfy the derives-from \
         link-field cardinality; got: {parsed}"
    );
}

/// REQ-075 / F2: two artifacts that declare the same `id` collapse
/// silently — `Store::upsert` is last-write-wins, so by the time
/// `validate::validate` runs only one survives and the validator is
/// structurally blind to the collision. `rivet validate` must detect the
/// duplicate at LOAD time and emit a `duplicate-artifact-id` Error
/// diagnostic naming both source files. Verified for both the two-files
/// case and the twice-in-one-file case.
///
/// rivet: verifies REQ-075
#[test]
fn validate_detects_duplicate_artifact_ids() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("failed to execute rivet init");
    assert!(
        init.status.success(),
        "rivet init must exit 0. stderr: {}",
        String::from_utf8_lossy(&init.stderr)
    );

    // Two artifact files that both declare `id: REQ-DUP`. `upsert` keeps
    // only one; the load-time duplicate check must still see both.
    std::fs::write(
        dir.join("artifacts").join("file-a.yaml"),
        "artifacts:\n  - id: REQ-DUP\n    type: requirement\n    \
         title: First definition\n    status: draft\n    \
         fields:\n      priority: must\n      category: functional\n",
    )
    .expect("write file-a.yaml");
    std::fs::write(
        dir.join("artifacts").join("file-b.yaml"),
        "artifacts:\n  - id: REQ-DUP\n    type: requirement\n    \
         title: Second definition\n    status: draft\n    \
         fields:\n      priority: must\n      category: functional\n",
    )
    .expect("write file-b.yaml");

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "validate",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet validate");

    assert!(
        !out.status.success(),
        "validate must exit non-zero when an artifact id is duplicated"
    );
    let parsed: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("validate JSON must be valid");
    assert_eq!(
        parsed.get("result").and_then(|v| v.as_str()),
        Some("FAIL"),
        "result must be FAIL; got: {parsed}"
    );
    assert!(
        parsed.get("errors").and_then(|v| v.as_u64()).unwrap_or(0) >= 1,
        "errors must be >= 1; got: {parsed}"
    );
    let diags = parsed
        .get("diagnostics")
        .and_then(|v| v.as_array())
        .expect("diagnostics array");
    let dup = diags
        .iter()
        .find(|d| d.get("rule").and_then(|r| r.as_str()) == Some("duplicate-artifact-id"))
        .unwrap_or_else(|| {
            panic!("expected a diagnostic with rule 'duplicate-artifact-id'; got: {parsed}")
        });
    let msg = dup
        .get("message")
        .and_then(|m| m.as_str())
        .expect("duplicate diagnostic must have a message");
    assert!(
        msg.contains("REQ-DUP"),
        "the duplicate-artifact-id message must name the colliding id; got: {msg}"
    );
    assert!(
        msg.contains("file-a.yaml") && msg.contains("file-b.yaml"),
        "the duplicate-artifact-id message must name both source files; got: {msg}"
    );

    // The same ID twice within a SINGLE file's `artifacts:` list.
    let tmp2 = tempfile::tempdir().expect("create temp dir 2");
    let dir2 = tmp2.path();
    let init2 = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir2.to_str().unwrap()])
        .output()
        .expect("failed to execute rivet init (2)");
    assert!(init2.status.success(), "rivet init (2) must exit 0");
    std::fs::write(
        dir2.join("artifacts").join("requirements.yaml"),
        "artifacts:\n  - id: REQ-DUP\n    type: requirement\n    \
         title: First\n    status: draft\n    \
         fields:\n      priority: must\n      category: functional\n  \
         - id: REQ-DUP\n    type: requirement\n    \
         title: Second\n    status: draft\n    \
         fields:\n      priority: must\n      category: functional\n",
    )
    .expect("write requirements.yaml with duplicate");

    let out2 = Command::new(rivet_bin())
        .args([
            "--project",
            dir2.to_str().unwrap(),
            "validate",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet validate (2)");
    assert!(
        !out2.status.success(),
        "validate must exit non-zero for two same-id entries in one file"
    );
    let parsed2: serde_json::Value =
        serde_json::from_slice(&out2.stdout).expect("validate JSON (2) must be valid");
    let diags2 = parsed2
        .get("diagnostics")
        .and_then(|v| v.as_array())
        .expect("diagnostics array (2)");
    assert!(
        diags2
            .iter()
            .any(|d| d.get("rule").and_then(|r| r.as_str()) == Some("duplicate-artifact-id")),
        "two same-id entries in one file must produce a duplicate-artifact-id diagnostic; \
         got: {parsed2}"
    );
}

/// #746: a `rivet.yaml` that lists both a directory source AND an
/// individual file source inside that directory used to fail validate
/// with N `duplicate-artifact-id` errors (one per id in the overlapped
/// file). The message on each was "id X is declared more than once: A
/// and A" — same path on both sides, since the file loaded twice via
/// the two sources.
///
/// The fix reports the overlap ONCE as an `overlapping-source` warning
/// pointing at rivet.yaml, and suppresses the per-id self-collision
/// errors that were only symptoms of the config.
///
/// rivet: verifies REQ-004
/// rivet: verifies REQ-302
#[test]
fn validate_reports_source_overlap_once_and_suppresses_self_collisions() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("failed to execute rivet init");
    assert!(init.status.success(), "rivet init must exit 0");

    // Write a nested source layout: `artifacts/` will be listed as
    // both a directory source AND as one of its files individually
    // (using different formats — the pattern from spar's reproducer).
    let overlapped_file = dir.join("artifacts").join("requirements.yaml");
    std::fs::write(
        &overlapped_file,
        "artifacts:\n  - id: REQ-A\n    type: requirement\n    \
         title: A\n    status: draft\n    \
         fields:\n      priority: must\n      category: functional\n  \
         - id: REQ-B\n    type: requirement\n    \
         title: B\n    status: draft\n    \
         fields:\n      priority: must\n      category: functional\n",
    )
    .expect("write overlapped requirements.yaml");

    // Rewrite rivet.yaml to declare the overlapping sources. Preserve
    // the seeded schema so `rivet validate` still finds a schema set.
    let rivet_yaml_path = dir.join("rivet.yaml");
    let existing = std::fs::read_to_string(&rivet_yaml_path).expect("read rivet.yaml");
    // Replace whatever sources block the init wrote with our overlapping
    // pair. Keeps the rest of the config (project name, schemas) intact.
    let mut lines: Vec<String> = existing.lines().map(String::from).collect();
    if let Some(start) = lines.iter().position(|l| l.starts_with("sources:")) {
        let end = lines[start + 1..]
            .iter()
            .position(|l| !l.starts_with(' ') && !l.starts_with('-') && !l.is_empty())
            .map(|off| start + 1 + off)
            .unwrap_or(lines.len());
        lines.drain(start..end);
    }
    lines.push(String::new());
    lines.push("sources:".into());
    lines.push("  - path: artifacts".into());
    lines.push("    format: generic-yaml".into());
    lines.push("  - path: artifacts/requirements.yaml".into());
    lines.push("    format: generic-yaml".into());
    std::fs::write(&rivet_yaml_path, lines.join("\n") + "\n").expect("write rivet.yaml");

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "validate",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet validate");
    let parsed: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("validate JSON must be valid");
    let diags = parsed
        .get("diagnostics")
        .and_then(|v| v.as_array())
        .expect("diagnostics array");

    // Exactly one overlapping-source warning, naming rivet.yaml.
    let overlap_diags: Vec<_> = diags
        .iter()
        .filter(|d| d.get("rule").and_then(|r| r.as_str()) == Some("overlapping-source"))
        .collect();
    assert_eq!(
        overlap_diags.len(),
        1,
        "exactly one overlapping-source warning expected; got: {parsed}"
    );
    assert_eq!(
        overlap_diags[0].get("severity").and_then(|s| s.as_str()),
        Some("warning"),
    );
    let msg = overlap_diags[0]
        .get("message")
        .and_then(|m| m.as_str())
        .expect("overlap diagnostic must have a message");
    assert!(
        msg.contains("artifacts") && msg.contains("requirements.yaml"),
        "overlap message must name both source paths; got: {msg}"
    );

    // ZERO duplicate-artifact-id errors — every self-collision was
    // suppressed because the overlapped file is known to be part of an
    // overlap.
    let dup_diags: Vec<_> = diags
        .iter()
        .filter(|d| d.get("rule").and_then(|r| r.as_str()) == Some("duplicate-artifact-id"))
        .collect();
    assert!(
        dup_diags.is_empty(),
        "duplicate-artifact-id must be silent when the collision is self-loading via overlapping sources; got: {dup_diags:?}"
    );
}

/// #746: `rivet validate --format json` on the same repo state must
/// produce byte-identical output across runs. The prior nondeterminism
/// came from `store.iter()` (HashMap) reaching the diagnostics vec and
/// from `LifecycleGap.missing` being a HashSet-derived Vec — both
/// flipped between runs depending on hasher seed.
///
/// rivet: verifies REQ-159
/// rivet: verifies REQ-302
#[test]
fn validate_output_is_deterministic_across_runs() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("failed to execute rivet init");
    assert!(init.status.success(), "rivet init must exit 0");

    // Seed a few artifacts with mixed statuses so that some coverage
    // diagnostics fire, exercising more of the validation passes.
    std::fs::write(
        dir.join("artifacts").join("requirements.yaml"),
        (0..10)
            .map(|i| {
                format!(
                    "  - id: REQ-{i:03}\n    type: requirement\n    \
                     title: Requirement {i}\n    status: implemented\n    \
                     fields:\n      priority: must\n      category: functional\n"
                )
            })
            .fold("artifacts:\n".to_string(), |acc, s| acc + &s),
    )
    .expect("write requirements.yaml");

    let run = || -> Vec<u8> {
        let out = Command::new(rivet_bin())
            .args([
                "--project",
                dir.to_str().unwrap(),
                "validate",
                "--format",
                "json",
            ])
            .output()
            .expect("failed to execute rivet validate");
        out.stdout
    };

    // Run three times — three chances to catch a hasher-seed-dependent
    // ordering flip. All three outputs must be byte-identical.
    let a = run();
    let b = run();
    let c = run();
    assert_eq!(
        a, b,
        "validate JSON output must be byte-identical across runs"
    );
    assert_eq!(
        b, c,
        "validate JSON output must be byte-identical across runs"
    );
}

/// REQ-076: an orphan artifact — no inbound and no outbound links,
/// disconnected from the traceability graph — must be surfaced by
/// `rivet validate` as an `orphan-artifact` diagnostic. Severity is
/// Warning by default (so a project with orphans does not hard-fail),
/// promotable to Error with `--strict-orphans`.
///
/// rivet: verifies REQ-076
#[test]
fn validate_reports_orphans_as_warnings() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("failed to execute rivet init");
    assert!(
        init.status.success(),
        "rivet init must exit 0. stderr: {}",
        String::from_utf8_lossy(&init.stderr)
    );

    // Replace the seeded artifacts with a single requirement that has no
    // links of any kind — a textbook orphan.
    std::fs::write(
        dir.join("artifacts").join("requirements.yaml"),
        "artifacts:\n  - id: REQ-ORPHAN\n    type: requirement\n    \
         title: Disconnected requirement\n    status: draft\n    \
         fields:\n      priority: must\n      category: functional\n",
    )
    .expect("write requirements.yaml");

    // Default run: orphan surfaces as a Warning; the run still exits 0
    // (orphans must not hard-fail by default).
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "validate",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet validate");
    let parsed: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("validate JSON must be valid");
    let diags = parsed
        .get("diagnostics")
        .and_then(|v| v.as_array())
        .expect("diagnostics array");
    let orphan = diags
        .iter()
        .find(|d| {
            d.get("rule").and_then(|r| r.as_str()) == Some("orphan-artifact")
                && d.get("artifact_id").and_then(|a| a.as_str()) == Some("REQ-ORPHAN")
        })
        .unwrap_or_else(|| {
            panic!("expected an orphan-artifact diagnostic for REQ-ORPHAN; got: {parsed}")
        });
    assert_eq!(
        orphan.get("severity").and_then(|s| s.as_str()),
        Some("warning"),
        "orphan-artifact must default to severity 'warning'; got: {orphan}"
    );

    // `--strict-orphans` promotes the same diagnostic to Error and the
    // run exits non-zero.
    let strict = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "validate",
            "--format",
            "json",
            "--strict-orphans",
        ])
        .output()
        .expect("failed to execute rivet validate --strict-orphans");
    assert!(
        !strict.status.success(),
        "validate --strict-orphans must exit non-zero when an orphan exists"
    );
    let parsed_strict: serde_json::Value =
        serde_json::from_slice(&strict.stdout).expect("strict validate JSON must be valid");
    assert_eq!(
        parsed_strict.get("result").and_then(|v| v.as_str()),
        Some("FAIL"),
        "result must be FAIL under --strict-orphans; got: {parsed_strict}"
    );
    let strict_orphan = parsed_strict
        .get("diagnostics")
        .and_then(|v| v.as_array())
        .expect("strict diagnostics array")
        .iter()
        .find(|d| {
            d.get("rule").and_then(|r| r.as_str()) == Some("orphan-artifact")
                && d.get("artifact_id").and_then(|a| a.as_str()) == Some("REQ-ORPHAN")
        })
        .unwrap_or_else(|| {
            panic!("expected an orphan-artifact diagnostic under --strict-orphans; got: {parsed_strict}")
        });
    assert_eq!(
        strict_orphan.get("severity").and_then(|s| s.as_str()),
        Some("error"),
        "orphan-artifact must be severity 'error' under --strict-orphans; got: {strict_orphan}"
    );
}

/// REQ-065 / AoU-X1: by default the consumer's `rivet validate` says
/// nothing about a linked external's own validation state — the
/// `cross_repo_diagnostics` array is empty. `--with-externals-validate`
/// runs validate inside each external and surfaces its diagnostics.
///
/// rivet: verifies REQ-065
#[test]
fn validate_with_externals_validate_surfaces_supplier_diagnostics() {
    let root = tempfile::tempdir().expect("temp dir");
    let supplier = root.path().join("supplier");
    let consumer = root.path().join("consumer");
    std::fs::create_dir_all(&supplier).unwrap();
    std::fs::create_dir_all(&consumer).unwrap();

    // Supplier: a dev project with two deliberately invalid-priority reqs.
    let init_s = Command::new(rivet_bin())
        .args([
            "init",
            "--preset",
            "dev",
            "--dir",
            supplier.to_str().unwrap(),
        ])
        .output()
        .expect("init supplier");
    assert!(
        init_s.status.success(),
        "init supplier: {}",
        String::from_utf8_lossy(&init_s.stderr)
    );
    std::fs::write(
        supplier.join("artifacts").join("reqs.yaml"),
        "artifacts:\n\
         \x20 - id: REQ-S1\n    type: requirement\n    title: Bad priority one\n\
         \x20   status: approved\n    fields: {priority: NotValid, category: functional}\n\
         \x20 - id: REQ-S2\n    type: requirement\n    title: Bad priority two\n\
         \x20   status: approved\n    fields: {priority: AlsoBad, category: functional}\n",
    )
    .expect("write supplier reqs");

    // Consumer: links the supplier as a path external.
    let init_c = Command::new(rivet_bin())
        .args([
            "init",
            "--preset",
            "dev",
            "--dir",
            consumer.to_str().unwrap(),
        ])
        .output()
        .expect("init consumer");
    assert!(
        init_c.status.success(),
        "init consumer: {}",
        String::from_utf8_lossy(&init_c.stderr)
    );
    std::fs::write(
        consumer.join("rivet.yaml"),
        format!(
            "project:\n  name: consumer\n  version: \"0.1.0\"\n  schemas: [common, dev]\n\
             externals:\n  sup:\n    path: {}\n    prefix: sup\n\
             sources:\n  - path: artifacts\n    format: generic-yaml\n",
            supplier.display()
        ),
    )
    .expect("write consumer rivet.yaml");
    let sync = Command::new(rivet_bin())
        .args(["--project", consumer.to_str().unwrap(), "sync"])
        .output()
        .expect("rivet sync");
    assert!(
        sync.status.success(),
        "sync: {}",
        String::from_utf8_lossy(&sync.stderr)
    );

    // Default validate — cross_repo_diagnostics MUST be empty.
    let plain = Command::new(rivet_bin())
        .args([
            "--project",
            consumer.to_str().unwrap(),
            "validate",
            "--format",
            "json",
        ])
        .output()
        .expect("validate plain");
    let plain_json: serde_json::Value =
        serde_json::from_slice(&plain.stdout).expect("plain validate JSON");
    assert_eq!(
        plain_json
            .get("cross_repo_diagnostics")
            .and_then(|v| v.as_array())
            .map(|a| a.len()),
        Some(0),
        "default validate must not surface external diagnostics; got: {plain_json}"
    );

    // --with-externals-validate — MUST surface the supplier's warnings.
    let withv = Command::new(rivet_bin())
        .args([
            "--project",
            consumer.to_str().unwrap(),
            "validate",
            "--with-externals-validate",
            "--format",
            "json",
        ])
        .output()
        .expect("validate --with-externals-validate");
    let withv_json: serde_json::Value =
        serde_json::from_slice(&withv.stdout).expect("validate JSON");
    let crd = withv_json
        .get("cross_repo_diagnostics")
        .and_then(|v| v.as_array())
        .expect("cross_repo_diagnostics array");
    assert!(
        crd.len() >= 3,
        "expected >= 3 supplier diagnostics; got {}: {withv_json}",
        crd.len()
    );
    let first = &crd[0];
    for key in [
        "source_project",
        "source_artifact_id",
        "severity",
        "rule",
        "message",
    ] {
        assert!(first.get(key).is_some(), "entry missing '{key}': {first}");
    }
    assert_eq!(
        first.get("source_project").and_then(|v| v.as_str()),
        Some("sup"),
        "source_project must be the external prefix; got: {first}"
    );
}

/// REQ-082: a linked external repo's OWN schema violations must not be
/// counted against the consumer's default `rivet validate`. External
/// (`prefix:ID`) artifacts are in the store only so cross-links resolve;
/// validating the supplier's project is opt-in (`--with-externals-validate`).
///
/// rivet: verifies REQ-082
#[test]
fn validate_does_not_count_external_repo_violations() {
    let root = tempfile::tempdir().expect("temp dir");
    let supplier = root.path().join("supplier");
    let consumer = root.path().join("consumer");
    std::fs::create_dir_all(&supplier).unwrap();
    std::fs::create_dir_all(&consumer).unwrap();

    // Supplier: a dev project carrying a real schema violation
    // (out-of-enum priority) — the kind of error that, before REQ-082,
    // flooded the consumer's error total after `rivet sync`.
    let init_s = Command::new(rivet_bin())
        .args([
            "init",
            "--preset",
            "dev",
            "--dir",
            supplier.to_str().unwrap(),
        ])
        .output()
        .expect("init supplier");
    assert!(
        init_s.status.success(),
        "init supplier: {}",
        String::from_utf8_lossy(&init_s.stderr)
    );
    std::fs::write(
        supplier.join("artifacts").join("bad.yaml"),
        "artifacts:\n\
         \x20 - id: REQ-SUPPLIER-BAD\n    type: requirement\n\
         \x20   title: Supplier req with an invalid priority\n\
         \x20   status: approved\n\
         \x20   fields: {priority: TotallyInvalid, category: functional}\n",
    )
    .expect("write supplier bad.yaml");

    let init_c = Command::new(rivet_bin())
        .args([
            "init",
            "--preset",
            "dev",
            "--dir",
            consumer.to_str().unwrap(),
        ])
        .output()
        .expect("init consumer");
    assert!(
        init_c.status.success(),
        "init consumer: {}",
        String::from_utf8_lossy(&init_c.stderr)
    );
    std::fs::write(
        consumer.join("rivet.yaml"),
        format!(
            "project:\n  name: consumer\n  version: \"0.1.0\"\n  schemas: [common, dev]\n\
             externals:\n  sup:\n    path: {}\n    prefix: sup\n\
             sources:\n  - path: artifacts\n    format: generic-yaml\n",
            supplier.display()
        ),
    )
    .expect("write consumer rivet.yaml");
    let sync = Command::new(rivet_bin())
        .args(["--project", consumer.to_str().unwrap(), "sync"])
        .output()
        .expect("rivet sync");
    assert!(
        sync.status.success(),
        "sync: {}",
        String::from_utf8_lossy(&sync.stderr)
    );

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            consumer.to_str().unwrap(),
            "validate",
            "--format",
            "json",
        ])
        .output()
        .expect("validate");
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).expect("validate JSON");
    let diags = parsed
        .get("diagnostics")
        .and_then(|v| v.as_array())
        .expect("diagnostics array");
    let external_diags: Vec<_> = diags
        .iter()
        .filter(|d| {
            d.get("artifact_id")
                .and_then(|a| a.as_str())
                .is_some_and(|id| id.starts_with("sup:"))
        })
        .collect();
    assert!(
        external_diags.is_empty(),
        "the consumer's validate must not carry diagnostics for the \
         external repo's own artifacts; got: {external_diags:?}"
    );
}

/// #649 / DD-017 / REQ-065 (AoU-X1): the consumer's default `rivet
/// validate` must NOT fail on the SUPPLIER'S own outgoing external
/// references — a consumer that declares only supplier `sup` cannot be
/// expected to know or declare supplier's own externals (DD-017:
/// "declare direct deps only"). The consumer's cross-ref check now
/// walks only consumer-owned links; supplier internals stay in the
/// supplier's validation gate.
///
/// The reverse case must still fire: a consumer artifact whose own link
/// targets an undeclared prefix continues to surface `UnknownPrefix`.
///
/// rivet: verifies REQ-065
#[test]
fn validate_does_not_leak_transitive_external_prefixes() {
    let root = tempfile::tempdir().expect("temp dir");
    let supplier = root.path().join("supplier");
    let consumer = root.path().join("consumer");
    std::fs::create_dir_all(&supplier).unwrap();
    std::fs::create_dir_all(&consumer).unwrap();

    // Supplier: a dev project whose own artifact carries an outgoing
    // link to `super:REQ-EXT` — a prefix that would be one of the
    // supplier's own externals. The consumer never declares `super:`.
    let init_s = Command::new(rivet_bin())
        .args([
            "init",
            "--preset",
            "dev",
            "--dir",
            supplier.to_str().unwrap(),
        ])
        .output()
        .expect("init supplier");
    assert!(
        init_s.status.success(),
        "init supplier: {}",
        String::from_utf8_lossy(&init_s.stderr)
    );
    std::fs::write(
        supplier.join("artifacts").join("with-transitive.yaml"),
        "artifacts:\n\
         \x20 - id: REQ-SUPPLIER-A\n    type: requirement\n\
         \x20   title: Supplier req linking to its own external\n\
         \x20   status: approved\n\
         \x20   fields: {priority: must, category: functional}\n\
         \x20   links:\n\
         \x20     - type: satisfies\n\
         \x20       target: super:REQ-EXT\n",
    )
    .expect("write supplier with-transitive.yaml");

    // Consumer: declares supplier ONLY; never mentions `super:`. It
    // ALSO carries a legitimately broken outgoing ref of its own
    // (`xyz:REQ-BOGUS`) so we can assert the counter-case: the fix
    // must not silently accept the consumer's own broken external refs.
    let init_c = Command::new(rivet_bin())
        .args([
            "init",
            "--preset",
            "dev",
            "--dir",
            consumer.to_str().unwrap(),
        ])
        .output()
        .expect("init consumer");
    assert!(
        init_c.status.success(),
        "init consumer: {}",
        String::from_utf8_lossy(&init_c.stderr)
    );
    std::fs::write(
        consumer.join("artifacts").join("bogus.yaml"),
        "artifacts:\n\
         \x20 - id: REQ-CONS-A\n    type: requirement\n\
         \x20   title: Consumer req with a locally-broken external ref\n\
         \x20   status: approved\n\
         \x20   fields: {priority: must, category: functional}\n\
         \x20   links:\n\
         \x20     - type: satisfies\n\
         \x20       target: xyz:REQ-BOGUS\n",
    )
    .expect("write consumer bogus.yaml");
    std::fs::write(
        consumer.join("rivet.yaml"),
        format!(
            "project:\n  name: consumer\n  version: \"0.1.0\"\n  schemas: [common, dev]\n\
             externals:\n  sup:\n    path: {}\n    prefix: sup\n\
             sources:\n  - path: artifacts\n    format: generic-yaml\n",
            supplier.display()
        ),
    )
    .expect("write consumer rivet.yaml");
    let sync = Command::new(rivet_bin())
        .args(["--project", consumer.to_str().unwrap(), "sync"])
        .output()
        .expect("rivet sync");
    assert!(
        sync.status.success(),
        "sync: {}",
        String::from_utf8_lossy(&sync.stderr)
    );

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            consumer.to_str().unwrap(),
            "validate",
            "--format",
            "json",
        ])
        .output()
        .expect("validate");
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).expect("validate JSON");
    let broken = parsed
        .get("broken_cross_refs")
        .and_then(|v| v.as_array())
        .expect("broken_cross_refs array");
    let leaked: Vec<_> = broken
        .iter()
        .filter(|b| {
            b.get("reference")
                .and_then(|r| r.as_str())
                .is_some_and(|r| r.starts_with("super:"))
        })
        .collect();
    assert!(
        leaked.is_empty(),
        "#649: supplier's own external refs must NOT leak into the \
         consumer's cross-ref check; got: {leaked:?}"
    );
    let own_bad: Vec<_> = broken
        .iter()
        .filter(|b| {
            b.get("reference")
                .and_then(|r| r.as_str())
                .is_some_and(|r| r.starts_with("xyz:"))
        })
        .collect();
    assert!(
        !own_bad.is_empty(),
        "the consumer's own broken external ref (`xyz:REQ-BOGUS`) must \
         still surface as an UnknownPrefix broken cross-ref; got only: {broken:?}"
    );
}

// ── rivet stats ─────────────────────────────────────────────────────────

/// `rivet stats --format json` produces valid JSON with total count.
#[test]
fn stats_json() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "stats",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet stats --format json");

    assert!(
        output.status.success(),
        "rivet stats --format json must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("stats JSON must be valid");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("stats"),
    );
    assert!(
        parsed.get("total").and_then(|v| v.as_u64()).unwrap_or(0) > 0,
        "stats must report at least one artifact"
    );
    assert!(
        parsed.get("types").is_some(),
        "stats JSON must contain 'types' breakdown"
    );
}

// ── rivet list ──────────────────────────────────────────────────────────

/// `rivet list --format json` produces valid JSON with artifacts array.
#[test]
fn list_json() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "list",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet list --format json");

    assert!(
        output.status.success(),
        "rivet list --format json must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("list JSON must be valid");

    assert_eq!(parsed.get("command").and_then(|v| v.as_str()), Some("list"),);
    assert!(
        parsed.get("artifacts").and_then(|v| v.as_array()).is_some(),
        "list JSON must contain 'artifacts' array"
    );
    assert!(
        parsed.get("count").and_then(|v| v.as_u64()).unwrap_or(0) > 0,
        "list must report at least one artifact"
    );
}

/// `rivet sql` runs read-only SQL over the store with no server/MCP (REQ-229).
/// Covers the schema projection and a JOIN (the V-closure query).
// rivet: verifies REQ-229
#[test]
fn sql_join_and_json_over_the_store() {
    // JOIN: requirements with no incoming `verifies` link — the V-closure set.
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "sql",
            "SELECT id FROM artifacts WHERE type='requirement' \
             AND id NOT IN (SELECT target FROM links WHERE link_type='verifies') \
             ORDER BY id",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet sql");

    assert!(
        output.status.success(),
        "rivet sql must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("sql JSON must be valid");
    let rows = parsed
        .as_array()
        .expect("sql --format json is an array of rows");
    assert!(
        rows.iter()
            .all(|r| r.get("id").and_then(|v| v.as_str()).is_some()),
        "each row must carry the projected `id` column"
    );
}

/// Every file under `dir`, as (relative path, bytes), for byte-identity
/// comparison. REQ-366 is explicit that asserting the exit code is not enough:
/// the exit code was already correct, the WRITES were the defect, so a test
/// that checks only the code passes straight over it.
fn tree_snapshot(dir: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &std::path::Path, d: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = std::fs::read_dir(d) else {
            return;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else if let Ok(bytes) = std::fs::read(&p) {
                let rel = p.strip_prefix(base).unwrap_or(&p).display().to_string();
                out.push((rel, bytes));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// A dev project with one requirement file, for batch tests.
fn batch_project() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
            .output()
            .expect("init")
            .status
            .success()
    );
    for entry in std::fs::read_dir(dir.join("artifacts"))
        .expect("artifacts dir")
        .flatten()
    {
        if entry.path().extension().is_some_and(|e| e == "yaml") {
            std::fs::remove_file(entry.path()).expect("remove scaffold");
        }
    }
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        "artifacts:\n  \
         - id: REQ-1\n    type: requirement\n    title: Seed\n    status: draft\n",
    )
    .unwrap();
    tmp
}

// rivet: verifies REQ-367
#[test]
fn a_batch_that_fails_partway_writes_nothing_at_all() {
    // #955: Phase 1 validates every mutation, which READS as all-or-nothing,
    // and Phase 2 then wrote one file at a time. `find_file_for_type` is not
    // checked in Phase 1, so a later `add` for a type with no file failed
    // AFTER earlier mutations were already on disk.
    //
    // The type matters. `feature` is declared by the dev schema with NO
    // required fields, so it passes Phase 1 and fails in Phase 2 — which is
    // the only way this test touches the staging at all. An earlier draft used
    // `design-decision`, whose required `rationale` made Phase 1 reject it, so
    // Phase 2 never ran and the test passed against the OLD write-immediately
    // code. Caught by a negative control; do not swap the type without
    // re-running one.
    let tmp = batch_project();
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let batch = dir.join("batch.yaml");
    std::fs::write(
        &batch,
        "mutations:\n\
         \x20 - action: modify\n    id: REQ-1\n    set_title: CHANGED\n\
         \x20 - action: add\n    type: feature\n    title: no file for this type\n",
    )
    .unwrap();

    let before = tree_snapshot(dir);
    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "batch", batch.to_str().unwrap()])
        .output()
        .expect("batch");
    assert!(
        !out.status.success(),
        "a batch whose second mutation cannot resolve a file must fail:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let after = tree_snapshot(dir);
    assert_eq!(before.len(), after.len(), "no file created or removed");
    for ((pb, cb), (pa, ca)) in before.iter().zip(after.iter()) {
        assert_eq!(pb, pa);
        assert_eq!(
            cb, ca,
            "FILE WRITTEN BY A FAILED BATCH: {pb}\n\
             the first mutation must not survive the second one failing"
        );
    }
    // And specifically: the modify that came FIRST must not have landed.
    let reqs = std::fs::read_to_string(dir.join("artifacts/reqs.yaml")).unwrap();
    assert!(
        !reqs.contains("CHANGED"),
        "the first mutation was written despite the batch failing:\n{reqs}"
    );
}

// rivet: verifies REQ-367
#[test]
fn a_batch_that_succeeds_applies_every_mutation() {
    // The negative control for the test above: if `batch` stopped writing
    // altogether, the byte-identity assertion would pass for the wrong reason.
    let tmp = batch_project();
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let batch = dir.join("batch.yaml");
    std::fs::write(
        &batch,
        "mutations:\n\
         \x20 - action: modify\n    id: REQ-1\n    set_title: RENAMED\n\
         \x20 - action: add\n    type: requirement\n    title: Added by batch\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "batch", batch.to_str().unwrap()])
        .output()
        .expect("batch");
    assert!(
        out.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let reqs = std::fs::read_to_string(dir.join("artifacts/reqs.yaml")).unwrap();
    assert!(reqs.contains("RENAMED"), "modify did not land:\n{reqs}");
    assert!(reqs.contains("Added by batch"), "add did not land:\n{reqs}");
    // Both mutations touched the SAME file — the second must not discard the
    // first, which is what staging threads `base_content` through for.
    assert!(
        reqs.contains("RENAMED") && reqs.contains("Added by batch"),
        "one mutation overwrote the other:\n{reqs}"
    );
}

// rivet: verifies REQ-366
#[test]
fn a_failed_bulk_modify_leaves_the_tree_byte_identical() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    // Two artifacts in DIFFERENT files, so a per-file write loop would have
    // written the first before failing on the second.
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: REQ-A\n    type: requirement\n    title: A\n    status: draft\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/b.yaml"),
        "artifacts:\n  \
         - id: REQ-B\n    type: requirement\n    title: B\n    status: draft\n",
    )
    .unwrap();

    let before = tree_snapshot(dir);
    assert!(
        before.len() > 2,
        "fixture must actually contain files to compare"
    );

    // `priority` is constrained by the dev schema, so this fails validation —
    // but it fails for EVERY target, which is exactly the bulk case.
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "modify",
            "--where",
            "(= status \"draft\")",
            "--field",
            "priority=not-an-allowed-value",
        ])
        .output()
        .expect("modify");
    assert!(
        !out.status.success(),
        "an invalid bulk modify must fail, not succeed quietly"
    );

    let after = tree_snapshot(dir);
    assert_eq!(
        before.len(),
        after.len(),
        "no file may be created or removed by a failed modify"
    );
    for ((pb, cb), (pa, ca)) in before.iter().zip(after.iter()) {
        assert_eq!(pb, pa, "file set changed: {pb} vs {pa}");
        assert_eq!(
            cb, ca,
            "FILE REWRITTEN BY A FAILED MODIFY: {pb}\n\
             the exit code was already correct before this fix; the writes were the defect"
        );
    }
}

// rivet: verifies REQ-366
#[test]
fn bulk_modify_applies_to_every_matching_artifact_when_it_succeeds() {
    // The negative control for the test above: if `modify --where` silently
    // stopped writing altogether, the byte-identity assertion would pass for
    // the wrong reason. This pins that the success path still writes.
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    for entry in std::fs::read_dir(dir.join("artifacts"))
        .expect("artifacts dir")
        .flatten()
    {
        if entry.path().extension().is_some_and(|e| e == "yaml") {
            std::fs::remove_file(entry.path()).expect("remove scaffold");
        }
    }
    // Two files, and two artifacts inside one of them — so this also pins that
    // successive edits to a single file do not discard each other.
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: REQ-A\n    type: requirement\n    title: A\n    status: draft\n  \
         - id: REQ-C\n    type: requirement\n    title: C\n    status: draft\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/b.yaml"),
        "artifacts:\n  \
         - id: REQ-B\n    type: requirement\n    title: B\n    status: draft\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "modify",
            "--where",
            "(= status \"draft\")",
            "--set-release",
            "v9.9.9",
        ])
        .output()
        .expect("modify");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let a = std::fs::read_to_string(dir.join("artifacts/a.yaml")).unwrap();
    let b = std::fs::read_to_string(dir.join("artifacts/b.yaml")).unwrap();
    assert_eq!(
        a.matches("v9.9.9").count(),
        2,
        "BOTH artifacts in one file must be written, not just the last:\n{a}"
    );
    assert_eq!(b.matches("v9.9.9").count(), 1, "{b}");
}

/// A one-requirement dev project at `implemented`, for REQ-381 tests.
fn req381_project() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
            .output()
            .expect("init")
            .status
            .success()
    );
    for entry in std::fs::read_dir(dir.join("artifacts"))
        .expect("artifacts dir")
        .flatten()
    {
        if entry.path().extension().is_some_and(|e| e == "yaml") {
            std::fs::remove_file(entry.path()).expect("remove scaffold");
        }
    }
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        "artifacts:\n  - id: REQ-1\n    type: requirement\n    title: A\n    status: implemented\n",
    )
    .unwrap();
    tmp
}

// rivet: verifies REQ-381
#[test]
fn verified_can_only_be_set_by_rivet_verify() {
    // #952: `modify --set-status verified` and `sql UPDATE ... status='verified'`
    // both wrote `verified` with NO evidence, bypassing the one command that
    // checks it. Asserted on the MESSAGE and on the file's bytes, not only the
    // exit code — an exit code two paths share says nothing about which ran.
    let tmp = req381_project();
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    let reqs = dir.join("artifacts/reqs.yaml");
    let before = std::fs::read(&reqs).unwrap();

    for args in [
        vec!["modify", "REQ-1", "--set-status", "verified"],
        vec![
            "sql",
            "UPDATE artifacts SET status='verified' WHERE id='REQ-1'",
        ],
    ] {
        let mut full = vec!["--project", dirs];
        full.extend(args.iter().copied());
        let out = Command::new(rivet_bin()).args(&full).output().expect("run");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{args:?} must fail");
        assert!(
            err.contains("only `rivet verify REQ-1` checks that evidence exists"),
            "{args:?} must be refused for the evidence reason, got: {err}"
        );
        assert_eq!(
            std::fs::read(&reqs).unwrap(),
            before,
            "{args:?} was refused but the file was still rewritten"
        );
    }

    // `rivet verify` still works — with evidence.
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(
        dir.join("tests/t.rs"),
        "// rivet: verifies REQ-1\n#[test]\nfn t() {}\n",
    )
    .unwrap();
    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "verify", "REQ-1"])
        .output()
        .expect("verify");
    assert!(
        out.status.success(),
        "verify with evidence must succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        std::fs::read_to_string(&reqs)
            .unwrap()
            .contains("status: verified")
    );
}

// rivet: verifies REQ-381
#[test]
fn accepted_stays_settable_because_it_is_a_human_decision() {
    // The refusal is specific to `verified`. `accepted` records a person's
    // decision (with reviewed-by) and must not be caught by it.
    let tmp = req381_project();
    let dirs = tmp.path().to_str().unwrap();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "modify",
            "REQ-1",
            "--set-status",
            "accepted",
        ])
        .output()
        .expect("modify");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// rivet: verifies REQ-381
#[test]
fn qualification_mode_is_an_allowlist_not_a_one_item_denylist() {
    // #952: the gate refused exactly `sync`, while the tool-confidence claim
    // declares five things out of scope and `--help` promises it refuses
    // anything out of scope. It also ran AFTER the early dispatch, so `mcp` —
    // write tools, explicitly not qualified — was never seen by it.
    let tmp = req381_project();
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    let reqs = dir.join("artifacts/reqs.yaml");
    let before = std::fs::read(&reqs).unwrap();

    let refused: &[&[&str]] = &[
        &["modify", "REQ-1", "--set-title", "x"],
        &["sql", "UPDATE artifacts SET title='x' WHERE id='REQ-1'"],
        &["supplier", "pull", "ANCHOR-X-001"],
        &["export", "--format", "html"],
        &["context"],
        &["sync"],
        &["mcp"],
    ];
    for args in refused {
        let mut full = vec!["--qualification-mode", "--project", dirs];
        full.extend(args.iter().copied());
        let out = Command::new(rivet_bin()).args(&full).output().expect("run");
        let err = String::from_utf8_lossy(&out.stderr);
        // Exit 2 is clap rejecting the arguments BEFORE the gate runs — that
        // would make this test pass without exercising anything.
        assert_ne!(
            out.status.code(),
            Some(2),
            "{args:?} failed argument parsing, so the gate was never reached: {err}"
        );
        assert!(
            err.contains("--qualification-mode: refusing"),
            "{args:?} must be refused BY THE GATE, got exit {:?}: {err}",
            out.status.code()
        );
    }
    assert_eq!(
        std::fs::read(&reqs).unwrap(),
        before,
        "a refused command still wrote to the project"
    );

    // In scope, and read-and-print commands, still run.
    let allowed: &[&[&str]] = &[
        &["validate"],
        &["list"],
        &["sql", "SELECT id FROM artifacts"],
        &["context", "--stdout"],
    ];
    for args in allowed {
        let mut full = vec!["--qualification-mode", "--project", dirs];
        full.extend(args.iter().copied());
        let out = Command::new(rivet_bin()).args(&full).output().expect("run");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !err.contains("--qualification-mode: refusing"),
            "{args:?} must be allowed in qualification mode, got: {err}"
        );
    }
}

// rivet: verifies REQ-373
#[test]
fn sql_json_preserves_cell_types_and_null() {
    // `--format json` exists to be consumed by a program, so erasing types in
    // it defeats the format. Before this, every cell crossed
    // `SqlResult.rows: Vec<Vec<String>>` and COUNT(*) arrived as the string
    // "2" — `jq 'map(.n) | add'` failed with "string and number cannot be
    // added" on rivet's own machine-readable output.
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    for entry in std::fs::read_dir(dir.join("artifacts"))
        .expect("artifacts dir")
        .flatten()
    {
        if entry.path().extension().is_some_and(|e| e == "yaml") {
            std::fs::remove_file(entry.path()).expect("remove scaffold artifact");
        }
    }
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        "artifacts:\n  \
         - id: REQ-1\n    type: requirement\n    title: A\n    status: verified\n    release: v1.0.0\n  \
         - id: REQ-2\n    type: requirement\n    title: B\n    status: draft\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "sql",
            "SELECT id, release, COUNT(*) AS n FROM artifacts GROUP BY id, release ORDER BY id",
            "--format",
            "json",
        ])
        .output()
        .expect("rivet sql");
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid JSON");
    let rows = v.as_array().expect("array");
    assert_eq!(rows.len(), 2);

    // A count is a JSON number. `is_number` alone would pass on a string in
    // some parsers, so take the value.
    assert_eq!(
        rows[0]["n"].as_i64(),
        Some(1),
        "COUNT(*) must be a JSON number, not a quoted string:\n{v:#}"
    );
    // Text stays text.
    assert_eq!(rows[0]["id"].as_str(), Some("REQ-1"));
    assert_eq!(rows[0]["release"].as_str(), Some("v1.0.0"));
    // SQL NULL is `null`, distinct from the empty string it used to become.
    // A consumer can now tell "no release" from "release is empty".
    assert!(
        rows[1]["release"].is_null(),
        "a NULL cell must serialize as JSON null, not \"\":\n{v:#}"
    );

    // The text formats are unaffected — stringifying is correct there, and
    // NULL still renders as empty rather than the word "null".
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "sql",
            "SELECT id, release FROM artifacts ORDER BY id",
            "--format",
            "csv",
        ])
        .output()
        .expect("rivet sql csv");
    assert!(out.status.success());
    let csv = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        csv.trim(),
        "id,release\nREQ-1,v1.0.0\nREQ-2,",
        "csv stringifies at the edge and renders NULL as empty"
    );
}

// rivet: verifies REQ-372
#[test]
fn sql_projects_release_so_scope_can_be_grouped() {
    // The query the maintainer actually tried, which failed with
    // `identifier not found: release` because the artifacts table projected
    // every field EXCEPT the one release planning is organised around.
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    for entry in std::fs::read_dir(dir.join("artifacts"))
        .expect("artifacts dir")
        .flatten()
    {
        if entry.path().extension().is_some_and(|e| e == "yaml") {
            std::fs::remove_file(entry.path()).expect("remove scaffold artifact");
        }
    }
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        "artifacts:\n  \
         - id: REQ-1\n    type: requirement\n    title: A\n    status: verified\n    release: v1.0.0\n  \
         - id: REQ-2\n    type: requirement\n    title: B\n    status: verified\n    release: v1.0.0\n  \
         - id: REQ-3\n    type: requirement\n    title: C\n    status: draft\n    release: v2.0.0\n  \
         - id: REQ-4\n    type: requirement\n    title: D\n    status: draft\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "sql",
            "SELECT release, COUNT(*) AS n FROM artifacts GROUP BY release ORDER BY n DESC",
            "--format",
            "json",
        ])
        .output()
        .expect("rivet sql");
    assert!(
        out.status.success(),
        "grouping by release must work, not fail with `identifier not found`. stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rows: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("sql JSON must be valid");
    let rows = rows.as_array().expect("array of rows");
    // Exact counts, not merely "the column resolves": a projection that
    // emitted release as a constant would still parse and still group.
    let mut got: Vec<(String, i64)> = rows
        .iter()
        .map(|r| {
            (
                r["release"].as_str().unwrap_or("").to_string(),
                // REQ-373: a JSON number, not the string "2". This
                // assertion is why REQ-373 could not be quietly skipped —
                // it named the requirement while the defect was still live.
                r["n"]
                    .as_i64()
                    .expect("COUNT(*) is a JSON number (REQ-373)"),
            )
        })
        .collect();
    got.sort();
    assert_eq!(
        got,
        vec![
            ("".to_string(), 1),
            ("v1.0.0".to_string(), 2),
            ("v2.0.0".to_string(), 1),
        ],
        "two artifacts in v1.0.0, one in v2.0.0, one carrying no release at all"
    );

    // The column must also be selectable per-row and JOINable, which is the
    // point of putting it in the table rather than only in `release list`.
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "sql",
            "SELECT id FROM artifacts WHERE release = 'v1.0.0' AND status = 'verified' ORDER BY id",
            "--format",
            "json",
        ])
        .output()
        .expect("rivet sql");
    assert!(out.status.success());
    let rows: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid JSON");
    let ids: Vec<&str> = rows
        .as_array()
        .expect("array")
        .iter()
        .map(|r| r["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, vec!["REQ-1", "REQ-2"], "release filters per row");
}

/// A throwaway dev project with one implemented requirement carrying sibling
/// fields, for SQL write tests (REQ-230).
fn sql_write_project() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("init");
    assert!(
        init.status.success(),
        "init must succeed: {}",
        String::from_utf8_lossy(&init.stderr)
    );
    std::fs::write(
        dir.join("artifacts").join("requirements.yaml"),
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    \
         title: A requirement\n    status: implemented\n    \
         fields:\n      priority: must\n      category: functional\n",
    )
    .expect("write fixture");
    tmp
}

/// `rivet sql` UPDATE changes status and preserves sibling fields (REQ-230) —
/// the round-trip-fidelity guard against the `render_artifact_yaml` allowlist.
// rivet: verifies REQ-230
#[test]
fn sql_write_updates_status_and_preserves_siblings() {
    // REQ-381: this used `verified` as its example status, which made it an
    // accidental test OF the bypass — a SQL write setting `verified` with no
    // evidence. The property under test here is sibling preservation (REQ-230),
    // which does not depend on the status chosen, so `approved` keeps it intact.
    // The refusal of `verified` is covered by
    // `verified_can_only_be_set_by_rivet_verify`.
    let tmp = sql_write_project();
    let dir = tmp.path();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "sql",
            "UPDATE artifacts SET status='approved' WHERE id='REQ-001'",
        ])
        .output()
        .expect("sql write");
    assert!(
        out.status.success(),
        "write must succeed. stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let content = std::fs::read_to_string(dir.join("artifacts").join("requirements.yaml")).unwrap();
    assert!(content.contains("status: approved"), "status updated");
    assert!(
        content.contains("priority: must") && content.contains("category: functional"),
        "sibling fields must survive the SQL UPDATE (allowlist-drop guard):\n{content}"
    );
}

/// `rivet sql` rejects an invalid status and leaves the file unchanged (REQ-230).
// rivet: verifies REQ-230
#[test]
fn sql_write_rejects_invalid_value_atomically() {
    let tmp = sql_write_project();
    let dir = tmp.path();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "sql",
            "UPDATE artifacts SET status='not-a-status' WHERE id='REQ-001'",
        ])
        .output()
        .expect("sql write");
    assert!(!out.status.success(), "an off-enum status must be rejected");
    let content = std::fs::read_to_string(dir.join("artifacts").join("requirements.yaml")).unwrap();
    assert!(
        content.contains("status: implemented"),
        "file must be unchanged on rejection:\n{content}"
    );
}

/// `rivet list --format json` artifacts have expected fields.
#[test]
fn list_json_artifact_fields() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "list",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet list --format json");

    assert!(output.status.success());

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");

    let artifacts = parsed
        .get("artifacts")
        .and_then(|v| v.as_array())
        .expect("artifacts array");
    assert!(!artifacts.is_empty(), "must have at least one artifact");

    // Every artifact should have id, type, title
    for artifact in artifacts {
        assert!(
            artifact.get("id").and_then(|v| v.as_str()).is_some(),
            "artifact must have 'id'"
        );
        assert!(
            artifact.get("type").and_then(|v| v.as_str()).is_some(),
            "artifact must have 'type'"
        );
        assert!(
            artifact.get("title").and_then(|v| v.as_str()).is_some(),
            "artifact must have 'title'"
        );
    }
}

/// REQ-211 / #506: `rivet list --format json` is summary-only (no
/// description/tags/fields); `--full` adds them in bulk, matching the
/// `get <ID> --format json` shape. Verify the presence/absence split and
/// that `--full`'s `fields` equals `get`'s `fields` for the same id.
// rivet: verifies REQ-211
#[test]
fn list_json_full_includes_rich_fields() {
    let root = project_root();
    let root_str = root.to_str().unwrap();
    let run = |args: &[&str]| {
        let mut full_args = vec!["--project", root_str];
        full_args.extend_from_slice(args);
        let out = Command::new(rivet_bin())
            .args(&full_args)
            .output()
            .expect("execute rivet");
        assert!(
            out.status.success(),
            "rivet {:?} must exit 0. stderr: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&out.stdout).expect("valid JSON")
    };

    // Plain list: summary-only — no rich keys.
    let plain = run(&["list", "--format", "json"]);
    let plain_first = plain["artifacts"]
        .as_array()
        .and_then(|a| a.first())
        .expect("at least one artifact");
    assert!(
        plain_first.get("description").is_none()
            && plain_first.get("tags").is_none()
            && plain_first.get("fields").is_none(),
        "plain `list --format json` must NOT carry description/tags/fields"
    );

    // --full: every artifact carries description (string), tags (array),
    // fields (object).
    let full = run(&["list", "--format", "json", "--full"]);
    let full_arts = full["artifacts"].as_array().expect("artifacts array");
    assert!(!full_arts.is_empty());
    for a in full_arts {
        assert!(
            a.get("description").map(|v| v.is_string()).unwrap_or(false),
            "--full artifact {} must have a string 'description'",
            a.get("id").and_then(|v| v.as_str()).unwrap_or("?")
        );
        assert!(
            a.get("tags").map(|v| v.is_array()).unwrap_or(false),
            "--full artifact must have an array 'tags'"
        );
        assert!(
            a.get("fields").map(|v| v.is_object()).unwrap_or(false),
            "--full artifact must have an object 'fields'"
        );
    }

    // --full's `fields` for a known id must equal `get`'s `fields`.
    let id = full_arts[0]["id"].as_str().expect("id");
    let got = run(&["get", id, "--format", "json"]);
    assert_eq!(
        full_arts[0].get("fields"),
        got.get("fields"),
        "list --full fields must equal get fields for {id}"
    );
}

// ── rivet init then validate roundtrip ──────────────────────────────────

/// Initialize a project, then validate it — the sample artifacts should pass.
#[test]
fn init_then_validate_roundtrip() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    // Init
    let init_out = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("failed to execute rivet init");
    assert!(init_out.status.success(), "init must succeed");

    // Validate the newly initialized project
    let validate_out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "validate",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet validate");

    let stdout = String::from_utf8_lossy(&validate_out.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("validate JSON must be valid");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("validate"),
    );
    // Sample artifacts should have at most warnings, no errors
    let errors = parsed.get("errors").and_then(|v| v.as_u64()).unwrap_or(999);
    assert_eq!(
        errors, 0,
        "freshly-initialized project should have 0 validation errors, got {errors}"
    );
}

// ── rivet export --format html ──────────────────────────────────────────

/// `rivet export --format html` generates a static site in the output directory.
/// Verifies that index.html, artifacts/index.html, and at least one
/// artifacts/{id}.html exist and contain meaningful content.
#[test]
fn export_html_generates_static_site() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let out_dir = tmp.path().join("site");

    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "export",
            "--format",
            "html",
            "--output",
            out_dir.to_str().unwrap(),
        ])
        .output()
        .expect("failed to execute rivet export --format html");

    assert!(
        output.status.success(),
        "rivet export --format html must exit 0. stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );

    // index.html must exist and contain artifact count
    let index_path = out_dir.join("index.html");
    assert!(
        index_path.exists(),
        "index.html must exist at {}",
        index_path.display()
    );
    let index_html = std::fs::read_to_string(&index_path).expect("read index.html");
    assert!(
        index_html.contains("<!DOCTYPE html>"),
        "index.html must be a full HTML document"
    );
    // The stats page mentions total artifacts
    assert!(
        index_html.contains("artifact") || index_html.contains("Artifact"),
        "index.html must mention artifacts"
    );

    // artifacts/index.html must exist
    let artifacts_index = out_dir.join("artifacts").join("index.html");
    assert!(artifacts_index.exists(), "artifacts/index.html must exist");
    let artifacts_html =
        std::fs::read_to_string(&artifacts_index).expect("read artifacts/index.html");
    assert!(
        artifacts_html.contains("<!DOCTYPE html>"),
        "artifacts/index.html must be a full HTML document"
    );

    // At least one artifacts/{id}.html must exist
    let artifacts_dir = out_dir.join("artifacts");
    let has_detail_page = std::fs::read_dir(&artifacts_dir)
        .expect("read artifacts dir")
        .filter_map(|e| e.ok())
        .any(|e| {
            let name = e.file_name();
            let name_str = name.to_string_lossy();
            name_str.ends_with(".html") && name_str != "index.html"
        });
    assert!(
        has_detail_page,
        "at least one artifacts/{{id}}.html must be generated"
    );

    // validate/index.html must exist
    let validate_path = out_dir.join("validate").join("index.html");
    assert!(validate_path.exists(), "validate/index.html must exist");
}

// ── rivet embed ────────────────────────────────────────────────────────

/// `rivet embed "stats:types"` prints a stats table with type counts.
#[test]
fn embed_stats_types() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "embed",
            "stats:types",
        ])
        .output()
        .expect("failed to execute rivet embed stats:types");

    assert!(
        output.status.success(),
        "rivet embed stats:types must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Type") && stdout.contains("Count"),
        "should contain a stats table header. Got: {stdout}"
    );
}

/// `rivet embed "coverage"` prints coverage data or a no-rules message.
#[test]
fn embed_coverage() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "embed",
            "coverage",
        ])
        .output()
        .expect("failed to execute rivet embed coverage");

    assert!(
        output.status.success(),
        "rivet embed coverage must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Rule") || stdout.contains("No coverage"),
        "should contain coverage output. Got: {stdout}"
    );
}

// ── rivet snapshot ─────────────────────────────────────────────────────

/// `rivet snapshot capture` writes a JSON snapshot file.
#[test]
fn snapshot_capture_writes_file() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let out_file = tmp.path().join("test-snap.json");

    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "snapshot",
            "capture",
            "--output",
            out_file.to_str().unwrap(),
        ])
        .output()
        .expect("failed to execute rivet snapshot capture");

    assert!(
        output.status.success(),
        "rivet snapshot capture must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    assert!(out_file.exists(), "snapshot file must be created");
    let content = std::fs::read_to_string(&out_file).expect("read snapshot");
    let parsed: serde_json::Value =
        serde_json::from_str(&content).expect("snapshot must be valid JSON");
    assert!(
        parsed.get("schema_version").is_some(),
        "must have schema_version"
    );
    assert!(parsed.get("stats").is_some(), "must have stats");
    assert!(parsed.get("coverage").is_some(), "must have coverage");
    assert!(parsed.get("diagnostics").is_some(), "must have diagnostics");
}

/// `rivet snapshot list` runs without error.
#[test]
fn snapshot_list_runs() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "snapshot",
            "list",
        ])
        .output()
        .expect("failed to execute rivet snapshot list");

    assert!(
        output.status.success(),
        "rivet snapshot list must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// `rivet embed "nonexistent"` reports an unknown embed error.
#[test]
fn embed_unknown_returns_error() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "embed",
            "nonexistent",
        ])
        .output()
        .expect("failed to execute rivet embed nonexistent");

    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let combined = format!("{stdout}{stderr}");
    assert!(
        combined.contains("Unknown embed") || combined.contains("unknown"),
        "unknown embed should produce an error message. Got: {combined}"
    );
}

/// `rivet embed "diagnostics"` prints diagnostics or a no-data message.
#[test]
fn embed_diagnostics() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "embed",
            "diagnostics",
        ])
        .output()
        .expect("failed to execute rivet embed diagnostics");

    assert!(
        output.status.success(),
        "rivet embed diagnostics must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Severity") || stdout.contains("No diagnostics"),
        "should contain diagnostics output. Got: {stdout}"
    );
}

/// `rivet embed "matrix"` prints matrix data or a no-rules message.
#[test]
fn embed_matrix() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "embed",
            "matrix",
        ])
        .output()
        .expect("failed to execute rivet embed matrix");

    assert!(
        output.status.success(),
        "rivet embed matrix must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("covered") || stdout.contains("No traceability"),
        "should contain matrix output. Got: {stdout}"
    );
}

// ── rivet get ──────────────────────────────────────────────────────────

/// `rivet get REQ-001` succeeds and shows the artifact in text format.
#[test]
fn get_text_shows_artifact() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "get",
            "REQ-001",
        ])
        .output()
        .expect("failed to execute rivet get REQ-001");

    assert!(
        output.status.success(),
        "rivet get REQ-001 must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("REQ-001"),
        "output must contain artifact ID. Got:\n{stdout}"
    );
    assert!(
        stdout.contains("requirement"),
        "output must contain artifact type. Got:\n{stdout}"
    );
    assert!(
        stdout.contains("Text-file-first"),
        "output must contain artifact title. Got:\n{stdout}"
    );
}

/// `rivet get` must render EVERY first-class field the artifact carries.
///
/// The text branch is a hand-rolled allowlist — the same shape as
/// `mutate::render_artifact_yaml`, where any field not explicitly emitted is
/// silently dropped. It rendered id, type, title, status, description, tags,
/// fields and links, and omitted `release` and `provenance`, both of which are
/// first-class `Artifact` struct fields.
///
/// This is not cosmetic. REQ-348's own record names it as the reason an earlier
/// investigation could not be completed: *"the comparison could not be
/// completed because `rivet get` does not render provenance at all"*. The
/// inspector could not show the field the work needed, so the question was left
/// open rather than answered. And `release:` is the release-planning dimension
/// readiness is queried on — an artifact that is scoped looks unscoped here.
///
/// Picks an artifact that carries both, rather than asserting on a literal, so
/// the test cannot pass against a fixture that happens to have neither.
/// rivet: verifies REQ-355
#[test]
fn get_text_renders_release_and_provenance() {
    let list = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "get",
            "REQ-348",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet get --format json");
    assert!(list.status.success(), "rivet get --format json must exit 0");
    let json: serde_json::Value =
        serde_json::from_slice(&list.stdout).expect("get --format json must be valid JSON");
    let release = json
        .get("release")
        .and_then(|v| v.as_str())
        .expect("fixture REQ-348 must carry a release, or this test is vacuous");

    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "get",
            "REQ-348",
        ])
        .output()
        .expect("failed to execute rivet get REQ-348");
    assert!(output.status.success(), "rivet get REQ-348 must exit 0");
    let stdout = String::from_utf8_lossy(&output.stdout);

    assert!(
        stdout.contains("Release:"),
        "`rivet get` must label the release scope. Got:\n{stdout}"
    );
    assert!(
        stdout.contains(release),
        "`rivet get` must render the release VALUE ({release}), not just a label. Got:\n{stdout}"
    );
    assert!(
        stdout.contains("Provenance:"),
        "`rivet get` must label provenance. Got:\n{stdout}"
    );
    assert!(
        stdout.contains("ai-assisted"),
        "`rivet get` must render the provenance VALUE, not just a label. Got:\n{stdout}"
    );
}

/// `rivet get REQ-001 --format json` produces valid JSON with id, type, title.
#[test]
fn get_json_produces_valid_output() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "get",
            "REQ-001",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet get REQ-001 --format json");

    assert!(
        output.status.success(),
        "rivet get REQ-001 --format json must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("get JSON must be valid");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("get"),
        "JSON envelope must have command 'get'"
    );
    assert_eq!(
        parsed.get("id").and_then(|v| v.as_str()),
        Some("REQ-001"),
        "JSON must contain correct id"
    );
    assert_eq!(
        parsed.get("type").and_then(|v| v.as_str()),
        Some("requirement"),
        "JSON must contain correct type"
    );
    assert!(
        parsed.get("title").and_then(|v| v.as_str()).is_some(),
        "JSON must contain title"
    );
}

/// issue #358: `rivet get <ID> --format json` exposes INCOMING links
/// (what links to the artifact), not just outbound `links`. REQ-004 is
/// heavily traced-to in rivet's own repo, so it must have incoming links.
#[test]
fn get_json_includes_incoming_links() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "get",
            "REQ-004",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet get REQ-004 --format json");
    assert!(output.status.success(), "rivet get must exit 0");

    let parsed: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).expect("valid JSON");
    let incoming = parsed
        .get("incoming_links")
        .and_then(|v| v.as_array())
        .expect("get JSON must expose an 'incoming_links' array");
    assert!(
        !incoming.is_empty(),
        "REQ-004 is widely traced-to; incoming_links must be non-empty"
    );
    let first = &incoming[0];
    assert!(
        first.get("type").and_then(|v| v.as_str()).is_some(),
        "each incoming link has the source's forward 'type'"
    );
    assert!(
        first.get("source").and_then(|v| v.as_str()).is_some(),
        "each incoming link names its 'source' artifact"
    );
}

/// `rivet get NONEXISTENT` returns non-zero exit code and prints an error.
#[test]
fn get_nonexistent_returns_error() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "get",
            "NONEXISTENT",
        ])
        .output()
        .expect("failed to execute rivet get NONEXISTENT");

    assert!(
        !output.status.success(),
        "rivet get NONEXISTENT must exit non-zero"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("not found"),
        "stderr must mention 'not found'. Got:\n{stderr}"
    );
}

/// issue #357: `rivet validate --min-severity error` only DISPLAYS
/// error-level diagnostics (filtering the low-signal warning/info noise),
/// while leaving counts/exit untouched. rivet's own repo has 0 errors, so
/// the filtered output must contain no `WARN:`/`INFO:` lines and must note
/// what it suppressed.
// rivet: partially-verifies REQ-137
#[test]
fn validate_min_severity_filters_display() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "validate",
            "--min-severity",
            "error",
        ])
        .output()
        .expect("failed to execute rivet validate --min-severity error");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("WARN:") && !stdout.contains("INFO:"),
        "--min-severity error must suppress WARN/INFO lines. Got:\n{stdout}"
    );
    assert!(
        stdout.contains("at or above 'error'"),
        "must note that lower-severity diagnostics were suppressed. Got:\n{stdout}"
    );
}

/// REQ-125 (#349/#350/#358): `rivet validate --explain <ID>` explains a
/// single artifact — its applicable traceability rules (satisfied or missing,
/// and via which link) plus its links. REQ-001 is widely satisfied in rivet's
/// own repo, so its rule must read "satisfied".
// rivet: partially-verifies REQ-125
#[test]
fn validate_explain_shows_rule_status() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "validate",
            "--explain",
            "REQ-001",
        ])
        .output()
        .expect("failed to execute rivet validate --explain REQ-001");
    assert!(output.status.success(), "explain must exit 0");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Traceability rules for type 'requirement'"),
        "must list applicable traceability rules. Got:\n{stdout}"
    );
    assert!(
        stdout.contains("satisfied"),
        "REQ-001 is satisfied; the rule status must say so. Got:\n{stdout}"
    );
    assert!(
        stdout.contains("Incoming links:"),
        "explain must show incoming links. Got:\n{stdout}"
    );
}

/// REQ-128: `rivet list --orphans` lists only artifacts disconnected from
/// the graph. Its count must be a subset of the full list.
#[test]
fn list_orphans_is_subset() {
    let root = project_root();
    let root_str = root.to_str().unwrap();
    let run = |orphans: bool| {
        let mut args = vec!["--project", root_str, "list", "--format", "json"];
        if orphans {
            args.push("--orphans");
        }
        let out = Command::new(rivet_bin())
            .args(&args)
            .output()
            .expect("rivet list failed");
        assert!(out.status.success(), "list must exit 0");
        let v: serde_json::Value =
            serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).expect("valid JSON");
        v["count"].as_u64().expect("count field")
    };
    let all = run(false);
    let orphans = run(true);
    assert!(
        orphans <= all,
        "orphans ({orphans}) must be a subset of all artifacts ({all})"
    );
}

/// REQ-128: `rivet list --rank-by-backlinks` orders by inbound-link count
/// (descending) and emits an `inbound_links` field on each artifact.
// rivet: partially-verifies REQ-128
#[test]
fn list_rank_by_backlinks_orders_descending() {
    let root = project_root();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            root.to_str().unwrap(),
            "list",
            "--rank-by-backlinks",
            "--type",
            "requirement",
            "--format",
            "json",
        ])
        .output()
        .expect("rivet list --rank-by-backlinks failed");
    assert!(out.status.success(), "list must exit 0");
    let v: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).expect("valid JSON");
    let arts = v["artifacts"].as_array().expect("artifacts array");
    assert!(arts.len() > 1, "need several requirements to rank");

    // Every entry carries the inbound count, and the sequence is
    // non-increasing (most depended-upon first).
    let mut prev: Option<u64> = None;
    for a in arts {
        let n = a["inbound_links"]
            .as_u64()
            .expect("each artifact must carry inbound_links under --rank-by-backlinks");
        if let Some(p) = prev {
            assert!(
                n <= p,
                "ranking must be descending by inbound count: saw {n} after {p}"
            );
        }
        prev = Some(n);
    }
    // The most depended-upon requirement should have a non-trivial fan-in
    // on the dogfood corpus (sanity that counts are real, not all zero).
    assert!(
        arts[0]["inbound_links"].as_u64().unwrap() > 0,
        "top-ranked artifact must have inbound links"
    );
}

/// `rivet get REQ-001 --format yaml` produces YAML output.
#[test]
fn get_yaml_produces_valid_output() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "get",
            "REQ-001",
            "--format",
            "yaml",
        ])
        .output()
        .expect("failed to execute rivet get REQ-001 --format yaml");

    assert!(
        output.status.success(),
        "rivet get REQ-001 --format yaml must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("REQ-001"),
        "YAML output must contain artifact ID. Got:\n{stdout}"
    );
    assert!(
        stdout.contains("requirement"),
        "YAML output must contain artifact type. Got:\n{stdout}"
    );
}

// ── rivet coverage ─────────────────────────────────────────────────────

/// `rivet coverage` text output renders each failing (non-100%) rule with
/// its `required-link` + `target-types` immediately under the row, so a
/// user chasing a red row can see how to satisfy it without opening the
/// schema. The remediation line repeats the rule name so a plain
/// `rivet coverage 2>&1 | grep <rule>` returns both the tally and the
/// link definition (#895).
#[test]
fn coverage_text_prints_required_link_for_failing_rules() {
    let output = Command::new(rivet_bin())
        .args(["--project", project_root().to_str().unwrap(), "coverage"])
        .output()
        .expect("failed to execute rivet coverage");

    assert!(
        output.status.success(),
        "rivet coverage must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);

    // Find at least one failing (non-100%) rule row and confirm a
    // remediation line follows it. Skip empty-scope rules (`n/a`) — the
    // AC exempts those.
    let lines: Vec<&str> = stdout.lines().collect();
    let mut found_failing_row_with_hint = false;
    for i in 0..lines.len() {
        let row = lines[i];
        // A rule row starts with two spaces, then the rule name column.
        // It's a "failing" row when it contains a percentage line ending
        // in `%` that is neither `100.0%` nor `n/a`. The remediation
        // line starts with four spaces followed by the rule name.
        if !row.starts_with("  ") || row.starts_with("    ") {
            continue;
        }
        if !row.contains('%') || row.contains("100.0%") || row.contains("n/a") {
            continue;
        }
        let rule_name_col = row.split_whitespace().next().unwrap_or("");
        if rule_name_col.is_empty() {
            continue;
        }
        // Look for a follow-up line of the shape `    <rule-name> needs:`.
        if let Some(next) = lines.get(i + 1) {
            if next.starts_with("    ") && next.contains(rule_name_col) && next.contains("needs:") {
                found_failing_row_with_hint = true;
                break;
            }
        }
    }
    assert!(
        found_failing_row_with_hint,
        "no failing rule row was followed by a `<rule> needs: …` \
         remediation line. Coverage output was:\n{stdout}"
    );

    // Regression pin: grepping on the rule name must return the
    // remediation info (either on the same line or a directly-adjacent
    // one that also carries the rule name).
    let requirement_coverage_lines: Vec<&str> = stdout
        .lines()
        .filter(|l| l.contains("requirement-coverage"))
        .collect();
    if requirement_coverage_lines
        .iter()
        .any(|l| l.contains('%') && !l.contains("100.0%") && !l.contains("n/a"))
    {
        assert!(
            requirement_coverage_lines
                .iter()
                .any(|l| l.contains("needs:")),
            "a failing `requirement-coverage` row is present but no adjacent \
             `needs:` remediation line was found in the grep view: \n{}",
            requirement_coverage_lines.join("\n")
        );
    }
}

/// `rivet coverage --format json` produces valid JSON with overall and rules.
// rivet: verifies REQ-111
#[test]
fn coverage_json() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "coverage",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet coverage --format json");

    assert!(
        output.status.success(),
        "rivet coverage --format json must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("coverage JSON must be valid");

    assert!(
        parsed.get("overall").is_some(),
        "coverage JSON must contain 'overall'"
    );
    assert!(
        parsed.get("rules").and_then(|v| v.as_array()).is_some(),
        "coverage JSON must contain 'rules' array"
    );

    // REQ-111: the overall aggregate sums per-rule denominators (an artifact in
    // N rules counts N times), a different cardinality from `stats` JSON's
    // distinct-artifact `total`. It must be exposed under disambiguated
    // `checks_*` keys and must NOT reuse the bare `total`/`covered` names that
    // would collide semantically with the stats command.
    let overall = &parsed["overall"];
    assert!(
        overall
            .get("checks_total")
            .and_then(|v| v.as_u64())
            .is_some(),
        "coverage overall must expose 'checks_total'"
    );
    assert!(
        overall
            .get("checks_covered")
            .and_then(|v| v.as_u64())
            .is_some(),
        "coverage overall must expose 'checks_covered'"
    );
    assert!(
        overall.get("total").is_none(),
        "coverage overall must NOT use the ambiguous key 'total' (REQ-111)"
    );
    assert!(
        overall.get("covered").is_none(),
        "coverage overall must NOT use the ambiguous key 'covered' (REQ-111)"
    );
}

// ── rivet matrix ───────────────────────────────────────────────────────

/// `rivet matrix --format json` produces valid JSON with matrix data.
#[test]
fn matrix_json() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "matrix",
            "--from",
            "requirement",
            "--to",
            "feature",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet matrix --format json");

    assert!(
        output.status.success(),
        "rivet matrix --format json must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("matrix JSON must be valid");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("matrix"),
    );
    assert!(
        parsed.get("rows").and_then(|v| v.as_array()).is_some(),
        "matrix JSON must contain 'rows' array"
    );
    assert!(
        parsed.get("source_type").and_then(|v| v.as_str()).is_some(),
        "matrix JSON must contain 'source_type'"
    );
    assert!(
        parsed.get("target_type").and_then(|v| v.as_str()).is_some(),
        "matrix JSON must contain 'target_type'"
    );
}

/// An all-empty matrix must not silently read as "no traceability": when the
/// chosen direction yields zero links but the opposite direction would, the
/// command emits an actionable `--direction` hint on stderr. A matrix that
/// does have links emits no such hint.
// rivet: verifies REQ-152
#[test]
fn matrix_empty_emits_direction_hint() {
    let root = project_root();
    let run = |args: &[&str]| {
        let mut a = vec!["--project", root.to_str().unwrap(), "matrix"];
        a.extend_from_slice(args);
        Command::new(rivet_bin())
            .args(&a)
            .output()
            .expect("rivet matrix")
    };

    // design-decision --satisfies--> requirement is a FORWARD link, so the
    // EXPLICIT `--direction backward` yields an empty matrix and must emit the
    // hint. (Omitting --direction now infers forward — REQ-166 / #402 — so the
    // explicit flag is required to exercise the empty-matrix hint path.)
    let empty = run(&[
        "--from",
        "design-decision",
        "--to",
        "requirement",
        "--link",
        "satisfies",
        "--direction",
        "backward",
    ]);
    assert!(empty.status.success());
    let err = String::from_utf8_lossy(&empty.stderr);
    assert!(
        err.contains("--direction forward") && err.contains("runs the other way"),
        "all-empty matrix must hint at the correct direction; stderr: {err}"
    );

    // The correct direction has links and must NOT emit the hint.
    let ok = run(&[
        "--from",
        "design-decision",
        "--to",
        "requirement",
        "--link",
        "satisfies",
        "--direction",
        "forward",
    ]);
    assert!(ok.status.success());
    let ok_err = String::from_utf8_lossy(&ok.stderr);
    assert!(
        !ok_err.contains("runs the other way"),
        "a matrix with links must not emit the empty-direction hint; stderr: {ok_err}"
    );
}

/// REQ-166 / #402: with `--direction` omitted, `rivet matrix` infers the
/// direction + link type that actually connect from -> to. `design-decision`
/// satisfies `requirement` (a forward link), so `--from design-decision --to
/// requirement` (no flag) must produce a NON-empty matrix via `satisfies` —
/// not the old empty `backward` default. Explicit `--direction` is unchanged.
// rivet: verifies REQ-166
#[test]
fn matrix_infers_direction_when_omitted() {
    let root = project_root();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            root.to_str().unwrap(),
            "matrix",
            "--from",
            "design-decision",
            "--to",
            "requirement",
            "--format",
            "json",
        ])
        .output()
        .expect("rivet matrix");
    assert!(out.status.success());
    let v: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).expect("matrix JSON");
    assert_eq!(
        v["link_type"], "satisfies",
        "should infer the satisfies link"
    );
    assert!(
        v["covered"].as_u64().unwrap_or(0) > 0,
        "inferred matrix must be non-empty; got {v}"
    );

    // Explicit --direction backward stays the old (empty) behavior — proving
    // inference only changes the omitted path.
    let backward = Command::new(rivet_bin())
        .args([
            "--project",
            root.to_str().unwrap(),
            "matrix",
            "--from",
            "design-decision",
            "--to",
            "requirement",
            "--direction",
            "backward",
            "--format",
            "json",
        ])
        .output()
        .expect("rivet matrix");
    let vb: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&backward.stdout)).expect("matrix JSON");
    assert_eq!(
        vb["covered"].as_u64().unwrap_or(99),
        0,
        "explicit backward must be unchanged (empty)"
    );
}

// ── rivet next-id ──────────────────────────────────────────────────────

/// `rivet next-id --type requirement --format json` produces valid JSON.
#[test]
fn next_id_json() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "next-id",
            "--type",
            "requirement",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet next-id --format json");

    assert!(
        output.status.success(),
        "rivet next-id --format json must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("next-id JSON must be valid");

    assert!(
        parsed.get("next_id").and_then(|v| v.as_str()).is_some(),
        "next-id JSON must contain 'next_id'"
    );
    assert!(
        parsed.get("prefix").and_then(|v| v.as_str()).is_some(),
        "next-id JSON must contain 'prefix'"
    );
}

/// `rivet next-id <type>` positional shorthand equals `--type <type>`, and a
/// bare prefix positional works too (#447 / REQ-179).
// rivet: verifies REQ-179
#[test]
fn next_id_positional_shorthand() {
    let run = |args: &[&str]| -> String {
        let out = Command::new(rivet_bin())
            .args(["--project", project_root().to_str().unwrap()])
            .args(args)
            .output()
            .expect("run rivet next-id");
        assert!(
            out.status.success(),
            "rivet {args:?} must exit 0. stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    // Positional type == --type.
    assert_eq!(
        run(&["next-id", "requirement"]),
        run(&["next-id", "--type", "requirement"])
    );
    // A bare prefix positional resolves to that prefix's next id.
    assert!(run(&["next-id", "FEAT"]).starts_with("FEAT-"));
    // No argument is a clear error (not a panic / silent success).
    let out = Command::new(rivet_bin())
        .args(["--project", project_root().to_str().unwrap(), "next-id"])
        .output()
        .expect("run rivet next-id with no arg");
    assert!(
        !out.status.success(),
        "next-id with no type/prefix must fail"
    );
}

// ── rivet schema subcommands ───────────────────────────────────────────

/// `rivet schema show requirement --format json` produces valid JSON.
#[test]
fn schema_show_json() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "schema",
            "show",
            "requirement",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet schema show --format json");

    assert!(
        output.status.success(),
        "rivet schema show --format json must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("schema show JSON must be valid");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("schema-show"),
    );
    assert!(
        parsed.get("artifact_type").is_some(),
        "schema show JSON must contain 'artifact_type'"
    );
}

/// `rivet schema links --format json` produces valid JSON with link_types.
#[test]
fn schema_links_json() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "schema",
            "links",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet schema links --format json");

    assert!(
        output.status.success(),
        "rivet schema links --format json must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("schema links JSON must be valid");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("schema-links"),
    );
    assert!(
        parsed
            .get("link_types")
            .and_then(|v| v.as_array())
            .is_some(),
        "schema links JSON must contain 'link_types' array"
    );
    assert!(
        parsed.get("count").and_then(|v| v.as_u64()).unwrap_or(0) > 0,
        "schema links must report at least one link type"
    );
}

/// `rivet schema rules --format json` produces valid JSON with rules.
#[test]
fn schema_rules_json() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "schema",
            "rules",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet schema rules --format json");

    assert!(
        output.status.success(),
        "rivet schema rules --format json must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("schema rules JSON must be valid");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("schema-rules"),
    );
    assert!(
        parsed.get("rules").and_then(|v| v.as_array()).is_some(),
        "schema rules JSON must contain 'rules' array"
    );
    assert!(
        parsed.get("count").and_then(|v| v.as_u64()).unwrap_or(0) > 0,
        "schema rules must report at least one rule"
    );
}

/// `rivet schema info stpa --format json` produces valid JSON with schema metadata.
#[test]
fn schema_info_json() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "schema",
            "info",
            "stpa",
            "--format",
            "json",
        ])
        .output()
        .expect("failed to execute rivet schema info --format json");

    assert!(
        output.status.success(),
        "rivet schema info --format json must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("schema info JSON must be valid");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("schema-info"),
    );
    assert_eq!(
        parsed.get("name").and_then(|v| v.as_str()),
        Some("stpa"),
        "schema info must report correct schema name"
    );
    assert!(
        parsed.get("version").is_some(),
        "schema info JSON must contain 'version'"
    );
    assert!(
        parsed.get("artifact_type_count").is_some(),
        "schema info JSON must contain 'artifact_type_count'"
    );
}

/// `rivet schema info <name>` (text) reports whether the schema resolved from
/// an on-disk file (pinned in the project) or the embedded copy (compiled into
/// the binary, changes on upgrade). #431 / REQ-176.
// rivet: verifies REQ-176
#[test]
fn schema_info_reports_source() {
    // Embedded: an empty schemas dir → `common` falls back to the compiled-in
    // copy, and the source line must say so.
    let empty = tempfile::tempdir().unwrap();
    let out = Command::new(rivet_bin())
        .args([
            "--schemas",
            empty.path().to_str().unwrap(),
            "schema",
            "info",
            "common",
        ])
        .output()
        .expect("run schema info (embedded)");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("Source: embedded"),
        "expected embedded source, got:\n{text}"
    );

    // On-disk: a schemas dir holding common.yaml → reported as on-disk (pinned).
    let ondisk = tempfile::tempdir().unwrap();
    std::fs::copy(
        project_root().join("schemas").join("common.yaml"),
        ondisk.path().join("common.yaml"),
    )
    .expect("copy common.yaml");
    let out2 = Command::new(rivet_bin())
        .args([
            "--schemas",
            ondisk.path().to_str().unwrap(),
            "schema",
            "info",
            "common",
        ])
        .output()
        .expect("run schema info (on-disk)");
    assert!(
        out2.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out2.stderr)
    );
    let text2 = String::from_utf8_lossy(&out2.stdout);
    assert!(
        text2.contains("Source: on-disk"),
        "expected on-disk source, got:\n{text2}"
    );
}

/// `rivet schema sources` reports each active schema's resolution (on-disk /
/// embedded / missing) and — crucially — succeeds even when a schema can't be
/// loaded, since diagnosing that is the point. #431 / REQ-177.
// rivet: verifies REQ-177
#[test]
fn schema_sources_reports_resolution() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("rivet.yaml"),
        "project:\n  name: t\n  schemas: [common, made-up]\n",
    )
    .unwrap();
    // An existing-but-empty schemas dir → nothing vendored, so `common` falls
    // back to embedded and `made-up` is missing.
    let empty = tempfile::tempdir().unwrap();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.path().to_str().unwrap(),
            "--schemas",
            empty.path().to_str().unwrap(),
            "schema",
            "sources",
            "--format",
            "json",
        ])
        .output()
        .expect("run schema sources");
    assert!(
        out.status.success(),
        "schema sources must succeed despite a missing schema. stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).expect("valid JSON");
    assert_eq!(
        v.get("command").and_then(|c| c.as_str()),
        Some("schema-sources")
    );
    let schemas = v
        .get("schemas")
        .and_then(|s| s.as_array())
        .expect("schemas array");
    let common = schemas
        .iter()
        .find(|s| s["name"] == "common")
        .expect("common present");
    assert_eq!(common["source"], "embedded");
    let made = schemas
        .iter()
        .find(|s| s["name"] == "made-up")
        .expect("made-up present");
    assert_eq!(made["source"], "missing");
}

/// `validate --explain` on an aspice `sw-req` with a verification coverage gap
/// surfaces the verification types that can attach directly. After #652 made
/// the `swe1-has-verification` satisfiers reachable (unit-verification and
/// sw-integration-verification gained `verifies -> sw-req`), all three
/// verification types link directly — so explain lists all three and no longer
/// annotates any as attaching only via the design chain. #350 / #652 / REQ-178.
// rivet: verifies REQ-178
#[test]
fn explain_names_directly_linkable_verification_type() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("rivet.yaml"),
        "project:\n  name: t\n  schemas: [common, aspice]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.path().join("artifacts")).unwrap();
    std::fs::write(
        dir.path().join("artifacts/a.yaml"),
        "artifacts:\n  - id: SWR-1\n    type: sw-req\n    title: Example\n    status: implemented\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.path().to_str().unwrap(),
            "validate",
            "--explain",
            "SWR-1",
        ])
        .output()
        .expect("run validate --explain");
    let text = String::from_utf8_lossy(&out.stdout);
    // Explain surfaces the set of directly-linkable verification types. Post-#652
    // that set is all three (not just sw-verification).
    assert!(
        text.contains("from one of")
            && text.contains("sw-verification")
            && text.contains("unit-verification")
            && text.contains("sw-integration-verification"),
        "explain should list every directly-linkable verification type. got:\n{text}"
    );
}

// ── JSON validity sweep ────────────────────────────────────────────────

/// Comprehensive sweep: every command that accepts `--format json` must
/// produce output that parses as valid JSON on stdout.
#[test]
fn all_json_outputs_are_valid() {
    let project = project_root();
    let p = project.to_str().unwrap();

    // (description, args)
    let cases: Vec<(&str, Vec<&str>)> = vec![
        (
            "validate",
            vec!["--project", p, "validate", "--format", "json"],
        ),
        ("list", vec!["--project", p, "list", "--format", "json"]),
        ("stats", vec!["--project", p, "stats", "--format", "json"]),
        (
            "coverage",
            vec!["--project", p, "coverage", "--format", "json"],
        ),
        (
            "get",
            vec!["--project", p, "get", "REQ-001", "--format", "json"],
        ),
        (
            "schema list",
            vec!["--project", p, "schema", "list", "--format", "json"],
        ),
        (
            "schema show",
            vec![
                "--project",
                p,
                "schema",
                "show",
                "requirement",
                "--format",
                "json",
            ],
        ),
        (
            "schema links",
            vec!["--project", p, "schema", "links", "--format", "json"],
        ),
        (
            "schema rules",
            vec!["--project", p, "schema", "rules", "--format", "json"],
        ),
        (
            "schema info",
            vec!["--project", p, "schema", "info", "stpa", "--format", "json"],
        ),
        (
            "matrix",
            vec![
                "--project",
                p,
                "matrix",
                "--from",
                "requirement",
                "--to",
                "feature",
                "--format",
                "json",
            ],
        ),
        (
            "next-id",
            vec![
                "--project",
                p,
                "next-id",
                "--type",
                "requirement",
                "--format",
                "json",
            ],
        ),
        ("docs", vec!["docs", "--format", "json"]),
        (
            "docs grep",
            vec!["docs", "--grep", "verification", "--format", "json"],
        ),
    ];

    for (label, args) in cases {
        let output = Command::new(rivet_bin())
            .args(&args)
            .output()
            .unwrap_or_else(|e| panic!("failed to execute rivet {label}: {e}"));

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        let parsed: Result<serde_json::Value, _> = serde_json::from_str(&stdout);
        assert!(
            parsed.is_ok(),
            "rivet {label} --format json must produce valid JSON.\n\
             stdout: {stdout}\nstderr: {stderr}\nerror: {}",
            parsed.unwrap_err()
        );
    }
}

// ── rivet validate --fail-on <severity> ─────────────────────────────────

/// Build a small project with a single requirement that has no backlink
/// from a feature. The dev schema's `requirement-coverage` rule is a
/// warning — so validation emits 0 errors and 1 warning. This is the
/// fixture used by the `--fail-on` tests.
///
/// Returns the tempdir so the caller controls its lifetime.
fn warning_only_project() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    // Init the dev preset (which seeds REQ-001 satisfied by FEAT-001),
    // then overwrite the sample with a requirement that has no
    // satisfying feature so the coverage warning fires.
    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("init");
    assert!(
        init.status.success(),
        "init must succeed: {}",
        String::from_utf8_lossy(&init.stderr)
    );

    let artifacts = dir.join("artifacts").join("requirements.yaml");
    // A non-draft status keeps rule severity at its declared level
    // (warning for `requirement-coverage`); draft would downgrade to info.
    // Must be a canonical lifecycle value (REQ-162) so it doesn't itself
    // raise a `status-allowed-values` ERROR — `approved` fits.
    std::fs::write(
        &artifacts,
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    \
         title: Orphan requirement\n    status: approved\n    \
         description: >\n      Unsatisfied — triggers \
         requirement-coverage warning.\n    tags: [core]\n    \
         fields:\n      priority: must\n      category: functional\n",
    )
    .expect("write fixture");

    tmp
}

/// `rivet validate --fail-on error` (the default) must exit 0 on a
/// project that only emits warnings.
#[test]
fn validate_fail_on_error_ignores_warnings() {
    let tmp = warning_only_project();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "validate",
            "--format",
            "json",
            "--fail-on",
            "error",
        ])
        .output()
        .expect("validate");

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("validate JSON");

    // Sanity: 0 errors, at least 1 warning.
    assert_eq!(
        parsed.get("errors").and_then(|v| v.as_u64()).unwrap_or(99),
        0,
        "expected 0 errors, got:\n{stdout}"
    );
    assert!(
        parsed.get("warnings").and_then(|v| v.as_u64()).unwrap_or(0) >= 1,
        "expected >=1 warning, got:\n{stdout}"
    );

    assert!(
        out.status.success(),
        "--fail-on error must exit 0 when there are only warnings.\n\
         stdout: {stdout}\nstderr: {stderr}"
    );
}

/// `rivet validate --fail-on warning` must exit 1 on the same project
/// (warnings promote to failures).
#[test]
fn validate_fail_on_warning_fails_on_warnings() {
    let tmp = warning_only_project();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "validate",
            "--format",
            "json",
            "--fail-on",
            "warning",
        ])
        .output()
        .expect("validate");

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "--fail-on warning must exit non-zero when warnings are present.\n\
         stdout: {stdout}\nstderr: {stderr}"
    );
}

// ── rivet coverage --fail-under ─────────────────────────────────────────

/// `rivet coverage --format json` echoes the threshold block when
/// `--fail-under` is set. Consumers can check `threshold.passed` to
/// distinguish a clean run from a gated failure without parsing stderr.
#[test]
fn coverage_json_echoes_threshold() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "coverage",
            "--format",
            "json",
            "--fail-under",
            "0",
        ])
        .output()
        .expect("coverage");
    assert!(output.status.success());
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).expect("coverage JSON");
    let threshold = parsed
        .get("threshold")
        .expect("threshold block present when --fail-under set");
    assert_eq!(
        threshold
            .get("fail_under")
            .and_then(|v| v.as_f64())
            .unwrap_or(-1.0),
        0.0
    );
    assert_eq!(
        threshold.get("passed").and_then(|v| v.as_bool()),
        Some(true)
    );
}

/// `rivet coverage --fail-under 0` always succeeds (any coverage ≥ 0%).
#[test]
fn coverage_fail_under_zero_passes() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "coverage",
            "--fail-under",
            "0",
        ])
        .output()
        .expect("coverage");

    assert!(
        output.status.success(),
        "--fail-under 0 must always pass. stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// `rivet coverage --fail-under 101` always fails (no project has > 100%).
#[test]
fn coverage_fail_under_above_100_fails() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "coverage",
            "--fail-under",
            "101",
        ])
        .output()
        .expect("coverage");

    assert!(
        !output.status.success(),
        "--fail-under 101 must fail. stdout:\n{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("below threshold") || stderr.contains("coverage"),
        "error message should mention threshold, got:\n{stderr}"
    );
}

/// Without `--fail-under`, coverage is report-only — a low-coverage
/// project still exits 0.
#[test]
fn coverage_without_fail_under_is_report_only() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "coverage",
            "--format",
            "json",
        ])
        .output()
        .expect("coverage");

    assert!(
        output.status.success(),
        "coverage without --fail-under must exit 0. stderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

// ── rivet coverage --matrix (rivet#188 sub-issue 2) ────────────────────

/// Build a tmpdir project that loads the embedded `vv-coverage` schema
/// and ships three `repo-status` artifacts covering the legend's three
/// states: gated, applied-not-gated, and absent.
fn vv_coverage_project() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: vv-coverage-test\n  version: \"0.1.0\"\n  \
         schemas: [common, vv-coverage]\nsources:\n  - path: artifacts\n    \
         format: generic-yaml\n",
    )
    .expect("write rivet.yaml");

    let artifacts_dir = dir.join("artifacts");
    std::fs::create_dir_all(&artifacts_dir).expect("artifacts dir");

    std::fs::write(
        artifacts_dir.join("repo-status.yaml"),
        "artifacts:\n  - id: RS-RIVET\n    type: repo-status\n    \
         title: rivet\n    status: valid\n    fields:\n      \
         repo: pulseengine/rivet\n      \
         techniques-applied: [proptest, miri, kani]\n      \
         techniques-gated-in-ci: [proptest, miri]\n      \
         notes: Reference repo for the V&V matrix\n  \
         - id: RS-LOOM\n    type: repo-status\n    title: loom\n    \
         status: valid\n    fields:\n      repo: pulseengine/loom\n      \
         techniques-applied: [proptest, kani]\n      \
         techniques-gated-in-ci: [proptest]\n  \
         - id: RS-GALE\n    type: repo-status\n    title: gale\n    \
         status: draft\n    fields:\n      repo: pulseengine/gale\n      \
         techniques-applied: [kani]\n",
    )
    .expect("write repo-status fixture");

    tmp
}

/// `--matrix --format markdown` renders a pipe-table with the legend,
/// every repo on its own row, and the union of techniques as columns.
#[test]
fn coverage_matrix_markdown() {
    let tmp = vv_coverage_project();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "coverage",
            "--matrix",
            "--format",
            "markdown",
        ])
        .output()
        .expect("coverage --matrix --format markdown");

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "must exit 0. stdout:\n{stdout}\nstderr:\n{stderr}"
    );

    // Heading + legend.
    assert!(
        stdout.contains("# V&V coverage matrix"),
        "heading. {stdout}"
    );
    assert!(stdout.contains("legend:"), "legend present. {stdout}");
    // Header row + separator (markdown table).
    assert!(stdout.contains("| repo |"), "table header. {stdout}");
    assert!(stdout.contains("|---|"), "table separator. {stdout}");
    // All three repos appear in their own rows.
    for repo in ["pulseengine/rivet", "pulseengine/loom", "pulseengine/gale"] {
        assert!(
            stdout.contains(&format!("| {} |", repo)),
            "row for {repo}. {stdout}"
        );
    }
    // Columns are the union (sorted) of `techniques-applied` across rows.
    for col in ["proptest", "miri", "kani"] {
        assert!(stdout.contains(col), "column {col}. {stdout}");
    }
    // Glyph legend in cells: gated > applied > absent.
    assert!(stdout.contains('●'), "gated glyph. {stdout}");
    assert!(stdout.contains('○'), "applied glyph. {stdout}");
    assert!(stdout.contains('·'), "absent glyph. {stdout}");
}

/// `--matrix --format html` emits a `<table>` with one tbody row per
/// repo and `cell-{absent,applied,gated}` classes for downstream styling.
#[test]
fn coverage_matrix_html() {
    let tmp = vv_coverage_project();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "coverage",
            "--matrix",
            "--format",
            "html",
        ])
        .output()
        .expect("coverage --matrix --format html");

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "must exit 0. stdout:\n{stdout}\nstderr:\n{stderr}"
    );

    assert!(stdout.contains("<section"), "html section. {stdout}");
    assert!(stdout.contains("<table>"), "html table. {stdout}");
    assert!(stdout.contains("<thead>"), "html thead. {stdout}");
    assert!(stdout.contains("<tbody>"), "html tbody. {stdout}");
    assert!(
        stdout.contains("<th scope=\"row\">pulseengine/rivet</th>"),
        "row header for rivet. {stdout}"
    );
    // `&` in headings escaped, classes wired up.
    assert!(stdout.contains("V&amp;V"), "& escaped. {stdout}");
    assert!(stdout.contains("cell-gated"), "gated cell class. {stdout}");
    assert!(
        stdout.contains("cell-applied"),
        "applied cell class. {stdout}"
    );
    assert!(
        stdout.contains("cell-absent"),
        "absent cell class. {stdout}"
    );
}

/// `--matrix --format json` is the structured envelope: `command`,
/// `columns`, and `repos[]` with per-cell `{technique, status}` records.
#[test]
fn coverage_matrix_json() {
    let tmp = vv_coverage_project();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "coverage",
            "--matrix",
            "--format",
            "json",
        ])
        .output()
        .expect("coverage --matrix --format json");

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "must exit 0. stdout:\n{stdout}\nstderr:\n{stderr}"
    );

    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("matrix JSON must parse");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("coverage-matrix"),
        "command tag. {stdout}"
    );

    let columns = parsed
        .get("columns")
        .and_then(|v| v.as_array())
        .expect("columns array");
    let column_names: Vec<&str> = columns.iter().filter_map(|v| v.as_str()).collect();
    // Sorted union of techniques across all rows.
    assert_eq!(
        column_names,
        vec!["kani", "miri", "proptest"],
        "columns. {stdout}"
    );

    let repos = parsed
        .get("repos")
        .and_then(|v| v.as_array())
        .expect("repos array");
    assert_eq!(repos.len(), 3, "three repo-status rows. {stdout}");

    // Find rivet row, assert the three cell statuses are correct.
    let rivet = repos
        .iter()
        .find(|r| r.get("repo").and_then(|v| v.as_str()) == Some("pulseengine/rivet"))
        .expect("rivet row");
    let cells = rivet
        .get("cells")
        .and_then(|v| v.as_array())
        .expect("rivet cells");
    let by_technique: std::collections::BTreeMap<&str, &str> = cells
        .iter()
        .filter_map(|c| {
            let t = c.get("technique")?.as_str()?;
            let s = c.get("status")?.as_str()?;
            Some((t, s))
        })
        .collect();
    assert_eq!(by_technique.get("proptest"), Some(&"gated"));
    assert_eq!(by_technique.get("miri"), Some(&"gated"));
    assert_eq!(by_technique.get("kani"), Some(&"applied"));

    // gale only applies kani — proptest and miri must be absent.
    let gale = repos
        .iter()
        .find(|r| r.get("repo").and_then(|v| v.as_str()) == Some("pulseengine/gale"))
        .expect("gale row");
    let gale_cells = gale
        .get("cells")
        .and_then(|v| v.as_array())
        .expect("gale cells");
    let gale_by: std::collections::BTreeMap<&str, &str> = gale_cells
        .iter()
        .filter_map(|c| {
            let t = c.get("technique")?.as_str()?;
            let s = c.get("status")?.as_str()?;
            Some((t, s))
        })
        .collect();
    assert_eq!(gale_by.get("kani"), Some(&"applied"));
    assert_eq!(gale_by.get("proptest"), Some(&"absent"));
    assert_eq!(gale_by.get("miri"), Some(&"absent"));
}

/// `--matrix --format text` (default text mode) renders the legend and a
/// fixed-width table that's easy to eyeball in a terminal.
#[test]
fn coverage_matrix_text_default() {
    let tmp = vv_coverage_project();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "coverage",
            "--matrix",
        ])
        .output()
        .expect("coverage --matrix");

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "must exit 0. stdout:\n{stdout}\nstderr:\n{stderr}"
    );

    assert!(stdout.contains("V&V coverage matrix"), "title. {stdout}");
    assert!(stdout.contains("legend:"), "legend. {stdout}");
    assert!(stdout.contains("pulseengine/rivet"), "rivet row. {stdout}");
    assert!(stdout.contains("●"), "gated glyph. {stdout}");
}

/// Unknown `--format` values for `--matrix` fail with a helpful error
/// listing the four valid options.
#[test]
fn coverage_matrix_invalid_format_fails() {
    let tmp = vv_coverage_project();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "coverage",
            "--matrix",
            "--format",
            "csv",
        ])
        .output()
        .expect("coverage --matrix --format csv");

    assert!(
        !out.status.success(),
        "invalid format must fail. stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("invalid format"), "diagnostic. {stderr}");
    for fmt in ["text", "json", "markdown", "html"] {
        assert!(stderr.contains(fmt), "lists '{fmt}'. {stderr}");
    }
}

/// `--matrix` and `--tests` are mutually exclusive at the clap layer so
/// users can't accidentally combine the V&V matrix with the
/// test-marker scanner.
#[test]
fn coverage_matrix_conflicts_with_tests_flag() {
    let tmp = vv_coverage_project();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "coverage",
            "--matrix",
            "--tests",
        ])
        .output()
        .expect("coverage --matrix --tests");

    assert!(
        !out.status.success(),
        "matrix + tests must conflict. stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.to_lowercase().contains("conflict") || stderr.contains("cannot be used"),
        "clap conflict diagnostic. {stderr}"
    );
}

/// Empty project — no `repo-status` artifacts — still renders cleanly
/// in every format and exits 0 (the matrix is a report, not a gate).
#[test]
fn coverage_matrix_empty_project() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: empty\n  version: \"0.1.0\"\n  \
         schemas: [common, vv-coverage]\nsources:\n  - path: artifacts\n    \
         format: generic-yaml\n",
    )
    .expect("rivet.yaml");
    std::fs::create_dir_all(dir.join("artifacts")).expect("artifacts");

    for (fmt, marker) in [
        ("text", "no `repo-status` artifacts"),
        ("markdown", "No `repo-status`"),
        ("html", "No <code>repo-status</code>"),
    ] {
        let out = Command::new(rivet_bin())
            .args([
                "--project",
                dir.to_str().unwrap(),
                "coverage",
                "--matrix",
                "--format",
                fmt,
            ])
            .output()
            .expect("coverage --matrix on empty project");
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success(),
            "empty {fmt} must exit 0. stdout:\n{stdout}\nstderr:\n{stderr}"
        );
        assert!(
            stdout.contains(marker),
            "{fmt}: empty marker '{marker}' missing. {stdout}"
        );
    }

    // JSON: empty repos array, command tag still set.
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "coverage",
            "--matrix",
            "--format",
            "json",
        ])
        .output()
        .expect("coverage --matrix --format json on empty project");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("empty matrix JSON parses");
    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("coverage-matrix")
    );
    assert!(
        parsed
            .get("repos")
            .and_then(|v| v.as_array())
            .map(|a| a.is_empty())
            == Some(true),
        "repos empty. {stdout}"
    );
}

// ── rivet coverage --aggregate (rivet#188 sub-issue 3) ─────────────────

/// Write two single-repo matrix JSON files (the shape
/// `rivet coverage --matrix --format json` emits) into a fresh tmpdir and
/// return `(tmpdir, path_a, path_b)`.
fn aggregate_inputs() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let a = tmp.path().join("rivet.json");
    let b = tmp.path().join("loom.json");
    std::fs::write(
        &a,
        r#"{"command":"coverage-matrix","columns":["kani","proptest"],
            "repos":[{"id":"RS-RIVET","repo":"pulseengine/rivet",
            "techniques_applied":["kani","proptest"],
            "techniques_gated_in_ci":["proptest"],"notes":"ref",
            "cells":[{"technique":"kani","status":"applied"},
            {"technique":"proptest","status":"gated"}]}]}"#,
    )
    .expect("write a.json");
    std::fs::write(
        &b,
        r#"{"command":"coverage-matrix","columns":["miri"],
            "repos":[{"id":"RS-LOOM","repo":"pulseengine/loom",
            "techniques_applied":["miri","kani"],"techniques_gated_in_ci":[],
            "notes":null,"cells":[{"technique":"miri","status":"applied"}]}]}"#,
    )
    .expect("write b.json");
    (tmp, a, b)
}

/// `--aggregate a.json b.json --format markdown` merges both repos into one
/// table whose columns are the union of every input's techniques.
#[test]
fn coverage_aggregate_markdown_merges_repos() {
    let (tmp, a, b) = aggregate_inputs();
    let out = Command::new(rivet_bin())
        .args([
            "coverage",
            "--aggregate",
            a.to_str().unwrap(),
            b.to_str().unwrap(),
            "--format",
            "markdown",
        ])
        .output()
        .expect("coverage --aggregate --format markdown");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success(),
        "must exit 0. stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        stdout.contains("# V&V coverage matrix"),
        "heading. {stdout}"
    );
    for repo in ["pulseengine/rivet", "pulseengine/loom"] {
        assert!(
            stdout.contains(&format!("| {} |", repo)),
            "row for {repo}. {stdout}"
        );
    }
    // Union of columns across both files, sorted.
    let header = stdout
        .lines()
        .find(|l| l.starts_with("| repo |"))
        .expect("header row");
    assert_eq!(
        header, "| repo | kani | miri | proptest |",
        "merged columns"
    );
    // rivet has proptest CI-gated.
    assert!(stdout.contains('●'), "gated glyph somewhere. {stdout}");
    drop(tmp);
}

/// The aggregate JSON output uses the same envelope as the per-repo
/// command, so it can be fed straight back into `--aggregate`; duplicate
/// (repo, id) rows are coalesced so re-runs are idempotent.
#[test]
fn coverage_aggregate_json_roundtrips_and_dedups() {
    let (tmp, a, b) = aggregate_inputs();
    // Pass `a` twice plus `b`; the duplicate must not produce a second row.
    let out = Command::new(rivet_bin())
        .args([
            "coverage",
            "--aggregate",
            a.to_str().unwrap(),
            a.to_str().unwrap(),
            b.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .expect("coverage --aggregate --format json");
    assert!(
        out.status.success(),
        "exit 0: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("aggregate JSON parses");
    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("coverage-matrix")
    );
    let repos = parsed
        .get("repos")
        .and_then(|v| v.as_array())
        .expect("repos array");
    assert_eq!(repos.len(), 2, "duplicate row coalesced. {stdout}");
    assert_eq!(
        parsed
            .get("columns")
            .and_then(|v| v.as_array())
            .map(Vec::len),
        Some(3),
        "merged column count. {stdout}"
    );

    // Re-feed the merged output back into the aggregator: same result.
    let merged = tmp.path().join("merged.json");
    std::fs::write(&merged, stdout.as_bytes()).expect("write merged.json");
    let out2 = Command::new(rivet_bin())
        .args([
            "coverage",
            "--aggregate",
            merged.to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .expect("re-aggregate");
    assert!(out2.status.success(), "re-aggregate exit 0");
    let reparsed: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out2.stdout)).expect("re-parse");
    assert_eq!(
        reparsed
            .get("repos")
            .and_then(|v| v.as_array())
            .map(Vec::len),
        Some(2),
        "round-trip preserves rows"
    );
}

/// A non-JSON or wrong-shaped input fails with a diagnostic naming the file.
#[test]
fn coverage_aggregate_bad_input_fails() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let bad = tmp.path().join("nope.json");
    std::fs::write(&bad, "this is not json").expect("write");
    let out = Command::new(rivet_bin())
        .args(["coverage", "--aggregate", bad.to_str().unwrap()])
        .output()
        .expect("coverage --aggregate bad");
    assert!(!out.status.success(), "must fail on bad input");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("nope.json"), "names the file. {stderr}");

    let wrong = tmp.path().join("wrong.json");
    std::fs::write(&wrong, r#"{"hello":"world"}"#).expect("write");
    let out = Command::new(rivet_bin())
        .args(["coverage", "--aggregate", wrong.to_str().unwrap()])
        .output()
        .expect("coverage --aggregate wrong");
    assert!(!out.status.success(), "must fail on wrong shape");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("wrong.json") && stderr.contains("repos"),
        "explains missing repos. {stderr}"
    );
}

/// `rivet stats --format json` exposes diagnostic counts so consumers
/// don't need a second `rivet validate --format json` call just to
/// get the severity breakdown.
#[test]
fn stats_json_includes_diagnostic_counts() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "stats",
            "--format",
            "json",
        ])
        .output()
        .expect("stats");

    assert!(
        output.status.success(),
        "rivet stats must exit 0: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("stats JSON must be valid");

    // Backward-compat: existing fields still present.
    assert!(parsed.get("total").is_some(), "'total' still present");
    assert!(parsed.get("types").is_some(), "'types' still present");

    // New fields, numeric, >=0.
    for field in ["errors", "warnings", "infos"] {
        let v = parsed.get(field);
        assert!(
            v.is_some(),
            "stats JSON must include '{field}' count, got: {stdout}"
        );
        assert!(
            v.unwrap().is_u64(),
            "'{field}' must be a number, got: {}",
            v.unwrap()
        );
    }
}

/// Counts in `rivet stats --format json` must match what
/// `rivet validate --format json` reports for the same project.
#[test]
fn stats_json_counts_match_validate() {
    let root = project_root();
    let root_str = root.to_str().unwrap();

    let stats = Command::new(rivet_bin())
        .args(["--project", root_str, "stats", "--format", "json"])
        .output()
        .expect("stats");
    assert!(stats.status.success());
    let stats_json: serde_json::Value = serde_json::from_slice(&stats.stdout).expect("stats JSON");

    let validate = Command::new(rivet_bin())
        .args(["--project", root_str, "validate", "--format", "json"])
        .output()
        .expect("validate");
    let validate_json: serde_json::Value =
        serde_json::from_slice(&validate.stdout).expect("validate JSON");

    for field in ["errors", "warnings", "infos"] {
        let s = stats_json.get(field).and_then(|v| v.as_u64());
        let v = validate_json.get(field).and_then(|v| v.as_u64());
        assert_eq!(
            s, v,
            "stats vs validate disagree on '{field}': stats={s:?} validate={v:?}"
        );
    }
}

// ── rivet schema list-json / get-json ───────────────────────────────────

/// `rivet schema list-json --format json` lists all shipped JSON
/// schemas describing `--format json` output shapes.
#[test]
fn schema_list_json_produces_valid_output() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "schema",
            "list-json",
            "--format",
            "json",
        ])
        .output()
        .expect("schema list-json");

    assert!(
        output.status.success(),
        "schema list-json must succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).expect("valid JSON");
    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("schema-list-json"),
    );
    let schemas = parsed
        .get("schemas")
        .and_then(|v| v.as_array())
        .expect("schemas array");
    let names: Vec<&str> = schemas
        .iter()
        .filter_map(|e| e.get("name").and_then(|v| v.as_str()))
        .collect();
    for expected in ["validate", "stats", "coverage", "list", "query"] {
        assert!(
            names.contains(&expected),
            "expected '{expected}' in list, got {names:?}"
        );
    }
    // Every shipped schema must resolve to an existing file on disk.
    for entry in schemas {
        assert_eq!(
            entry.get("exists").and_then(|v| v.as_bool()),
            Some(true),
            "schema entry must exist on disk: {entry}"
        );
    }
}

/// `rivet schema get-json <name>` prints the path to the schema file,
/// and `--content` reads the schema.
// rivet: verifies REQ-189
#[test]
fn schema_get_json_returns_path_and_content() {
    let root_str = project_root();
    let root_str = root_str.to_str().unwrap();

    for name in ["validate", "stats", "coverage", "list", "query"] {
        // Path mode
        let out = Command::new(rivet_bin())
            .args(["--project", root_str, "schema", "get-json", name])
            .output()
            .expect("get-json path");
        assert!(
            out.status.success(),
            "get-json {name} must succeed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let path_str = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let path = std::path::PathBuf::from(&path_str);
        assert!(
            path.exists(),
            "path '{path_str}' printed by get-json {name} must exist"
        );

        // Content mode — verify it's valid JSON and looks like a schema.
        let out = Command::new(rivet_bin())
            .args([
                "--project",
                root_str,
                "schema",
                "get-json",
                name,
                "--content",
            ])
            .output()
            .expect("get-json --content");
        assert!(out.status.success());
        let content: serde_json::Value =
            serde_json::from_slice(&out.stdout).expect("schema JSON parseable");
        assert_eq!(
            content.get("$schema").and_then(|v| v.as_str()),
            Some("https://json-schema.org/draft/2020-12/schema"),
            "{name} schema must declare draft-2020-12"
        );
        assert!(
            content.get("title").and_then(|v| v.as_str()).is_some(),
            "{name} schema must have a title"
        );
    }
}

/// An unknown schema name is rejected with a helpful message.
#[test]
fn schema_get_json_unknown_name_rejected() {
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "schema",
            "get-json",
            "bogus",
        ])
        .output()
        .expect("get-json");

    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("unknown") || stderr.contains("valid names"),
        "error must list valid names, got: {stderr}"
    );
}

/// Every shipped JSON schema file must itself be parseable as JSON
/// (catches hand-written typos at CI time).
#[test]
fn shipped_json_schemas_are_valid_json() {
    let schemas_dir = project_root().join("schemas").join("json");
    for name in [
        "validate-output.schema.json",
        "stats-output.schema.json",
        "coverage-output.schema.json",
        "list-output.schema.json",
        "review-export-output.schema.json",
    ] {
        let path = schemas_dir.join(name);
        let content = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let parsed: serde_json::Value = serde_json::from_str(&content)
            .unwrap_or_else(|e| panic!("{} is not valid JSON: {e}", path.display()));
        // Minimal well-formed JSON Schema: must be an object with $schema,
        // title, type.
        assert!(parsed.is_object(), "{name} must be a JSON object");
        for key in ["$schema", "title", "type"] {
            assert!(parsed.get(key).is_some(), "{name} must declare '{key}'");
        }
    }
}

/// The `rivet validate --format json` output must conform to the shipped
/// schema — this catches drift between the CLI output shape and the
/// published schema.
#[test]
fn validate_json_output_matches_shipped_schema() {
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "validate",
            "--format",
            "json",
        ])
        .output()
        .expect("validate");

    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).expect("validate JSON");

    // Light-weight schema conformance (no external crate): check the
    // required fields listed in validate-output.schema.json are all
    // present with the expected types.
    let schema_path = project_root()
        .join("schemas")
        .join("json")
        .join("validate-output.schema.json");
    let schema: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&schema_path).expect("read schema"))
            .expect("schema JSON");
    let required = schema
        .get("required")
        .and_then(|v| v.as_array())
        .expect("required array");
    for req in required {
        let key = req.as_str().expect("required[] is string");
        assert!(
            parsed.get(key).is_some(),
            "validate JSON missing required field '{key}'"
        );
    }
    // `command` field must match the const in the schema.
    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("validate"),
    );
}

/// Same conformance check for `rivet stats --format json`.
#[test]
fn stats_json_output_matches_shipped_schema() {
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "stats",
            "--format",
            "json",
        ])
        .output()
        .expect("stats");

    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).expect("stats JSON");

    let schema_path = project_root()
        .join("schemas")
        .join("json")
        .join("stats-output.schema.json");
    let schema: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&schema_path).expect("read schema"))
            .expect("schema JSON");
    let required = schema
        .get("required")
        .and_then(|v| v.as_array())
        .expect("required array");
    for req in required {
        let key = req.as_str().expect("required[] is string");
        assert!(
            parsed.get(key).is_some(),
            "stats JSON missing required field '{key}'"
        );
    }
    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("stats")
    );
}

/// An invalid `--fail-on` value is rejected up-front.
#[test]
fn validate_fail_on_invalid_value_rejected() {
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "validate",
            "--fail-on",
            "bogus",
        ])
        .output()
        .expect("validate");

    assert!(!out.status.success(), "--fail-on bogus must fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("bogus") || stderr.contains("fail-on"),
        "error must mention the bad value, got: {stderr}"
    );
}

// ── rivet query (REQ-007) ───────────────────────────────────────────────

/// `rivet query --sexpr ... --format ids` prints one ID per line.
#[test]
fn query_ids_format_matches_list_filter() {
    let bin = rivet_bin();
    let root = project_root();

    // `rivet list --type requirement` — one line per matching artifact (id + title).
    let list_out = Command::new(&bin)
        .args([
            "--project",
            &root.display().to_string(),
            "list",
            "--type",
            "requirement",
        ])
        .output()
        .expect("run rivet list");
    assert!(list_out.status.success(), "rivet list must succeed");
    let list_stdout = String::from_utf8_lossy(&list_out.stdout);

    // `rivet query --sexpr '(= type "requirement")' --format ids` → only IDs.
    let query_out = Command::new(&bin)
        .args([
            "--project",
            &root.display().to_string(),
            "query",
            "--sexpr",
            r#"(= type "requirement")"#,
            "--limit",
            "1000",
            "--format",
            "ids",
        ])
        .output()
        .expect("run rivet query");
    assert!(
        query_out.status.success(),
        "rivet query must succeed; stderr: {}",
        String::from_utf8_lossy(&query_out.stderr)
    );
    let query_stdout = String::from_utf8_lossy(&query_out.stdout);
    let query_ids: Vec<&str> = query_stdout.lines().filter(|l| !l.is_empty()).collect();

    assert!(
        !query_ids.is_empty(),
        "rivet query must return some requirements; got:\n{query_stdout}"
    );

    // Every ID that `rivet query` reports must also appear somewhere in
    // `rivet list`'s output — confirms the two surfaces agree.
    for id in &query_ids {
        assert!(
            list_stdout.contains(id),
            "id {id} from `rivet query` not found in `rivet list --type requirement` output",
        );
    }
}

/// `rivet query --format json` produces MCP-shape output: filter, count,
/// total, truncated, artifacts[].
#[test]
fn query_json_format_envelope() {
    let bin = rivet_bin();
    let root = project_root();

    let out = Command::new(&bin)
        .args([
            "--project",
            &root.display().to_string(),
            "query",
            "--sexpr",
            r#"(= type "requirement")"#,
            "--limit",
            "5",
            "--format",
            "json",
        ])
        .output()
        .expect("run rivet query");

    assert!(
        out.status.success(),
        "rivet query --format json must succeed; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = serde_json::from_str(&stdout).expect("output must be valid JSON");

    assert_eq!(
        val["filter"].as_str(),
        Some(r#"(= type "requirement")"#),
        "filter field must echo input",
    );
    assert!(val["count"].is_number(), "count must be a number");
    assert!(val["total"].is_number(), "total must be a number");
    assert!(val["truncated"].is_boolean(), "truncated must be a bool");
    let arts = val["artifacts"]
        .as_array()
        .expect("artifacts must be array");
    assert!(arts.len() <= 5, "respects --limit");
    for a in arts {
        assert!(a["id"].is_string());
        assert!(a["type"].is_string());
        assert!(a["title"].is_string());
    }
}

/// Invalid filter → non-zero exit with a helpful error.
#[test]
fn query_invalid_filter_reports_parse_error() {
    let bin = rivet_bin();
    let root = project_root();

    let out = Command::new(&bin)
        .args([
            "--project",
            &root.display().to_string(),
            "query",
            "--sexpr",
            "(and (= type", // unbalanced
        ])
        .output()
        .expect("run rivet query");

    assert!(!out.status.success(), "unbalanced filter must fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("invalid filter") || stderr.contains("filter"),
        "stderr should mention the filter error; got: {stderr}"
    );
}

// ── rivet externals discover ────────────────────────────────────────────
// rivet: verifies REQ-027

/// `rivet externals discover` reads MODULE.bazel and reports bazel_dep entries,
/// enriching them with git_override URLs and commits.
#[test]
fn externals_discover_bazel_text() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(
        tmp.path().join("MODULE.bazel"),
        r#"module(name = "test_project", version = "1.0.0")
bazel_dep(name = "rules_go", version = "0.41.0")
bazel_dep(name = "rules_rust", version = "0.30.0")
git_override(module_name = "rules_rust", remote = "https://github.com/bazelbuild/rules_rust", commit = "abc123def456")
"#,
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "externals",
            "discover",
            "--path",
            tmp.path().to_str().unwrap(),
        ])
        .output()
        .expect("run rivet externals discover");

    assert!(
        out.status.success(),
        "must exit 0; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Discovered 2 external(s)"), "got: {stdout}");
    assert!(
        stdout.contains("rules_go (bazel, version 0.41.0)"),
        "got: {stdout}"
    );
    assert!(
        stdout.contains("rules_rust (bazel, version 0.30.0)"),
        "got: {stdout}"
    );
    assert!(
        stdout.contains("git: https://github.com/bazelbuild/rules_rust"),
        "git_override URL must be surfaced; got: {stdout}"
    );
    assert!(
        stdout.contains("ref: abc123def456"),
        "commit ref; got: {stdout}"
    );
}

/// `rivet externals discover --format json` emits parseable JSON with the
/// serde-derived shape of `DiscoveredExternal`.
#[test]
fn externals_discover_bazel_json() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(
        tmp.path().join("MODULE.bazel"),
        r#"module(name = "test_project", version = "1.0.0")
bazel_dep(name = "rules_go", version = "0.41.0")
"#,
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "externals",
            "discover",
            "--path",
            tmp.path().to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .expect("run rivet externals discover --format json");

    assert!(out.status.success(), "must exit 0");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("output must be valid JSON");
    let arr = parsed.as_array().expect("top-level must be array");
    assert_eq!(arr.len(), 1, "one dep");
    assert_eq!(arr[0]["name"], "rules_go");
    assert_eq!(arr[0]["source"], "bazel");
    assert_eq!(arr[0]["version"], "0.41.0");
}

/// With no manifests present, the command reports zero externals (not an error).
#[test]
fn externals_discover_empty_project() {
    let tmp = tempfile::tempdir().unwrap();
    let out = Command::new(rivet_bin())
        .args([
            "externals",
            "discover",
            "--path",
            tmp.path().to_str().unwrap(),
        ])
        .output()
        .expect("run rivet externals discover");

    assert!(out.status.success(), "empty project is not an error");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("No externals discovered"),
        "should say 'No externals discovered'; got: {stdout}"
    );
}

// ── rivet variant matrix ────────────────────────────────────────────────
// rivet: verifies FEAT-001

fn write_matrix_fixture(dir: &std::path::Path) {
    let model = r#"
kind: feature-model
root: product
features:
  product:
    group: mandatory
    children: [scope]
    attributes:
      asil: "QM"
      ci-runner: "ubuntu-latest"
  scope:
    group: alternative
    children: [tiny, full]
  tiny:
    group: leaf
  full:
    group: leaf
constraints: []
"#;
    let binding = r#"
bindings: {}
variants:
  - name: tiny-ci
    selects: [tiny]
  - name: full-ci
    selects: [full]
"#;
    std::fs::write(dir.join("model.yaml"), model).unwrap();
    std::fs::write(dir.join("binding.yaml"), binding).unwrap();
}

/// End-to-end: the command prints a GHA strategy fragment for each
/// variant in the binding, with fail-fast: false by default.
#[test]
fn variant_matrix_emits_github_actions_fragment() {
    let tmp = tempfile::tempdir().unwrap();
    write_matrix_fixture(tmp.path());

    let out = Command::new(rivet_bin())
        .args([
            "variant",
            "matrix",
            "--model",
            tmp.path().join("model.yaml").to_str().unwrap(),
            "--binding",
            tmp.path().join("binding.yaml").to_str().unwrap(),
        ])
        .output()
        .expect("run rivet variant matrix");

    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("strategy:"), "got: {stdout}");
    assert!(stdout.contains("fail-fast: false"));
    assert!(stdout.contains("- variant: tiny-ci"));
    assert!(stdout.contains("- variant: full-ci"));
    assert!(stdout.contains("attr_asil: \"QM\""));
    assert!(stdout.contains("runner: ubuntu-latest"));
    // Round-trips as YAML.
    let _: rivet_yaml::Value =
        rivet_yaml::from_str(&stdout).expect("emitted fragment is valid YAML");
}

/// `--variant NAME` restricts the matrix to a single entry.
#[test]
fn variant_matrix_filters_by_variant_name() {
    let tmp = tempfile::tempdir().unwrap();
    write_matrix_fixture(tmp.path());

    let out = Command::new(rivet_bin())
        .args([
            "variant",
            "matrix",
            "--model",
            tmp.path().join("model.yaml").to_str().unwrap(),
            "--binding",
            tmp.path().join("binding.yaml").to_str().unwrap(),
            "--variant",
            "full-ci",
        ])
        .output()
        .expect("run rivet variant matrix --variant");

    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("- variant: full-ci"));
    assert!(!stdout.contains("- variant: tiny-ci"));
    assert!(stdout.contains("Variants:     1 (filtered from 2)"));
}

/// An empty binding exits non-zero with a guiding error.
#[test]
fn variant_matrix_empty_binding_errors() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(
        tmp.path().join("model.yaml"),
        r#"kind: feature-model
root: p
features:
  p:
    group: mandatory
constraints: []
"#,
    )
    .unwrap();
    std::fs::write(
        tmp.path().join("binding.yaml"),
        "bindings: {}\nvariants: []\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "variant",
            "matrix",
            "--model",
            tmp.path().join("model.yaml").to_str().unwrap(),
            "--binding",
            tmp.path().join("binding.yaml").to_str().unwrap(),
        ])
        .output()
        .expect("run rivet variant matrix");

    assert!(!out.status.success(), "empty matrix must error");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("no variants to emit"),
        "stderr should guide user; got: {stderr}"
    );
}

/// Opt-in actionlint test. Runs only when (a) `RIVET_ACTIONLINT=1` is
/// set (set by CI; off locally by default), and (b) the `actionlint`
/// binary is on PATH. Otherwise prints a skip message and passes.
///
/// This is the strongest possible mechanical check that the emitted
/// workflow is GHA-valid: actionlint statically validates the syntax
/// against the GHA schema. Failure here means we emitted malformed
/// workflow YAML that would fail at dispatch time.
// rivet: verifies FEAT-130
#[test]
fn variant_matrix_actionlint_validates_emitted_workflow() {
    if std::env::var("RIVET_ACTIONLINT").as_deref() != Ok("1") {
        eprintln!("[skipped] set RIVET_ACTIONLINT=1 to enable");
        return;
    }
    if Command::new("actionlint")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("[skipped] actionlint not on PATH");
        return;
    }

    let tmp = tempfile::tempdir().unwrap();
    write_matrix_fixture(tmp.path());

    // Emit a job-wrapped fragment, which actionlint can validate as a
    // standalone (almost-)workflow.
    let out = Command::new(rivet_bin())
        .args([
            "variant",
            "matrix",
            "--model",
            tmp.path().join("model.yaml").to_str().unwrap(),
            "--binding",
            tmp.path().join("binding.yaml").to_str().unwrap(),
            "--wrap",
            "job",
        ])
        .output()
        .expect("run rivet variant matrix --wrap job");
    assert!(out.status.success());
    let fragment = String::from_utf8_lossy(&out.stdout);

    // Wrap the job fragment in a complete workflow shell so actionlint
    // sees a parseable file. The `on: push` is the minimum trigger.
    let workflow = format!("name: ci\non:\n  push:\n{fragment}");
    let wf_path = tmp.path().join("test.yml");
    std::fs::write(&wf_path, workflow).unwrap();

    let lint = Command::new("actionlint")
        .arg(&wf_path)
        .output()
        .expect("run actionlint");

    if !lint.status.success() {
        let stdout = String::from_utf8_lossy(&lint.stdout);
        let stderr = String::from_utf8_lossy(&lint.stderr);
        let body = std::fs::read_to_string(&wf_path).unwrap_or_default();
        panic!(
            "actionlint failed:\n--- stdout ---\n{stdout}\n--- stderr ---\n{stderr}\n\
             --- workflow ---\n{body}"
        );
    }
}

/// `--variants-dir` loads standalone variant YAMLs alongside binding-inline.
#[test]
fn variant_matrix_loads_variants_dir() {
    let tmp = tempfile::tempdir().unwrap();
    write_matrix_fixture(tmp.path());
    // Wipe inline variants; put them as files instead.
    std::fs::write(
        tmp.path().join("binding.yaml"),
        "bindings: {}\nvariants: []\n",
    )
    .unwrap();
    let vdir = tmp.path().join("variants");
    std::fs::create_dir(&vdir).unwrap();
    std::fs::write(
        vdir.join("tiny-ci.yaml"),
        "name: tiny-ci\nselects: [tiny]\n",
    )
    .unwrap();
    std::fs::write(
        vdir.join("full-ci.yaml"),
        "name: full-ci\nselects: [full]\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "variant",
            "matrix",
            "--model",
            tmp.path().join("model.yaml").to_str().unwrap(),
            "--binding",
            tmp.path().join("binding.yaml").to_str().unwrap(),
            "--variants-dir",
            vdir.to_str().unwrap(),
        ])
        .output()
        .expect("run rivet variant matrix --variants-dir");

    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("- variant: tiny-ci"));
    assert!(stdout.contains("- variant: full-ci"));
}

// ── rivet bundle (issue #206) ───────────────────────────────────────────

/// `rivet bundle <ID> --depth 0` returns just the root.
#[test]
fn bundle_depth_zero_root_only() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "bundle",
            "FEAT-001",
            "--depth",
            "0",
        ])
        .output()
        .expect("run rivet bundle");

    assert!(
        output.status.success(),
        "rivet bundle must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("# rivet bundle (count=1, depth-max=0)"));
    assert!(stdout.contains("- id: FEAT-001"));
    // depth-0 must NOT pull in neighbours
    assert!(!stdout.contains("- id: REQ-001"));
    assert!(!stdout.contains("- id: REQ-002"));
    assert!(!stdout.contains("- id: DD-031"));
}

/// `rivet bundle <ID> --depth 1 --as yaml` emits inline `# linktype -> target`
/// annotations and the depth-1 closure.
#[test]
fn bundle_depth_one_yaml_with_annotations() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "bundle",
            "FEAT-001",
            "--depth",
            "1",
            "--as",
            "yaml",
        ])
        .output()
        .expect("run rivet bundle");

    assert!(
        output.status.success(),
        "rivet bundle must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("- id: FEAT-001"), "root absent: {stdout}");
    assert!(stdout.contains("- id: REQ-001"), "neighbour REQ-001 absent");
    assert!(stdout.contains("- id: REQ-002"), "neighbour REQ-002 absent");
    assert!(
        stdout.contains("# satisfies -> REQ-002"),
        "inline link annotation missing"
    );
    assert!(
        stdout.contains("# implements -> DD-031"),
        "inline link annotation missing"
    );
}

/// `rivet bundle <ID> --as jsonl` emits one JSON record per line, each
/// independently parseable.
#[test]
fn bundle_jsonl_format() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "bundle",
            "FEAT-001",
            "--depth",
            "1",
            "--as",
            "jsonl",
        ])
        .output()
        .expect("run rivet bundle");

    assert!(
        output.status.success(),
        "rivet bundle --as jsonl must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout.lines().filter(|l| !l.is_empty()).collect();
    assert!(
        lines.len() >= 2,
        "jsonl needs root + neighbours, got {}",
        lines.len()
    );
    for line in &lines {
        let parsed: serde_json::Value =
            serde_json::from_str(line).expect("each jsonl line must be valid JSON");
        assert!(
            parsed.get("id").is_some(),
            "each entry must have an `id` field"
        );
        assert!(
            parsed.get("depth").is_some(),
            "each entry must have a `depth` field"
        );
    }
}

/// Missing artifact root → non-zero exit and a clear error message.
#[test]
fn bundle_missing_root_fails() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "bundle",
            "DOES-NOT-EXIST-9999",
        ])
        .output()
        .expect("run rivet bundle");

    assert!(
        !output.status.success(),
        "rivet bundle on missing root must exit non-zero"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("DOES-NOT-EXIST-9999") || stderr.contains("not found"),
        "stderr must explain the missing root, got: {stderr}"
    );
}

/// Invalid `--as` value is rejected with a clear error.
#[test]
fn bundle_invalid_format_fails() {
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "bundle",
            "FEAT-001",
            "--as",
            "xml",
        ])
        .output()
        .expect("run rivet bundle");

    assert!(
        !output.status.success(),
        "rivet bundle --as xml must exit non-zero"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("yaml") && stderr.contains("jsonl"),
        "stderr must list valid formats, got: {stderr}"
    );
}

// ── rivet stats --qualification / --qualification-mode (TCL A5) ─────────

#[test]
fn stats_qualification_emits_baseline_manifest_for_dogfood() {
    // The rivet repo dogfoods its own tool-confidence claim
    // (safety/tool-qualification/rivet-tool-confidence.yaml). The
    // baseline manifest must surface it as TQ-CONF-RIVET at TCL1.
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "stats",
            "--qualification",
        ])
        .output()
        .expect("run rivet stats --qualification");
    assert!(
        output.status.success(),
        "stats --qualification must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    assert_eq!(value["command"], "stats --qualification");
    let confs = value["tool_confidence"].as_array().expect("array");
    let rivet_claim = confs
        .iter()
        .find(|c| c["id"] == "TQ-CONF-RIVET")
        .expect("TQ-CONF-RIVET present");
    assert_eq!(rivet_claim["tcl"], "TCL1");
    assert_eq!(rivet_claim["regime"], "iso-26262");
}

#[test]
fn qualification_mode_blocks_sync() {
    // --qualification-mode refuses sync (out-of-scope per the dossier).
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "--qualification-mode",
            "sync",
            "--local",
        ])
        .output()
        .expect("run rivet --qualification-mode sync");
    assert!(
        !output.status.success(),
        "sync must be refused under --qualification-mode"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("qualification-mode") && stderr.contains("sync"),
        "stderr must mention qualification-mode + sync, got: {stderr}"
    );
}

// ── rivet check ai-defects-open (TCL workstream B) ──────────────────────

/// Build a project with an `ai-found-defect` linked to a status-X
/// requirement, with triage-status Y, optionally with same operator
/// as session invoker (self-triage scenario).
fn ai_defects_project(triage: &str, target_status: &str, self_triage: bool) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("rivet init");
    assert!(init.status.success(), "init failed: {init:?}");

    let invoker = "alice@example.com";
    let triaged_by = if self_triage {
        invoker
    } else {
        "bob@example.com"
    };
    let req_path = dir.join("artifacts").join("requirements.yaml");
    let existing = std::fs::read_to_string(&req_path).expect("read");
    let extra = format!(
        r#"
  - id: REQ-RELEASED
    type: requirement
    title: Released requirement
    status: {target_status}
  - id: AI-SESS-001
    type: ai-session
    title: Test session
    status: approved
    fields:
      session-id: test-session-abc
      model-id: claude-opus-4-7
      invoker: {invoker}
  - id: AID-001
    type: ai-found-defect
    title: Defect against released
    status: approved
    fields:
      severity: major
      triage-status: {triage}
      detected-by: validate
      triaged-by: {triaged_by}
    links:
      - type: defect-against
        target: REQ-RELEASED
      - type: produced-by
        target: AI-SESS-001
"#
    );
    std::fs::write(&req_path, format!("{existing}{extra}")).expect("write");
    tmp
}

#[test]
fn ai_defects_open_passes_when_triaged_and_no_self_triage() {
    let tmp = ai_defects_project("accepted", "released", false);
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "check",
            "ai-defects-open",
            "--format",
            "json",
        ])
        .output()
        .expect("run check ai-defects-open");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
    assert_eq!(
        value["passed"], true,
        "must pass when triage != open. got: {value}"
    );
}

#[test]
fn ai_defects_open_fails_on_open_defect_against_released() {
    let tmp = ai_defects_project("open", "released", false);
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "check",
            "ai-defects-open",
            "--format",
            "json",
        ])
        .output()
        .expect("run check ai-defects-open");
    assert!(
        !output.status.success(),
        "must exit non-zero when open defect links to released artifact"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
    assert_eq!(value["passed"], false);
    assert_eq!(value["summary"]["open_against_released_count"], 1);
    assert_eq!(value["open_against_released"][0]["defect"], "AID-001");
}

#[test]
fn ai_defects_open_fails_on_self_triage_segregation_violation() {
    // Defect triage-status is accepted (Gate 1 passes), but triaged-by ==
    // session invoker — Gate 2 (DPO segregation) must fire.
    let tmp = ai_defects_project("accepted", "draft", true);
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "check",
            "ai-defects-open",
            "--format",
            "json",
        ])
        .output()
        .expect("run check ai-defects-open");
    assert!(
        !output.status.success(),
        "must exit non-zero when triaged-by == session invoker"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
    assert_eq!(value["passed"], false);
    assert_eq!(value["summary"]["self_triaged_count"], 1);
    assert_eq!(value["self_triaged"][0]["triaged_by"], "alice@example.com");
}

// ── rivet supplier (#253 MVP) ───────────────────────────────────────────

/// Build a minimal project with one `external-anchor` artifact and a
/// design-decision that links to it. Used by the supplier smoke tests.
fn supplier_project() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("rivet init");
    assert!(init.status.success(), "init failed: {:?}", init);

    // Append an external anchor + a delegating DD to the requirements file.
    //
    // NB: use a raw string. Plain `"\<newline>..."` literals trigger Rust's
    // whitespace-eating line continuation, which silently strips leading
    // indentation and breaks YAML at column 0.
    let req_path = dir.join("artifacts").join("requirements.yaml");
    let existing = std::fs::read_to_string(&req_path).expect("read requirements");
    let extra = r#"
  - id: ANCHOR-ACME-001
    type: external-anchor
    title: Supplier ACME — SW driver pack
    status: approved
    fields:
      source-of-truth:
        org: acme-electronics
        contract: PO-4711
      expected-derived-types:
        - requirement
      received-status: not-received
      contract-reference: DIA-2026-001
  - id: DD-DELEGATED
    type: design-decision
    title: Delegated to supplier
    status: approved
    links:
      - type: derives-from
        target: ANCHOR-ACME-001
"#;
    std::fs::write(&req_path, format!("{existing}{extra}")).expect("write requirements");
    tmp
}

#[test]
fn supplier_list_text_output() {
    let tmp = supplier_project();
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "supplier",
            "list",
        ])
        .output()
        .expect("run supplier list");

    assert!(
        output.status.success(),
        "supplier list must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("ANCHOR-ACME-001"),
        "list must show the anchor ID, got: {stdout}"
    );
    assert!(
        stdout.contains("not-received"),
        "list must show received-status, got: {stdout}"
    );
}

#[test]
fn supplier_list_json_shape() {
    let tmp = supplier_project();
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "supplier",
            "list",
            "--format",
            "json",
        ])
        .output()
        .expect("run supplier list --format json");

    assert!(output.status.success(), "json must succeed");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
    assert_eq!(value["command"], "supplier list");
    assert_eq!(value["count"], 1);
    assert_eq!(value["anchors"][0]["id"], "ANCHOR-ACME-001");
    assert_eq!(value["anchors"][0]["received_status"], "not-received");
    assert_eq!(value["anchors"][0]["contract_reference"], "DIA-2026-001");
}

#[test]
fn supplier_check_classifies_delegated_dd_as_boundary() {
    let tmp = supplier_project();
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "supplier",
            "check",
            "--format",
            "json",
        ])
        .output()
        .expect("run supplier check");

    assert!(output.status.success(), "check must succeed");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");

    // At least one rule should report DD-DELEGATED as external-boundary.
    let rules = value["rules"].as_array().expect("rules array");
    let saw_boundary = rules.iter().any(|r| {
        r["external_boundary_ids"]
            .as_array()
            .is_some_and(|ids| ids.iter().any(|i| i == "DD-DELEGATED"))
    });
    assert!(
        saw_boundary,
        "DD-DELEGATED must be classified as external_boundary, got: {value}"
    );
}

// ── rivet audit (#127 Phase 2) ─────────────────────────────────────────
// Verifies: REQ-004

/// Initialize a git repo with `git init`, a baseline commit, and then a
/// second commit whose message is `message` authored by `author_email`.
/// Returns (baseline_sha, target_sha) — pass `--since <baseline_sha>` to
/// `rivet audit` so the second commit appears in the range.
fn audit_init_git_repo(
    dir: &std::path::Path,
    message: &str,
    author_email: &str,
) -> (String, String) {
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git command");
        assert!(
            out.status.success(),
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        );
        out
    };

    run(&["init", "-q", "-b", "main"]);
    run(&["config", "user.email", "baseline@example.com"]);
    run(&["config", "user.name", "Baseline"]);
    run(&["config", "commit.gpgsign", "false"]);

    // Baseline commit — guaranteed not AI-authored.
    std::fs::write(dir.join("README.md"), "# audit test\n").expect("write README");
    run(&["add", "README.md"]);
    run(&["commit", "-q", "-m", "chore: baseline"]);
    let baseline_out = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(dir)
        .output()
        .expect("rev-parse baseline");
    let baseline = String::from_utf8_lossy(&baseline_out.stdout)
        .trim()
        .to_string();

    // Target commit — message + author are caller-controlled.
    run(&["config", "user.email", author_email]);
    run(&["config", "user.name", "Audit Test"]);
    std::fs::write(dir.join("file.txt"), "payload\n").expect("write file.txt");
    run(&["add", "file.txt"]);
    run(&["commit", "-q", "-m", message]);
    let target_out = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(dir)
        .output()
        .expect("rev-parse target");
    let target = String::from_utf8_lossy(&target_out.stdout)
        .trim()
        .to_string();

    (baseline, target)
}

/// Write a minimal rivet.yaml + artifact YAML, ready for `rivet audit`.
fn audit_write_project(dir: &std::path::Path, artifacts_yaml: &str) {
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: audit-test\n  version: \"0.1.0\"\n  \
         schemas: [common]\nsources:\n  - path: artifacts\n    \
         format: generic-yaml\n",
    )
    .expect("write rivet.yaml");
    let artifacts_dir = dir.join("artifacts");
    std::fs::create_dir_all(&artifacts_dir).expect("artifacts dir");
    std::fs::write(artifacts_dir.join("sessions.yaml"), artifacts_yaml)
        .expect("write sessions.yaml");
}

/// Gate 1 passes when every AI-authored commit has a matching `ai-session`.
#[test]
fn audit_passes_when_ai_commits_have_matching_sessions() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path();

    let (baseline, target) = audit_init_git_repo(
        dir,
        "feat: do a thing\n\nCo-Authored-By: Claude <noreply@anthropic.com>\n",
        "alice@example.com",
    );
    let short = &target[..7];

    let artifacts = format!(
        "artifacts:\n  - id: AI-SESS-001\n    type: ai-session\n    \
         title: claude session\n    fields:\n      \
         session-id: abc-123\n      model-id: claude-opus-4-7\n      \
         commit-sha: \"{short}\"\n"
    );
    audit_write_project(dir, &artifacts);

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "audit",
            "--since",
            &baseline,
            "--strict",
        ])
        .output()
        .expect("rivet audit");

    assert!(
        out.status.success(),
        "audit must pass; stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("audit: PASS"),
        "expected PASS line; got:\n{stdout}"
    );
}

/// Gate 1 fails (with `--strict`) when an AI-authored commit has no matching
/// `ai-session`. Without `--strict`, the same project must still exit 0 but
/// still print the violation in the report.
#[test]
fn audit_fails_when_ai_commit_has_no_session() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path();

    let (baseline, target) = audit_init_git_repo(
        dir,
        "feat: orphan ai commit\n\nCo-Authored-By: Claude <noreply@anthropic.com>\n",
        "alice@example.com",
    );

    // Project with NO ai-session artifacts.
    audit_write_project(dir, "artifacts: []\n");

    // --strict: must fail.
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "audit",
            "--since",
            &baseline,
            "--strict",
        ])
        .output()
        .expect("rivet audit --strict");
    assert!(
        !out.status.success(),
        "audit --strict must fail when AI commits lack sessions; stdout:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("audit: FAIL"),
        "FAIL banner; got:\n{stdout}"
    );
    assert!(
        stdout.contains(&target[..7]),
        "short SHA listed; got:\n{stdout}"
    );

    // Without --strict: exit 0, but report still printed.
    let lenient = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "audit",
            "--since",
            &baseline,
        ])
        .output()
        .expect("rivet audit");
    assert!(
        lenient.status.success(),
        "no-strict run must exit 0 even with violations"
    );
    let lenient_out = String::from_utf8_lossy(&lenient.stdout);
    assert!(
        lenient_out.contains("audit: FAIL"),
        "lenient run still prints the report; got:\n{lenient_out}"
    );
}

/// Gate 2 fails when an `ai-session.commit-sha` points at a missing or
/// unreachable commit.
#[test]
fn audit_fails_when_session_points_at_missing_commit() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path();

    let (baseline, _target) =
        audit_init_git_repo(dir, "chore: scaffold human\n", "alice@example.com");

    // Session points at a SHA that does NOT exist in the repo.
    let artifacts = "artifacts:\n  - id: AI-SESS-666\n    type: ai-session\n    \
         title: fabricated\n    fields:\n      session-id: zzz\n      \
         model-id: claude-opus-4-7\n      commit-sha: deadbeefdeadbeef\n";
    audit_write_project(dir, artifacts);

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "audit",
            "--since",
            &baseline,
            "--strict",
        ])
        .output()
        .expect("rivet audit --strict");
    assert!(
        !out.status.success(),
        "audit --strict must fail when session points at missing commit"
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("AI-SESS-666"), "session id; got:\n{stdout}");
    assert!(
        stdout.contains("deadbeefdeadbeef"),
        "missing sha listed; got:\n{stdout}"
    );
    assert!(
        stdout.contains("not-found"),
        "reason 'not-found'; got:\n{stdout}"
    );
}

/// JSON envelope shape on a failing project. Verifies the documented keys
/// so downstream CI consumers can rely on them.
#[test]
fn audit_json_envelope_shape_on_failure() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let dir = tmp.path();

    let (baseline, target) = audit_init_git_repo(
        dir,
        "feat: another orphan\n\nCo-Authored-By: Claude <noreply@anthropic.com>\n",
        "alice@example.com",
    );
    audit_write_project(dir, "artifacts: []\n");

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "audit",
            "--since",
            &baseline,
            "--format",
            "json",
        ])
        .output()
        .expect("rivet audit --format json");

    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("audit --format json must emit valid JSON");

    assert_eq!(
        parsed.get("command").and_then(|v| v.as_str()),
        Some("audit"),
        "command field; got: {parsed}"
    );
    assert_eq!(
        parsed.get("passed").and_then(|v| v.as_bool()),
        Some(false),
        "passed=false; got: {parsed}"
    );
    let viol = parsed
        .get("violations")
        .and_then(|v| v.get("ai_commits_without_session"))
        .and_then(|v| v.as_array())
        .expect("violations array present");
    assert_eq!(viol.len(), 1, "one violation; got: {parsed}");
    let entry = &viol[0];
    assert_eq!(
        entry.get("rule").and_then(|v| v.as_str()),
        Some("audit.ai-commit-without-session"),
        "rule key; got: {entry}"
    );
    assert!(
        entry
            .get("commit")
            .and_then(|v| v.as_str())
            .is_some_and(|c| target.starts_with(c)),
        "commit short SHA prefixes full sha; got: {entry}"
    );
    assert_eq!(
        parsed
            .get("summary")
            .and_then(|s| s.get("total_violations"))
            .and_then(|v| v.as_u64()),
        Some(1),
        "summary.total_violations; got: {parsed}"
    );
}

// ── rivet supplier pull (#288 Phase 2) ───────────────────────────────────

/// Build a fresh dev-preset project, append an `external-anchor`
/// whose `cited-source` points to a local fixture, return the temp
/// dir alongside the file path so each test can choose what to
/// stamp/fetch.
fn supplier_pull_project_with_file(
    payload: &[u8],
    stamp_correct_hash: bool,
) -> (tempfile::TempDir, std::path::PathBuf) {
    use sha2::{Digest, Sha256};
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("rivet init");
    assert!(init.status.success(), "init failed: {init:?}");

    // Write the payload at a stable relative path.
    let payload_path = dir.join("suppliers").join("acme.bin");
    std::fs::create_dir_all(payload_path.parent().unwrap()).unwrap();
    std::fs::write(&payload_path, payload).expect("write payload");

    // Compute hash (or pick a wrong one).
    let mut hasher = Sha256::new();
    hasher.update(payload);
    let real_hash = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let stamped = if stamp_correct_hash {
        real_hash.clone()
    } else {
        "0".repeat(64)
    };

    let req_path = dir.join("artifacts").join("requirements.yaml");
    let existing = std::fs::read_to_string(&req_path).expect("read requirements");
    let extra = format!(
        r#"
  - id: ANCHOR-ACME-001
    type: external-anchor
    title: Supplier ACME — bin payload
    status: approved
    fields:
      source-of-truth:
        org: acme-electronics
        contract: PO-4711
      expected-derived-types:
        - requirement
      received-status: not-received
      contract-reference: DIA-2026-001
      cited-source:
        uri: suppliers/acme.bin
        kind: file
        sha256: {stamped}
"#
    );
    std::fs::write(&req_path, format!("{existing}{extra}")).expect("write requirements");
    (tmp, payload_path)
}

/// Happy path: `rivet supplier pull` for a `kind: file` anchor with
/// a correctly stamped sha256 writes the payload + a manifest into
/// `.rivet/supplier-cache/<org>/<contract>/` and exits 0.
///
/// Verifies: REQ-007
#[test]
fn supplier_pull_kind_file_writes_cache_and_manifest() {
    let payload = b"-- supplier payload v1 --";
    let (tmp, _) = supplier_pull_project_with_file(payload, true);
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "supplier",
            "pull",
            "ANCHOR-ACME-001",
            "--format",
            "json",
        ])
        .output()
        .expect("run supplier pull");

    assert!(
        output.status.success(),
        "supplier pull must exit 0. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
    assert_eq!(value["command"], "supplier pull");
    assert_eq!(value["anchor"], "ANCHOR-ACME-001");
    assert_eq!(value["org"], "acme-electronics");
    assert_eq!(value["contract"], "PO-4711");
    assert_eq!(value["kind"], "file");

    // Verify cache files exist under the expected layout.
    let cache = tmp
        .path()
        .join(".rivet")
        .join("supplier-cache")
        .join("acme-electronics")
        .join("PO-4711");
    let payload_path = cache.join("ANCHOR-ACME-001.bin");
    let manifest_path = cache.join("ANCHOR-ACME-001.manifest.yaml");
    assert!(payload_path.exists(), "payload cached at {payload_path:?}");
    assert!(
        manifest_path.exists(),
        "manifest written at {manifest_path:?}"
    );
    let cached_bytes = std::fs::read(&payload_path).unwrap();
    assert_eq!(cached_bytes, payload, "payload bytes must match exactly");
    let manifest = std::fs::read_to_string(&manifest_path).unwrap();
    assert!(
        manifest.contains("source-org: acme-electronics"),
        "manifest must carry source-org, got: {manifest}"
    );
    assert!(
        manifest.contains("source-tool: file"),
        "manifest must carry source-tool, got: {manifest}"
    );
    assert!(
        manifest.contains("anchor: ANCHOR-ACME-001"),
        "manifest must carry anchor, got: {manifest}"
    );
    assert!(
        manifest.contains("source-hash:"),
        "manifest must carry source-hash, got: {manifest}"
    );
}

/// Stamped sha256 that doesn't match the payload bytes refuses to
/// write the cache (the auditor must re-stamp first). The error
/// surfaces on stderr with a `drift` message.
///
/// Verifies: REQ-007
#[test]
fn supplier_pull_refuses_on_sha256_drift() {
    let payload = b"-- supplier payload v1 --";
    let (tmp, _) = supplier_pull_project_with_file(payload, false);
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "supplier",
            "pull",
            "ANCHOR-ACME-001",
        ])
        .output()
        .expect("run supplier pull");

    assert!(
        !output.status.success(),
        "supplier pull must exit non-zero on stamped-hash drift"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("drift") || stderr.contains("sha256"),
        "error should mention sha256 drift, got: {stderr}"
    );
    // No cache should be written.
    let cache = tmp
        .path()
        .join(".rivet")
        .join("supplier-cache")
        .join("acme-electronics")
        .join("PO-4711");
    let payload_path = cache.join("ANCHOR-ACME-001.bin");
    assert!(
        !payload_path.exists(),
        "drift must NOT write a cache entry, but found {payload_path:?}"
    );
}

/// Re-running `rivet supplier pull` with the same source is a no-op
/// on the payload bytes (idempotent) and only refreshes the manifest.
///
/// Verifies: REQ-007
#[test]
fn supplier_pull_idempotent_on_re_run() {
    let payload = b"-- supplier payload v1 --";
    let (tmp, _) = supplier_pull_project_with_file(payload, true);

    let first = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "supplier",
            "pull",
            "ANCHOR-ACME-001",
            "--format",
            "json",
        ])
        .output()
        .expect("first pull");
    assert!(first.status.success(), "first pull must succeed");
    let v1: serde_json::Value =
        serde_json::from_slice(&first.stdout).expect("valid json on first pull");
    assert_eq!(v1["bytes_unchanged"], serde_json::Value::Bool(false));

    let second = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "supplier",
            "pull",
            "ANCHOR-ACME-001",
            "--format",
            "json",
        ])
        .output()
        .expect("second pull");
    assert!(second.status.success(), "second pull must succeed");
    let v2: serde_json::Value =
        serde_json::from_slice(&second.stdout).expect("valid json on second pull");
    assert_eq!(
        v2["bytes_unchanged"],
        serde_json::Value::Bool(true),
        "re-pull with identical bytes must report bytes_unchanged=true"
    );
}

/// REQ-068 regression: `rivet supplier pull` is the authorisation
/// point for supplier bytes. After a first pull stamps the cache with
/// sha256 X, mutating the supplier file so it hashes to Y must make a
/// flagless re-pull refuse — exit non-zero with an error naming both
/// X and Y plus the supplier identity (org + contract), and leaving
/// the cache untouched. Re-running with `--accept-drift` is the
/// explicit auditor authorisation path: it exits 0 and overwrites the
/// cache with the new bytes.
///
/// Verifies: REQ-068
#[test]
fn supplier_pull_refuses_on_sha256_drift_without_accept_flag() {
    use sha2::{Digest, Sha256};

    let payload_v1 = b"-- supplier payload v1 --";
    let (tmp, payload_path) = supplier_pull_project_with_file(payload_v1, true);
    let project = tmp.path().to_str().unwrap().to_string();

    // First pull: establishes the cache + manifest stamped to hash X.
    let first = Command::new(rivet_bin())
        .args([
            "--project",
            &project,
            "supplier",
            "pull",
            "ANCHOR-ACME-001",
            "--format",
            "json",
        ])
        .output()
        .expect("first pull");
    assert!(
        first.status.success(),
        "first pull must succeed. stderr: {}",
        String::from_utf8_lossy(&first.stderr)
    );

    let cache = tmp
        .path()
        .join(".rivet")
        .join("supplier-cache")
        .join("acme-electronics")
        .join("PO-4711");
    let cached_payload = cache.join("ANCHOR-ACME-001.bin");
    assert_eq!(
        std::fs::read(&cached_payload).unwrap(),
        payload_v1,
        "first pull caches v1 bytes"
    );

    let mut h1 = Sha256::new();
    h1.update(payload_v1);
    let hash_x = h1
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();

    // Mutate the supplier file so its bytes now hash to Y != X.
    let payload_v2 = b"-- supplier payload v2 (revised by supplier) --";
    std::fs::write(&payload_path, payload_v2).expect("mutate supplier file");
    let mut h2 = Sha256::new();
    h2.update(payload_v2);
    let hash_y = h2
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    assert_ne!(hash_x, hash_y, "sanity: the mutation must change the hash");

    // Flagless re-pull: must refuse and name both hashes + identity.
    let drift = Command::new(rivet_bin())
        .args(["--project", &project, "supplier", "pull", "ANCHOR-ACME-001"])
        .output()
        .expect("drift pull");
    assert!(
        !drift.status.success(),
        "pull on sha256 drift must exit non-zero without --accept-drift"
    );
    let stderr = String::from_utf8_lossy(&drift.stderr);
    assert!(
        stderr.contains(&hash_x),
        "drift error must name the prior sha256 X ({hash_x}), got: {stderr}"
    );
    assert!(
        stderr.contains(&hash_y),
        "drift error must name the new sha256 Y ({hash_y}), got: {stderr}"
    );
    assert!(
        stderr.contains("acme-electronics") && stderr.contains("PO-4711"),
        "drift error must name the supplier identity (org + contract), got: {stderr}"
    );
    // The refusal must NOT overwrite the cache.
    assert_eq!(
        std::fs::read(&cached_payload).unwrap(),
        payload_v1,
        "a refused drift pull must leave the cache untouched"
    );

    // `--accept-drift`: explicit auditor authorisation → exit 0,
    // cache overwritten with the new bytes.
    let accepted = Command::new(rivet_bin())
        .args([
            "--project",
            &project,
            "supplier",
            "pull",
            "ANCHOR-ACME-001",
            "--accept-drift",
            "--format",
            "json",
        ])
        .output()
        .expect("accept-drift pull");
    assert!(
        accepted.status.success(),
        "pull --accept-drift must exit 0. stderr: {}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    let v: serde_json::Value =
        serde_json::from_slice(&accepted.stdout).expect("valid json on accept-drift pull");
    assert_eq!(v["drift_accepted"], serde_json::Value::Bool(true));
    assert_eq!(v["source_hash"], hash_y);
    assert_eq!(
        std::fs::read(&cached_payload).unwrap(),
        payload_v2,
        "accept-drift pull must overwrite the cache with the new bytes"
    );

    // The anchor must be re-stamped to Y so a subsequent re-pull of
    // the SAME bytes is idempotent (not a fresh drift).
    let re_pull = Command::new(rivet_bin())
        .args([
            "--project",
            &project,
            "supplier",
            "pull",
            "ANCHOR-ACME-001",
            "--format",
            "json",
        ])
        .output()
        .expect("idempotent re-pull after accept-drift");
    assert!(
        re_pull.status.success(),
        "re-pull of identical accepted bytes must exit 0. stderr: {}",
        String::from_utf8_lossy(&re_pull.stderr)
    );
}

/// `kind: reqif` end-to-end: minimal well-formed ReqIF in the
/// project, anchored cited-source, hash agrees → cache layout
/// shows `.reqif` extension and `source-tool: reqif-1.2`.
///
/// Verifies: REQ-007
#[test]
fn supplier_pull_kind_reqif_writes_reqif_extension() {
    use sha2::{Digest, Sha256};
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();

    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("rivet init");
    assert!(init.status.success(), "init failed: {init:?}");

    let reqif_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<REQ-IF xmlns="http://www.omg.org/spec/ReqIF/20110401/reqif.xsd">
  <THE-HEADER>
    <REQ-IF-HEADER IDENTIFIER="hdr-1">
      <SOURCE-TOOL-ID>supplier-tool</SOURCE-TOOL-ID>
      <TITLE>Supplier delivery</TITLE>
    </REQ-IF-HEADER>
  </THE-HEADER>
  <CORE-CONTENT>
    <REQ-IF-CONTENT>
      <DATATYPES />
      <SPEC-TYPES />
      <SPEC-OBJECTS />
      <SPEC-RELATIONS />
      <SPECIFICATIONS />
    </REQ-IF-CONTENT>
  </CORE-CONTENT>
</REQ-IF>
"#;
    let payload_path = dir.join("suppliers").join("acme.reqif");
    std::fs::create_dir_all(payload_path.parent().unwrap()).unwrap();
    std::fs::write(&payload_path, reqif_xml).expect("write reqif");
    let mut hasher = Sha256::new();
    hasher.update(reqif_xml.as_bytes());
    let stamped = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();

    let req_path = dir.join("artifacts").join("requirements.yaml");
    let existing = std::fs::read_to_string(&req_path).expect("read requirements");
    let extra = format!(
        r#"
  - id: ANCHOR-REQIF-001
    type: external-anchor
    title: Supplier ACME — reqif payload
    status: approved
    fields:
      source-of-truth:
        org: acme-electronics
        contract: PO-9000
      expected-derived-types:
        - requirement
      received-status: received-as-reqif
      cited-source:
        uri: suppliers/acme.reqif
        kind: reqif
        sha256: {stamped}
"#
    );
    std::fs::write(&req_path, format!("{existing}{extra}")).expect("write requirements");

    let output = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "supplier",
            "pull",
            "ANCHOR-REQIF-001",
            "--format",
            "json",
        ])
        .output()
        .expect("run supplier pull");
    assert!(
        output.status.success(),
        "kind: reqif pull must succeed. stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(v["kind"], "reqif");

    let cache = dir
        .join(".rivet")
        .join("supplier-cache")
        .join("acme-electronics")
        .join("PO-9000");
    let payload_in_cache = cache.join("ANCHOR-REQIF-001.reqif");
    assert!(payload_in_cache.exists(), "cache must hold .reqif file");
    let manifest = std::fs::read_to_string(cache.join("ANCHOR-REQIF-001.manifest.yaml")).unwrap();
    assert!(
        manifest.contains("source-tool: reqif-1.2"),
        "manifest must mark source-tool as reqif-1.2, got: {manifest}"
    );
}

/// Non-existent anchor ID fails with a clear "no artifact" error.
///
/// Verifies: REQ-007
#[test]
fn supplier_pull_unknown_anchor_errors() {
    let tmp = supplier_project();
    let output = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "supplier",
            "pull",
            "ANCHOR-DOES-NOT-EXIST",
        ])
        .output()
        .expect("run supplier pull");

    assert!(
        !output.status.success(),
        "unknown anchor must exit non-zero"
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("ANCHOR-DOES-NOT-EXIST"),
        "error must name the missing anchor, got: {stderr}"
    );
}

/// #353: `--quiet` suppresses the WARN-level log preamble (e.g. the externals
/// "could not load" notice) while leaving the command's stdout and
/// hard-error reporting intact.
// rivet: partially-verifies REQ-151
#[test]
fn quiet_suppresses_warn_preamble() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let root = tmp.path();
    std::fs::create_dir_all(root.join("artifacts")).unwrap();
    // A bad external path triggers a deterministic WARN ("could not load
    // externals: …") at default log level.
    std::fs::write(
        root.join("rivet.yaml"),
        "project:\n  name: t\n  version: \"0.1.0\"\n  schemas:\n    - common\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n\
         externals:\n  missing:\n    path: /nonexistent/path/xyz\n    prefix: missing\n",
    )
    .unwrap();
    std::fs::write(
        root.join("artifacts").join("reqs.yaml"),
        "artifacts:\n  - id: REQ-1\n    type: requirement\n    title: A\n    status: draft\n",
    )
    .unwrap();

    let run = |quiet: bool| {
        let mut args = vec!["--project", root.to_str().unwrap()];
        if quiet {
            args.push("--quiet");
        }
        args.push("list");
        Command::new(rivet_bin())
            .args(&args)
            .output()
            .expect("rivet list")
    };

    let default = run(false);
    let quiet = run(true);
    assert!(default.status.success() && quiet.status.success());

    let default_err = String::from_utf8_lossy(&default.stderr);
    let quiet_err = String::from_utf8_lossy(&quiet.stderr);
    assert!(
        default_err.contains("WARN"),
        "default run should emit the WARN preamble; got: {default_err}"
    );
    assert!(
        !quiet_err.contains("WARN"),
        "--quiet must suppress WARN-level logs; got: {quiet_err}"
    );
    // stdout is unaffected — the artifact still lists.
    assert!(
        String::from_utf8_lossy(&quiet.stdout).contains("REQ-1"),
        "--quiet must not alter stdout"
    );
}

/// #403: `rivet impact --since <ref>` must report only genuinely-changed
/// artifacts, not the whole corpus. Regression for the bespoke baseline parser
/// that diverged from the live loader and flagged hundreds of unchanged
/// artifacts as added/changed. Here REQ-2 is untouched and must NOT appear.
// rivet: verifies REQ-153
#[test]
fn impact_since_reports_only_real_changes() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let git = |args: &[&str]| {
        let o = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git");
        assert!(
            o.status.success(),
            "git {:?}: {}",
            args,
            String::from_utf8_lossy(&o.stderr)
        );
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.email", "t@example.com"]);
    git(&["config", "user.name", "T"]);
    git(&["config", "commit.gpgsign", "false"]);
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: t\n  version: \"0.1.0\"\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    let reqs = dir.join("artifacts").join("reqs.yaml");
    // Baseline: REQ-1, REQ-2.
    std::fs::write(
        &reqs,
        "artifacts:\n  - id: REQ-1\n    type: requirement\n    title: One\n    status: draft\n  \
         - id: REQ-2\n    type: requirement\n    title: Two\n    status: draft\n",
    )
    .unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "baseline"]);

    // Change: REQ-1 title edited, REQ-3 added; REQ-2 untouched.
    std::fs::write(
        &reqs,
        "artifacts:\n  - id: REQ-1\n    type: requirement\n    title: One CHANGED\n    status: draft\n  \
         - id: REQ-2\n    type: requirement\n    title: Two\n    status: draft\n  \
         - id: REQ-3\n    type: requirement\n    title: Three\n    status: draft\n",
    )
    .unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "change"]);

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "impact",
            "--since",
            "HEAD~1",
            "--format",
            "json",
        ])
        .output()
        .expect("rivet impact");
    assert!(
        out.status.success(),
        "impact exit: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).expect("impact JSON");

    let changed: Vec<&str> = v["changed"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["id"].as_str())
        .collect();
    let added: Vec<&str> = v["added"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|a| a.as_str())
        .collect();
    // Exactly the real edit + the real add — and the untouched REQ-2 absent.
    assert_eq!(
        changed,
        vec!["REQ-1"],
        "only REQ-1 changed; got {changed:?}"
    );
    assert_eq!(added, vec!["REQ-3"], "only REQ-3 added; got {added:?}");
    assert!(
        !changed.contains(&"REQ-2") && !added.contains(&"REQ-2"),
        "unchanged REQ-2 must not appear"
    );
}

/// REQ-154 / #353: a `generic-yaml` source file with a valid `artifacts:`
/// list plus one unknown top-level key is dropped whole. `rivet list` (and
/// `stats`) must then print a loud "source(s) skipped" block to stderr
/// instead of silently returning a smaller graph — while a clean project
/// emits no such block.
// rivet: verifies REQ-154
#[test]
fn list_reports_parse_error_skipped_sources() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: t\n  version: \"0.1.0\"\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    let reqs = dir.join("artifacts").join("reqs.yaml");

    // A stray top-level key alongside a valid `artifacts:` list — the whole
    // file is dropped from the graph.
    std::fs::write(
        &reqs,
        "loss-coverage:\n  - foo\nartifacts:\n  - id: REQ-1\n    type: requirement\n    \
         title: One\n    status: draft\n",
    )
    .unwrap();

    let run = |sub: &str| {
        Command::new(rivet_bin())
            .args(["--project", dir.to_str().unwrap(), sub])
            .output()
            .expect("rivet")
    };

    let list = run("list");
    assert!(list.status.success(), "list must still exit 0");
    let list_err = String::from_utf8_lossy(&list.stderr);
    assert!(
        list_err.contains("source(s) skipped") && list_err.contains("reqs.yaml"),
        "list must loudly name the dropped source; stderr: {list_err}"
    );

    let stats = run("stats");
    let stats_err = String::from_utf8_lossy(&stats.stderr);
    assert!(
        stats_err.contains("source(s) skipped") && stats_err.contains("reqs.yaml"),
        "stats must loudly name the dropped source; stderr: {stats_err}"
    );

    // Clean case: a well-formed file emits no skip block.
    std::fs::write(
        &reqs,
        "artifacts:\n  - id: REQ-1\n    type: requirement\n    title: One\n    status: draft\n",
    )
    .unwrap();
    let clean = run("list");
    assert!(clean.status.success());
    let clean_err = String::from_utf8_lossy(&clean.stderr);
    assert!(
        !clean_err.contains("source(s) skipped"),
        "a clean project must not emit a skip block; stderr: {clean_err}"
    );
}

/// REQ-157 / #406: `rivet validate` must emit the per-file `skipping <file>`
/// WARN exactly ONCE for a malformed `generic-yaml` source — it used to print
/// twice (once from `ProjectContext::load`, once from the duplicate-id
/// re-scan). The hard `artifact-parse-error` ERROR must still fire (FAIL).
// rivet: verifies REQ-157
// rivet: partially-verifies REQ-139
#[test]
fn validate_emits_single_skip_warn_for_malformed_source() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: t\n  version: \"0.1.0\"\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    // Valid `artifacts:` list plus a stray top-level key -> whole file is a
    // ParseError skip.
    std::fs::write(
        dir.join("artifacts").join("reqs.yaml"),
        "loss-coverage:\n  - foo\nartifacts:\n  - id: REQ-1\n    type: requirement\n    \
         title: One\n    status: draft\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["--project", dir.to_str().unwrap(), "validate"])
        .output()
        .expect("rivet validate");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    let skip_warns = combined
        .lines()
        .filter(|l| l.contains("skipping") && l.contains("reqs.yaml"))
        .count();
    assert_eq!(
        skip_warns, 1,
        "the per-file skip WARN must print exactly once (was 2); output:\n{combined}"
    );
    assert!(
        combined.contains("failed to parse"),
        "the hard artifact-parse-error ERROR must still fire; output:\n{combined}"
    );
    assert!(
        !out.status.success(),
        "validate must FAIL on a malformed artifact source"
    );
}

/// #559: `rivet verify <REQ>` advances an implemented requirement to `verified`
/// when a verifying source-marker (`// rivet: verifies <ID>`) exists, and
/// refuses when there's no evidence.
#[test]
fn verify_advances_on_marker_evidence_and_refuses_without() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    let run = |args: &[&str]| {
        Command::new(rivet_bin())
            .args(["--project", dirs])
            .args(args)
            .output()
            .expect("run rivet")
    };
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        "artifacts:\n  - id: REQ-9\n    type: requirement\n    title: T\n    status: implemented\n  - id: REQ-8\n    type: requirement\n    title: U\n    status: implemented\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(
        dir.join("tests/t.rs"),
        "// rivet: verifies REQ-9\nfn t() {}\n",
    )
    .unwrap();

    // REQ-9 has a marker -> verify advances it.
    let ok = run(&["verify", "REQ-9"]);
    assert!(
        ok.status.success(),
        "verify REQ-9 must succeed with marker evidence; stderr: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    let reqs = std::fs::read_to_string(dir.join("artifacts/reqs.yaml")).unwrap();
    assert!(
        reqs.contains("id: REQ-9") && reqs.contains("status: verified"),
        "REQ-9 must now be verified; got:\n{reqs}"
    );

    // REQ-8 has no evidence -> verify refuses (non-zero).
    let no = run(&["verify", "REQ-8"]);
    assert!(
        !no.status.success(),
        "verify REQ-8 must refuse without evidence"
    );
    assert!(
        String::from_utf8_lossy(&no.stderr).contains("no verifying evidence"),
        "refusal must explain the missing evidence"
    );
}

/// #1037 suggestion 3: `verify --dry-run` reports the evidence and the
/// would-be change but writes nothing; a refusal still exits non-zero.
///
/// rivet: verifies REQ-404
#[test]
fn verify_dry_run_reports_without_writing() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    let run = |args: &[&str]| {
        Command::new(rivet_bin())
            .args(["--project", dirs])
            .args(args)
            .output()
            .expect("run rivet")
    };
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    let reqs = "artifacts:\n  - id: REQ-9\n    type: requirement\n    title: T\n    status: implemented\n  - id: REQ-8\n    type: requirement\n    title: U\n    status: implemented\n";
    std::fs::write(dir.join("artifacts/reqs.yaml"), reqs).unwrap();
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(
        dir.join("tests/t.rs"),
        "// rivet: verifies REQ-9\nfn t() {}\n",
    )
    .unwrap();

    let ok = run(&["verify", "REQ-9", "--dry-run"]);
    let stdout = String::from_utf8_lossy(&ok.stdout);
    assert!(
        ok.status.success(),
        "a dry run with evidence exits 0; stderr: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert!(
        stdout.contains("dry run: REQ-9 would be advanced implemented -> verified"),
        "the dry run must say what it would do; stdout: {stdout}"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("artifacts/reqs.yaml")).unwrap(),
        reqs,
        "a dry run must not write"
    );

    let no = run(&["verify", "REQ-8", "--dry-run"]);
    assert!(
        !no.status.success(),
        "a dry run without evidence still refuses"
    );
    assert!(
        String::from_utf8_lossy(&no.stderr).contains("no verifying evidence"),
        "the refusal is the same as a real run"
    );
}

/// #1037: a `verifies` link counts as evidence only when the verifying
/// artifact is itself verified (or released/accepted). Reproduces the meld
/// case — the requirement's only verifier is `implemented` — and checks that
/// `verify` refuses it, names the weak link with its status, and leaves the
/// requirement unchanged; then that the same link counts once its source is
/// verified, and that the output names the evidence instead of counting it.
///
/// rivet: verifies REQ-404
#[test]
fn verify_counts_a_link_only_from_a_verified_artifact() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    let run = |args: &[&str]| {
        Command::new(rivet_bin())
            .args(["--project", dirs])
            .args(args)
            .output()
            .expect("run rivet")
    };
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    let write = |ver_status: &str| {
        std::fs::write(
            dir.join("artifacts/reqs.yaml"),
            format!(
                "artifacts:\n  - id: REQ-1\n    type: requirement\n    title: T\n    status: implemented\n  - id: VER-1\n    type: verification\n    title: V\n    status: {ver_status}\n    links:\n      - type: verifies\n        target: REQ-1\n"
            ),
        )
        .unwrap();
    };

    // The only verifier is implemented: refuse, name it, change nothing.
    write("implemented");
    let weak = run(&["verify", "REQ-1"]);
    let stderr = String::from_utf8_lossy(&weak.stderr);
    assert!(
        !weak.status.success(),
        "a link from an implemented artifact must not verify REQ-1; stdout: {}",
        String::from_utf8_lossy(&weak.stdout)
    );
    assert!(
        stderr
            .contains("every artifact that verifies it is unverified itself: VER-1 (implemented)"),
        "the refusal must name the weak link and its status; stderr: {stderr}"
    );
    let reqs = std::fs::read_to_string(dir.join("artifacts/reqs.yaml")).unwrap();
    assert!(
        reqs.contains("id: REQ-1\n    type: requirement\n    title: T\n    status: implemented"),
        "REQ-1 must stay implemented; got:\n{reqs}"
    );

    // The verifier is verified: the same link now counts, named with its status.
    write("verified");
    let ok = run(&["verify", "REQ-1"]);
    let stdout = String::from_utf8_lossy(&ok.stdout);
    assert!(
        ok.status.success(),
        "a link from a verified artifact must verify REQ-1; stderr: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
    assert!(
        stdout.contains("evidence: verified by VER-1 (verified)"),
        "the output must name the evidence; stdout: {stdout}"
    );
    let reqs = std::fs::read_to_string(dir.join("artifacts/reqs.yaml")).unwrap();
    assert!(
        reqs.contains("id: REQ-1\n    type: requirement\n    title: T\n    status: verified"),
        "REQ-1 must now be verified; got:\n{reqs}"
    );
}

/// #574: in a cargo WORKSPACE layout — no `./src` or `./tests` at the project
/// root, crates live in `<member>/src/` — `rivet verify <ID>` must still find
/// `// rivet: verifies <ID>` markers by DEFAULT (the project-root fallback
/// scan), without an explicit `--scan`. Guards the fallback so a future
/// refactor cannot silently reintroduce #574.
///
/// rivet: verifies REQ-226
#[test]
fn verify_default_scan_finds_markers_in_workspace_member_crate() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        "artifacts:\n  - id: REQ-9\n    type: requirement\n    title: T\n    status: implemented\n",
    )
    .unwrap();
    // Workspace shape: the marker lives in a member crate's src/, NOT in a
    // root ./src or ./tests (which a workspace root does not have).
    std::fs::create_dir_all(dir.join("member-crate/src")).unwrap();
    std::fs::write(
        dir.join("member-crate/src/lib.rs"),
        "// rivet: verifies REQ-9\nfn t() {}\n",
    )
    .unwrap();
    // Guard the test premise: there is no root ./src or ./tests to scan.
    assert!(!dir.join("src").exists(), "premise: no root ./src");
    assert!(!dir.join("tests").exists(), "premise: no root ./tests");

    // Default scan (no --scan) must discover the member-crate marker.
    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "verify", "REQ-9"])
        .output()
        .expect("run rivet verify");
    assert!(
        out.status.success(),
        "verify must find the workspace member-crate marker by default (#574); stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let reqs = std::fs::read_to_string(dir.join("artifacts/reqs.yaml")).unwrap();
    assert!(
        reqs.contains("status: verified"),
        "REQ-9 must be advanced to verified via the default workspace scan; got:\n{reqs}"
    );
}

/// #516: the first-class `release:` field must round-trip end-to-end through the
/// real loader without data loss — load from YAML, query via `(= release …)`,
/// set via `modify --set-release`, and keep sibling artifacts intact. Guards
/// against the silent-drop class of bug (e.g. the rowan-yaml loader, where a
/// missed field extraction makes the value vanish on load — REQ-091 history).
///
/// rivet: verifies REQ-010
#[test]
fn release_field_loads_sets_and_filters_without_loss() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    let run = |args: &[&str]| {
        Command::new(rivet_bin())
            .args(["--project", dirs])
            .args(args)
            .output()
            .expect("run rivet")
    };
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        "artifacts:\n  \
         - id: REQ-9\n    type: requirement\n    title: T\n    status: implemented\n    release: v0.21.0\n  \
         - id: REQ-8\n    type: requirement\n    title: U\n    status: draft\n",
    )
    .unwrap();

    // 1) `release:` survives the load — filter by it returns REQ-9. (If the
    //    loader dropped it, resolve would yield "" and this would not match.)
    let f = run(&[
        "list",
        "--filter",
        "(= release \"v0.21.0\")",
        "--format",
        "json",
    ]);
    let out = String::from_utf8_lossy(&f.stdout);
    assert!(
        out.contains("REQ-9") && !out.contains("REQ-8"),
        "release must load and be filterable; got:\n{out}"
    );

    // 2) set release on the sibling, then confirm round-trip + no data loss.
    let m = run(&["modify", "REQ-8", "--set-release", "v0.21.0"]);
    assert!(
        m.status.success(),
        "modify --set-release must succeed; stderr: {}",
        String::from_utf8_lossy(&m.stderr)
    );
    let reqs = std::fs::read_to_string(dir.join("artifacts/reqs.yaml")).unwrap();
    assert!(
        reqs.contains("id: REQ-9") && reqs.contains("id: REQ-8"),
        "both artifacts must remain after the edit; got:\n{reqs}"
    );
    assert!(
        reqs.contains("release: v0.21.0"),
        "the set release must be written; got:\n{reqs}"
    );

    // 3) both artifacts now scoped to the release.
    let f2 = run(&[
        "list",
        "--filter",
        "(= release \"v0.21.0\")",
        "--format",
        "json",
    ]);
    let out2 = String::from_utf8_lossy(&f2.stdout);
    assert!(
        out2.contains("REQ-9") && out2.contains("REQ-8"),
        "both artifacts must now be in release v0.21.0; got:\n{out2}"
    );

    // 4) the project still validates (file is not corrupted).
    assert!(
        run(&["validate"]).status.success(),
        "project must still validate after release edits"
    );
}

/// REQ-232 (#516): `rivet list --release <ver>` is the release-planning view —
/// it keeps only artifacts scoped to that release and composes with the other
/// filters. Sugar for `--filter '(= release "<ver>")'`.
///
/// rivet: verifies REQ-232
#[test]
fn list_release_flag_filters_by_release_scope() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        "artifacts:\n  \
         - id: REQ-9\n    type: requirement\n    title: A\n    status: draft\n    release: v1.0.0\n  \
         - id: REQ-8\n    type: requirement\n    title: B\n    status: draft\n    release: v2.0.0\n  \
         - id: REQ-7\n    type: requirement\n    title: C\n    status: draft\n",
    )
    .unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(rivet_bin())
            .args(["--project", dirs])
            .args(args)
            .output()
            .expect("run rivet");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };

    // --release keeps only the matching artifact.
    let v1 = run(&["list", "--release", "v1.0.0", "--format", "json"]);
    assert!(
        v1.contains("REQ-9") && !v1.contains("REQ-8") && !v1.contains("REQ-7"),
        "--release v1.0.0 must keep only REQ-9; got:\n{v1}"
    );

    // Unassigned artifacts (no release) are excluded.
    let v2 = run(&["list", "--release", "v2.0.0", "--format", "json"]);
    assert!(
        v2.contains("REQ-8") && !v2.contains("REQ-7"),
        "--release v2.0.0 must keep only REQ-8; got:\n{v2}"
    );

    // Composes with --status (REQ-9 is draft → still matches).
    let combined = run(&[
        "list",
        "--release",
        "v1.0.0",
        "--status",
        "draft",
        "--format",
        "json",
    ]);
    assert!(
        combined.contains("REQ-9"),
        "--release must compose with --status; got:\n{combined}"
    );

    // Unknown release → empty.
    let none = run(&["list", "--release", "v9.9.9", "--format", "json"]);
    assert!(
        !none.contains("REQ-"),
        "an unknown release must list nothing; got:\n{none}"
    );
}

/// REQ-233 (#516): `rivet release status <ver>` reports the readiness burn-down
/// — the not-yet-verified set — and exits non-zero while the release is not
/// cuttable, zero once every scoped artifact is verified/accepted.
///
/// rivet: verifies REQ-233
// rivet: verifies REQ-370
#[test]
fn release_list_enumerates_every_label_in_version_order() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    // `init --preset dev` scaffolds example artifacts that also carry no
    // release; drop them so `unscoped_unstarted` can be asserted EXACTLY
    // rather than with a `>= 1` that would pass however the scaffold changes.
    for entry in std::fs::read_dir(dir.join("artifacts"))
        .expect("artifacts dir")
        .flatten()
    {
        if entry.path().extension().is_some_and(|e| e == "yaml") {
            std::fs::remove_file(entry.path()).expect("remove scaffold artifact");
        }
    }
    let reqs = dir.join("artifacts/reqs.yaml");
    // The labels are written in an order that is WRONG under every ordering
    // this test rejects, so a degenerate `version_key` cannot pass by luck.
    // `by_release` is a BTreeMap and `sort_by` is stable, so if the key
    // function collapses (constant, None, or a dropped component) the labels
    // fall back to the BTreeMap's STRING order — which the chain below
    // rejects. That covers major (v1.0.0), minor (v0.9.x vs v0.10.0), patch
    // (v0.9.2 vs v0.9.10), the `v` prefix strip, and the too-many-components
    // guard (v1.2.3.4 is not a version and must join `backlog` at the end).
    std::fs::write(
        &reqs,
        "artifacts:\n  \
         - id: REQ-1\n    type: requirement\n    title: A\n    status: verified\n    release: v1.0.0\n  \
         - id: REQ-2\n    type: requirement\n    title: B\n    status: verified\n    release: v0.10.0\n  \
         - id: REQ-3\n    type: requirement\n    title: C\n    status: proposed\n    release: v0.10.0\n  \
         - id: REQ-4\n    type: requirement\n    title: D\n    status: verified\n    release: v0.9.10\n  \
         - id: REQ-5\n    type: requirement\n    title: E\n    status: draft\n    release: backlog\n  \
         - id: REQ-6\n    type: requirement\n    title: F\n    status: verified\n    release: v0.9.2\n  \
         - id: REQ-7\n    type: requirement\n    title: G\n    status: verified\n    release: v0.9.0\n  \
         - id: REQ-8\n    type: requirement\n    title: H\n    status: verified\n    release: v1.2.3.4\n  \
         - id: REQ-9\n    type: requirement\n    title: I\n    status: draft\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "release", "list"])
        .output()
        .expect("release list");
    assert!(out.status.success(), "release list must exit zero");
    let text = String::from_utf8_lossy(&out.stdout);

    let at = |needle: &str| {
        text.find(needle)
            .unwrap_or_else(|| panic!("no row for {needle}:\n{text}"))
    };
    // One chain, each link falsifying a different component of the key.
    assert!(
        at("v0.9.0") < at("v0.9.2"),
        "patch order: v0.9.0 must precede v0.9.2:\n{text}"
    );
    assert!(
        at("v0.9.2") < at("v0.9.10"),
        "patch is NUMERIC: v0.9.2 must precede v0.9.10 (a string sort inverts these):\n{text}"
    );
    assert!(
        at("v0.9.10") < at("v0.10.0"),
        "minor is NUMERIC: v0.9.10 must precede v0.10.0 (a string sort inverts these):\n{text}"
    );
    assert!(
        at("v0.10.0") < at("v1.0.0"),
        "major order: v0.10.0 must precede v1.0.0:\n{text}"
    );
    assert!(
        at("v1.0.0") < at("backlog"),
        "a label that is not a version sorts last:\n{text}"
    );
    assert!(
        at("backlog") < at("v1.2.3.4"),
        "v1.2.3.4 has too many components to be a version, so it joins the \
         non-version group and sorts by string after `backlog`:\n{text}"
    );
    assert!(
        text.contains("cuttable"),
        "each row must carry a readiness state:\n{text}"
    );
    assert!(
        text.contains("carry NO release"),
        "unscoped draft/proposed work must be reported, not silently omitted:\n{text}"
    );

    // The JSON form is what a script consumes, so it must carry the same facts.
    let json_out = Command::new(rivet_bin())
        .args(["--project", dirs, "release", "list", "--format", "json"])
        .output()
        .expect("release list json");
    let v: serde_json::Value =
        serde_json::from_slice(&json_out.stdout).expect("release list --format json emits JSON");
    let rels = v["releases"].as_array().expect("releases array");
    let order: Vec<&str> = rels
        .iter()
        .map(|r| r["release"].as_str().unwrap())
        .collect();
    assert_eq!(
        order,
        vec![
            "v0.9.0", "v0.9.2", "v0.9.10", "v0.10.0", "v1.0.0", "backlog", "v1.2.3.4"
        ],
        "the JSON form carries the same order as the table"
    );
    assert_eq!(
        rels[0]["cuttable"], true,
        "v0.9.0 holds one verified artifact"
    );
    assert_eq!(rels[3]["release"], "v0.10.0");
    assert_eq!(rels[3]["total"], 2);
    assert_eq!(rels[3]["ready"], 1);
    assert_eq!(
        rels[3]["cuttable"], false,
        "one of the two is still proposed"
    );
    assert_eq!(v["unscoped_unstarted"], 1, "REQ-9 carries no release");
}

#[test]
fn release_status_reports_burn_down_and_exit_code() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    let reqs = dir.join("artifacts/reqs.yaml");
    // Two in v1.0.0: one verified, one still proposed → not cuttable.
    std::fs::write(
        &reqs,
        "artifacts:\n  \
         - id: REQ-9\n    type: requirement\n    title: A\n    status: verified\n    release: v1.0.0\n  \
         - id: REQ-8\n    type: requirement\n    title: B\n    status: proposed\n    release: v1.0.0\n",
    )
    .unwrap();

    let status = Command::new(rivet_bin())
        .args(["--project", dirs, "release", "status", "v1.0.0"])
        .output()
        .expect("release status");
    let out = String::from_utf8_lossy(&status.stdout);
    assert!(
        out.contains("REQ-8") && out.contains("NOT cuttable"),
        "must list the not-yet-verified artifact and flag not-cuttable; got:\n{out}"
    );
    assert!(
        !status.status.success(),
        "must exit non-zero while the release is not cuttable (so CI can gate)"
    );

    // Verify REQ-8 → now everything is done → cuttable, exit zero.
    std::fs::write(
        &reqs,
        "artifacts:\n  \
         - id: REQ-9\n    type: requirement\n    title: A\n    status: verified\n    release: v1.0.0\n  \
         - id: REQ-8\n    type: requirement\n    title: B\n    status: verified\n    release: v1.0.0\n",
    )
    .unwrap();
    let status2 = Command::new(rivet_bin())
        .args(["--project", dirs, "release", "status", "v1.0.0"])
        .output()
        .expect("release status");
    assert!(
        status2.status.success(),
        "must exit zero once every scoped artifact is verified; stdout:\n{}",
        String::from_utf8_lossy(&status2.stdout)
    );
    assert!(
        String::from_utf8_lossy(&status2.stdout).contains("Cuttable"),
        "must report the release as cuttable"
    );
}

/// #628: an EMPTY release scope (a version nobody has assigned artifacts to,
/// or — most commonly — a mistyped version) must NOT report as cuttable. A
/// `rivet release status vX.Y.Z || fail` CI gate must not green on "ship a
/// release containing nothing".
///
/// rivet: verifies REQ-234
#[test]
fn release_status_empty_scope_is_not_cuttable() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    // One artifact, scoped to v1.0.0 — NOT to the version we query below.
    let reqs = dir.join("artifacts/reqs.yaml");
    std::fs::write(
        &reqs,
        "artifacts:\n  \
         - id: REQ-9\n    type: requirement\n    title: A\n    status: verified\n    release: v1.0.0\n",
    )
    .unwrap();

    // A version nobody scoped: empty scope must be non-zero (text + json).
    let status = Command::new(rivet_bin())
        .args(["--project", dirs, "release", "status", "v2.0.0"])
        .output()
        .expect("release status");
    assert!(
        !status.status.success(),
        "empty scope must exit non-zero so a CI gate can't green a typo'd/empty release; stdout:\n{}",
        String::from_utf8_lossy(&status.stdout)
    );

    let json = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "release",
            "status",
            "v2.0.0",
            "--format",
            "json",
        ])
        .output()
        .expect("release status json");
    let v: serde_json::Value =
        serde_json::from_slice(&json.stdout).expect("json output must parse");
    assert_eq!(v["total"], 0, "no artifacts should be scoped to v2.0.0");
    assert_eq!(
        v["cuttable"], false,
        "an empty release scope must not be cuttable"
    );
}

/// REQ-254 (#673): `rivet release check <ver> --variant <name>` cross-checks a
/// release against a variant — partitioning release-tagged artifacts into
/// in-scope / out-of-scope / variant-only AND running the release-readiness
/// predicate scoped to the intersection. Verifies: (a) an artifact tagged for
/// the release but outside the variant lands in out-of-scope; (b) cuttability
/// reflects ONLY the in-scope set (an unready out-of-scope artifact does not
/// block, but an unready in-scope one does); (c) `--format json` carries the id
/// lists; (d) `--strict` fails on any out-of-scope artifact.
///
/// rivet: verifies REQ-254
#[test]
fn release_check_partitions_release_against_variant() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );

    // Three requirements, all tagged for v1.0.0. REQ-1/REQ-2 are bound by the
    // `core` feature; REQ-3 by `extra`. REQ-3 is deliberately NOT release-ready.
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        "artifacts:\n  \
         - id: REQ-1\n    type: requirement\n    title: Core one\n    status: verified\n    release: v1.0.0\n  \
         - id: REQ-2\n    type: requirement\n    title: Core two\n    status: verified\n    release: v1.0.0\n  \
         - id: REQ-3\n    type: requirement\n    title: Extra\n    status: proposed\n    release: v1.0.0\n",
    )
    .unwrap();

    // Feature model: `core` and `extra` are freely-selectable children.
    std::fs::write(
        dir.join("artifacts/feature-model.yaml"),
        "kind: feature-model\nroot: product\nfeatures:\n  \
         product:\n    group: optional\n    children: [core, extra]\n  \
         core:\n    group: leaf\n  \
         extra:\n    group: leaf\nconstraints: []\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/bindings.yaml"),
        "bindings:\n  \
         core:\n    artifacts: [REQ-1, REQ-2]\n  \
         extra:\n    artifacts: [REQ-3]\n",
    )
    .unwrap();

    let variants_dir = dir.join("artifacts/variants");
    std::fs::create_dir_all(&variants_dir).unwrap();
    // `minimal` selects only `core` → binds {REQ-1, REQ-2}.
    std::fs::write(
        variants_dir.join("minimal.yaml"),
        "name: minimal\nselects:\n  - core\n",
    )
    .unwrap();
    // `full` selects both → binds {REQ-1, REQ-2, REQ-3}.
    std::fs::write(
        variants_dir.join("full.yaml"),
        "name: full\nselects:\n  - core\n  - extra\n",
    )
    .unwrap();

    // ── minimal: REQ-3 (unready) is OUT of scope → cuttable, exit 0. ──────
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "release",
            "check",
            "v1.0.0",
            "--variant",
            "minimal",
        ])
        .output()
        .expect("release check");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "in-scope set (REQ-1, REQ-2) is all verified → cuttable → exit 0; stdout:\n{text}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        text.contains("out-of-scope") && text.contains("REQ-3"),
        "REQ-3 is tagged for the release but outside `minimal` → must appear as out-of-scope; got:\n{text}"
    );
    assert!(
        text.contains("Cuttable"),
        "release must be cuttable within the variant; got:\n{text}"
    );

    // ── minimal --format json: id lists + cuttable. ─────────────────────
    let jout = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "release",
            "check",
            "v1.0.0",
            "--variant",
            "minimal",
            "--format",
            "json",
        ])
        .output()
        .expect("release check json");
    let v: serde_json::Value = serde_json::from_slice(&jout.stdout).expect("json parses");
    let ids = |k: &str| -> Vec<String> {
        v[k].as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        ids("in_scope"),
        vec!["REQ-1", "REQ-2"],
        "in_scope = intersection"
    );
    assert_eq!(
        ids("out_of_scope"),
        vec!["REQ-3"],
        "out_of_scope = tagged \\ variant"
    );
    assert!(
        ids("variant_only").is_empty(),
        "no variant-only artifacts here"
    );
    assert_eq!(v["cuttable"], true, "in-scope all verified → cuttable");
    assert_eq!(v["variant"], "minimal");

    // ── minimal --strict: out-of-scope non-empty → exit non-zero. ───────
    let sout = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "release",
            "check",
            "v1.0.0",
            "--variant",
            "minimal",
            "--strict",
        ])
        .output()
        .expect("release check strict");
    assert!(
        !sout.status.success(),
        "--strict must fail when any release artifact is out-of-scope; stdout:\n{}",
        String::from_utf8_lossy(&sout.stdout)
    );

    // ── full: REQ-3 (unready) is now IN scope → NOT cuttable, exit non-zero.
    // This proves cuttability tracks the in-scope set, not the whole release.
    let fout = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "release",
            "check",
            "v1.0.0",
            "--variant",
            "full",
            "--format",
            "json",
        ])
        .output()
        .expect("release check full");
    let fv: serde_json::Value = serde_json::from_slice(&fout.stdout).expect("json parses");
    assert_eq!(
        fv["cuttable"], false,
        "REQ-3 is now in-scope and not release-ready → not cuttable"
    );
    assert!(
        !fout.status.success(),
        "an unready in-scope artifact must drive a non-zero exit"
    );
    let fin_scope = fv["in_scope"].as_array().unwrap();
    assert_eq!(
        fin_scope.len(),
        3,
        "all three artifacts are in scope for `full`"
    );
}

/// REQ-240 (#612): `rivet release status` readiness is configurable via
/// `rivet.yaml`'s `release:` block — the built-in verified/accepted set can be
/// extended by `ready-when`, and `require: coverage` derives readiness from
/// validate V-closure so a V-model/ASPICE project (which verifies via links,
/// not a status flip) can green the gate. An approved-but-V-closed artifact is
/// the discriminating case: not ready by status, ready by coverage.
///
/// rivet: verifies REQ-240
#[test]
fn release_status_ready_when_and_coverage_modes() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("schemas")).unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    // A minimal schema with one traceability rule: a widget must be traced by
    // a part. WID-001 is `approved` (not verified) but its V is CLOSED via
    // PART-001 — so it discriminates status-readiness from coverage-readiness.
    std::fs::write(
        dir.join("schemas/mini.yaml"),
        "schema:\n  name: mini\n  version: \"0.1.0\"\n\
         artifact-types:\n  \
         - name: widget\n    description: W\n    link-fields:\n      \
             - name: traces\n        link-type: traces\n        cardinality: zero-or-many\n  \
         - name: part\n    description: P\n    link-fields:\n      \
             - name: traces\n        link-type: traces\n        cardinality: zero-or-many\n\
         traceability-rules:\n  \
         - name: widget-traced\n    description: every widget must be traced by a part\n    \
             source-type: widget\n    required-backlink: traces\n    from-types: [part]\n    \
             severity: warning\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: WID-001\n    type: widget\n    title: closed\n    status: approved\n    release: v1.0.0\n  \
         - id: PART-001\n    type: part\n    title: part\n    status: approved\n    \
             links:\n      - type: traces\n        target: WID-001\n",
    )
    .unwrap();

    let write_cfg = |release_block: &str| {
        std::fs::write(
            dir.join("rivet.yaml"),
            format!(
                "project:\n  name: p\n  schemas: [mini]\n\
                 sources:\n  - path: artifacts\n    format: generic-yaml\n{release_block}"
            ),
        )
        .unwrap();
    };
    let cuttable = || -> bool {
        let out = Command::new(rivet_bin())
            .args([
                "--project",
                dirs,
                "release",
                "status",
                "v1.0.0",
                "--format",
                "json",
            ])
            .output()
            .expect("release status");
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
        // exit code and the json flag must agree
        assert_eq!(v["cuttable"].as_bool().unwrap(), out.status.success());
        v["cuttable"].as_bool().unwrap()
    };

    // Default (status mode): approved != verified → not cuttable.
    write_cfg("");
    assert!(!cuttable(), "status mode: an approved artifact must block");

    // ready-when: [approved] → approved now counts → cuttable.
    write_cfg("release:\n  ready-when: [approved]\n");
    assert!(cuttable(), "ready-when must extend the ready set");

    // require: coverage → WID-001's V is closed → cuttable even though approved.
    write_cfg("release:\n  require: coverage\n");
    assert!(
        cuttable(),
        "coverage mode: a V-closed artifact must be ready"
    );

    // require: coverage but V OPEN (drop the tracing part) → not cuttable.
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  - id: WID-001\n    type: widget\n    title: open\n    status: approved\n    release: v1.0.0\n",
    )
    .unwrap();
    assert!(
        !cuttable(),
        "coverage mode: an artifact with an open V must block"
    );
}

/// REQ-234 (#516): `rivet release move <id> <ver>` re-targets an artifact to a
/// release, logging the old → new transition; idempotent when already scoped.
///
/// rivet: verifies REQ-234
#[test]
fn release_move_retargets_and_logs_scope_change() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        "artifacts:\n  \
         - id: REQ-9\n    type: requirement\n    title: A\n    status: draft\n    release: v1.0.0\n  \
         - id: REQ-8\n    type: requirement\n    title: B\n    status: draft\n",
    )
    .unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(rivet_bin())
            .args(["--project", dirs])
            .args(args)
            .output()
            .expect("run rivet");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };

    // Move an assigned artifact: logs the transition, re-targets the scope.
    let (ok, out) = run(&["release", "move", "REQ-9", "v2.0.0"]);
    assert!(ok, "move must succeed; got:\n{out}");
    assert!(
        out.contains("v1.0.0") && out.contains("v2.0.0"),
        "must log the old → new release transition; got:\n{out}"
    );
    let (_, v2) = run(&["list", "--release", "v2.0.0", "--format", "json"]);
    assert!(
        v2.contains("REQ-9"),
        "REQ-9 must now be in v2.0.0; got:\n{v2}"
    );
    let (_, v1) = run(&["list", "--release", "v1.0.0", "--format", "json"]);
    assert!(
        !v1.contains("REQ-9"),
        "REQ-9 must no longer be in v1.0.0; got:\n{v1}"
    );

    // Move an unassigned artifact: transition from "(unassigned)".
    let (ok2, out2) = run(&["release", "move", "REQ-8", "v2.0.0"]);
    assert!(
        ok2,
        "moving an unassigned artifact must succeed; got:\n{out2}"
    );
    assert!(
        out2.contains("unassigned") && out2.contains("v2.0.0"),
        "must log the move from unassigned; got:\n{out2}"
    );

    // Idempotent: moving to the same release is a no-op.
    let (ok3, out3) = run(&["release", "move", "REQ-9", "v2.0.0"]);
    assert!(
        ok3 && out3.contains("nothing to do"),
        "must be idempotent; got:\n{out3}"
    );
}

/// REQ-235 (#490, DD-070): `rivet shard <file>` splits a single-file source into
/// one `<ID>.yaml` per artifact with NO data loss and full field fidelity, and
/// is reversible — if the project can't re-find the artifacts (the rivet.yaml
/// source points at the file, not its directory), it restores the original and
/// refuses.
///
/// rivet: verifies REQ-235
/// `rivet consolidate` is the inverse of `rivet shard` (REQ-334).
///
/// Per-id layout removes write conflicts by giving every artifact its own
/// file, but nothing brings them back, so a long-lived source accumulates
/// files without bound. This is git's loose-objects-then-packfiles shape:
/// pack what is cold, keep what is hot loose.
///
/// The grouping key is a SHIPPED RELEASE, and that is the load-bearing choice.
/// Artifacts scoped to a cut release are settled — nobody edits v0.36.0's
/// requirements concurrently after the tag — so packing them reintroduces no
/// conflict risk, while the open release stays per-id where the concurrent
/// writes actually happen. Grouping by type would restore the original
/// problem; grouping by status is weaker because status still moves.
///
/// The fixture therefore holds BOTH a shipped and an open release, because a
/// fixture with only one cannot tell "packed the right ones" from "packed
/// everything".
/// rivet: verifies REQ-334
#[test]
fn consolidate_packs_a_shipped_release_and_leaves_the_open_one_loose() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        "artifacts:\n  \
         - id: REQ-9\n    type: requirement\n    title: shipped one\n    status: verified\n    release: v0.1.0\n    tags: [safety]\n    fields:\n      priority: must\n  \
         - id: REQ-8\n    type: requirement\n    title: shipped two\n    status: verified\n    release: v0.1.0\n  \
         - id: REQ-7\n    type: requirement\n    title: still open\n    status: draft\n    release: v0.2.0\n  \
         - id: REQ-6\n    type: requirement\n    title: unscoped backlog\n    status: draft\n",
    )
    .unwrap();

    let ids = |d: &str| -> Vec<String> {
        let out = Command::new(rivet_bin())
            .args(["--project", d, "list", "--format", "json"])
            .output()
            .expect("list");
        let v: serde_json::Value =
            serde_json::from_slice(&out.stdout).expect("list --format json must be valid JSON");
        let arts = v
            .get("artifacts")
            .and_then(|a| a.as_array())
            .cloned()
            .unwrap_or_else(|| v.as_array().cloned().unwrap_or_default());
        let mut out: Vec<String> = arts
            .iter()
            .filter_map(|a| a.get("id").and_then(|i| i.as_str()).map(str::to_owned))
            .collect();
        out.sort();
        out
    };

    // Shard first — consolidate's input is a per-id directory.
    assert!(
        Command::new(rivet_bin())
            .args(["--project", dirs, "shard", "artifacts/reqs.yaml"])
            .output()
            .expect("shard")
            .status
            .success()
    );
    let before = ids(dirs);
    // `init --preset dev` seeds its own artifacts, so assert the FIXTURE's four
    // are present rather than a total — a total would break whenever the preset
    // changes and would say nothing about this test.
    for id in ["REQ-6", "REQ-7", "REQ-8", "REQ-9"] {
        assert!(
            before.contains(&id.to_owned()),
            "fixture artifact {id} must load before consolidating; got {before:?}"
        );
    }

    let co = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "consolidate",
            "artifacts/reqs",
            "--release",
            "v0.1.0",
        ])
        .output()
        .expect("consolidate");
    assert!(
        co.status.success(),
        "consolidate must succeed; stderr: {}",
        String::from_utf8_lossy(&co.stderr)
    );

    // The shipped release is packed into ONE file.
    assert!(
        dir.join("artifacts/reqs/v0.1.0.yaml").exists(),
        "the shipped release must be packed into a single file"
    );
    assert!(
        !dir.join("artifacts/reqs/REQ-9.yaml").exists()
            && !dir.join("artifacts/reqs/REQ-8.yaml").exists(),
        "the packed artifacts' per-id files must be removed"
    );
    // The OPEN release and unscoped backlog stay loose — this is the assertion
    // that separates "packed the right ones" from "packed everything".
    assert!(
        dir.join("artifacts/reqs/REQ-7.yaml").exists(),
        "the open release must stay per-id, where concurrent writes happen"
    );
    assert!(
        dir.join("artifacts/reqs/REQ-6.yaml").exists(),
        "unscoped backlog must stay per-id — it is not a settled release"
    );

    // Nothing lost, nothing invented.
    assert_eq!(before, ids(dirs), "consolidate must be artifact-preserving");

    // Field fidelity through the pack, not merely the id set.
    let packed = std::fs::read_to_string(dir.join("artifacts/reqs/v0.1.0.yaml")).unwrap();
    assert!(
        packed.contains("safety") && packed.contains("priority") && packed.contains("must"),
        "tags and domain fields must survive the pack; got:\n{packed}"
    );

    // The measurement must be REPORTED, not implied. REQ-334 is explicit that a
    // count-based threshold at an invented number is the defect class this
    // project spent a release removing, so whatever is used has to be stated.
    let stdout = String::from_utf8_lossy(&co.stdout);
    assert!(
        stdout.contains("ms"),
        "consolidate must report the measured load time it based its advice on. Got:\n{stdout}"
    );

    // Refuses to overwrite an existing pack.
    let again = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "consolidate",
            "artifacts/reqs",
            "--release",
            "v0.1.0",
        ])
        .output()
        .expect("consolidate twice");
    assert!(
        !again.status.success(),
        "consolidating onto an existing pack must refuse, not overwrite"
    );

    // --dry-run reports and writes nothing.
    let dry = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "consolidate",
            "artifacts/reqs",
            "--release",
            "v0.2.0",
            "--dry-run",
        ])
        .output()
        .expect("consolidate --dry-run");
    assert!(dry.status.success(), "--dry-run must succeed");
    assert!(
        !dir.join("artifacts/reqs/v0.2.0.yaml").exists(),
        "--dry-run must not write a pack"
    );
    assert!(
        dir.join("artifacts/reqs/REQ-7.yaml").exists(),
        "--dry-run must not remove per-id files"
    );

    // Refuses a release that does not exist, rather than writing an empty pack.
    let empty = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "consolidate",
            "artifacts/reqs",
            "--release",
            "v9.9.9",
        ])
        .output()
        .expect("consolidate v9.9.9");
    assert!(
        !empty.status.success(),
        "consolidating a release with no artifacts must fail, not write an empty pack"
    );
    assert!(
        !dir.join("artifacts/reqs/v9.9.9.yaml").exists(),
        "no pack file may be left behind by the refused run"
    );
}

#[test]
fn shard_splits_source_into_per_id_files_reversibly() {
    // --- Happy path: a directory source shards cleanly, losslessly. ---
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        "artifacts:\n  \
         - id: REQ-9\n    type: requirement\n    title: A\n    status: draft\n    tags: [safety]\n    fields:\n      priority: must\n  \
         - id: REQ-8\n    type: requirement\n    title: B\n    status: draft\n",
    )
    .unwrap();
    let count = |d: &str| -> usize {
        let out = Command::new(rivet_bin())
            .args(["--project", d, "list", "--format", "json"])
            .output()
            .expect("list");
        String::from_utf8_lossy(&out.stdout)
            .matches("\"id\"")
            .count()
    };
    let before = count(dirs);

    let sh = Command::new(rivet_bin())
        .args(["--project", dirs, "shard", "artifacts/reqs.yaml"])
        .output()
        .expect("shard");
    assert!(
        sh.status.success(),
        "shard must succeed; stderr: {}",
        String::from_utf8_lossy(&sh.stderr)
    );
    assert!(
        !dir.join("artifacts/reqs.yaml").exists(),
        "the original single file must be removed"
    );
    assert!(
        dir.join("artifacts/reqs/REQ-9.yaml").exists()
            && dir.join("artifacts/reqs/REQ-8.yaml").exists(),
        "one <ID>.yaml per artifact must be written"
    );
    assert_eq!(before, count(dirs), "no artifact may be lost in the shard");
    // Field fidelity — tags and domain fields survive the split.
    let r9 = std::fs::read_to_string(dir.join("artifacts/reqs/REQ-9.yaml")).unwrap();
    assert!(
        r9.contains("safety") && r9.contains("priority") && r9.contains("must"),
        "all fields must be preserved; got:\n{r9}"
    );
    assert!(
        Command::new(rivet_bin())
            .args(["--project", dirs, "validate"])
            .output()
            .expect("validate")
            .status
            .success(),
        "the project must still validate after sharding"
    );

    // --- Safety: a file-source shard restores the original and refuses. ---
    let tmp2 = tempfile::tempdir().expect("temp dir");
    let d2 = tmp2.path();
    std::fs::create_dir_all(d2.join("artifacts")).unwrap();
    std::fs::write(
        d2.join("rivet.yaml"),
        "project:\n  name: t\n  version: \"0.1.0\"\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts/r.yaml\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        d2.join("artifacts/r.yaml"),
        "artifacts:\n  - id: REQ-1\n    type: requirement\n    title: t\n    status: draft\n",
    )
    .unwrap();
    let d2s = d2.to_str().unwrap();
    let sh2 = Command::new(rivet_bin())
        .args(["--project", d2s, "shard", "artifacts/r.yaml"])
        .output()
        .expect("shard");
    assert!(
        !sh2.status.success(),
        "shard must refuse when the source points at the file, not its dir"
    );
    assert!(
        String::from_utf8_lossy(&sh2.stderr).contains("Restored"),
        "must report that it restored the original; stderr: {}",
        String::from_utf8_lossy(&sh2.stderr)
    );
    assert!(
        d2.join("artifacts/r.yaml").exists() && !d2.join("artifacts/r").exists(),
        "the original must be restored and the partial dir cleaned up"
    );
    assert_eq!(
        count(d2s),
        1,
        "no artifact may be lost on the aborted shard"
    );
}

/// REQ-236 (#556): `cited-source` is declared on the verification types in the
/// aspice preset, so a hash-stamped pointer to the test source file is accepted
/// (not rejected as an undeclared field) and `rivet check sources` drift-tracks
/// it — the requirement→test evidence can no longer silently rot.
///
/// rivet: verifies REQ-236
// rivet: verifies REQ-225
#[test]
fn cited_source_accepted_on_sw_verification() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: t\n  version: \"0.1.0\"\n  schemas: [common, aspice]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(dir.join("tests/hal.rs"), "fn t() {}\n").unwrap();
    std::fs::write(
        dir.join("artifacts/v.yaml"),
        "artifacts:\n  \
         - id: SWR-1\n    type: sw-req\n    title: HAL requirement\n    status: approved\n  \
         - id: FV-1\n    type: sw-verification\n    title: HAL verification\n    status: draft\n    fields:\n      method: automated-test\n      cited-source:\n        uri: tests/hal.rs\n        kind: file\n    links:\n      - type: verifies\n        target: SWR-1\n",
    )
    .unwrap();

    // The cited-source field must NOT be rejected as undeclared on the
    // verification type (the #556 symptom).
    let val = Command::new(rivet_bin())
        .args(["--project", dirs, "validate"])
        .output()
        .expect("validate");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&val.stdout),
        String::from_utf8_lossy(&val.stderr)
    );
    assert!(
        !combined.contains("'cited-source' is not defined"),
        "cited-source must be declared on sw-verification; got:\n{combined}"
    );

    // `check sources` must recognize and drift-track the cited test file.
    let cs = Command::new(rivet_bin())
        .args(["--project", dirs, "check", "sources"])
        .output()
        .expect("check sources");
    let cs_out = String::from_utf8_lossy(&cs.stdout);
    assert!(
        cs_out.contains("FV-1") && cs_out.contains("tests/hal.rs"),
        "check sources must track the verification's cited test file; got:\n{cs_out}"
    );
}

/// #552: `rivet add --type <T>` must create a default file for the type when
/// none exists yet, instead of erroring "no existing file found … use --file".
/// You shouldn't need --file just to add the FIRST artifact of a type.
// rivet: verifies REQ-223
#[test]
fn add_creates_default_file_for_a_new_type() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dirs])
        .output()
        .expect("init");
    assert!(init.status.success(), "init must succeed");

    // The dev preset writes requirements.yaml but no design-decisions file.
    assert!(!dir.join("artifacts/design-decisions.yaml").exists());

    let add = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "add",
            "--type",
            "design-decision",
            "--title",
            "First decision",
            "--field",
            "rationale=because",
        ])
        .output()
        .expect("add");
    assert!(
        add.status.success(),
        "adding the first design-decision (no --file) must succeed; stderr: {}",
        String::from_utf8_lossy(&add.stderr)
    );
    assert!(
        dir.join("artifacts/design-decisions.yaml").exists(),
        "add must have created a default design-decisions.yaml"
    );
}

/// #490: a source with `layout: per-id` makes `rivet add` write one `<ID>.yaml`
/// file per artifact in the source directory, so two parallel adds never touch
/// the same file (the structural cure for the requirements.yaml merge-conflict
/// tax). The directory read path loads them all. Default (single-file) layout
/// is unchanged — covered by `add_creates_default_file_for_a_new_type`.
///
/// rivet: verifies REQ-007
#[test]
fn add_with_per_id_layout_writes_one_file_per_artifact() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts/requirements")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: t\n  version: \"0.1.0\"\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts/requirements\n    format: generic-yaml\n    layout: per-id\n",
    )
    .unwrap();

    let add = |title: &str| {
        Command::new(rivet_bin())
            .args([
                "--project",
                dirs,
                "add",
                "--type",
                "requirement",
                "--title",
                title,
            ])
            .output()
            .expect("add")
    };
    assert!(add("First").status.success(), "first add must succeed");
    assert!(add("Second").status.success(), "second add must succeed");

    // Two adds → two distinct files, and NO shared per-type `requirements.yaml`.
    let entries: Vec<String> = std::fs::read_dir(dir.join("artifacts/requirements"))
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect();
    assert_eq!(
        entries.len(),
        2,
        "per-id must write one file per artifact; got {entries:?}"
    );
    assert!(
        !entries.iter().any(|n| n == "requirements.yaml"),
        "per-id must not append to a shared requirements.yaml; got {entries:?}"
    );
    assert!(
        entries.iter().all(|n| n.ends_with(".yaml")),
        "per-id files should be `<ID>.yaml`; got {entries:?}"
    );

    // The directory read path loads both artifacts.
    let list = Command::new(rivet_bin())
        .args(["--project", dirs, "list", "--format", "json"])
        .output()
        .expect("list");
    let out = String::from_utf8_lossy(&list.stdout);
    assert_eq!(
        out.matches("\"id\"").count(),
        2,
        "both per-id artifacts must load via the directory source; got:\n{out}"
    );
}

/// REQ-158 / #397: `rivet validate` emits a `near-duplicate-intent` INFO for a
/// pair of same-type artifacts with highly similar titles, and NOT for a
/// distinct one. `rivet add` emits a non-blocking note for a similar new title.
// rivet: verifies REQ-158
#[test]
fn near_duplicate_intent_validate_and_add() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: t\n  version: \"0.1.0\"\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("artifacts").join("r.yaml"),
        "artifacts:\n  \
         - id: REQ-1\n    type: requirement\n    title: \"Export must bundle JavaScript for offline viewing\"\n    status: draft\n  \
         - id: REQ-2\n    type: requirement\n    title: \"Export should bundle the JavaScript for offline viewing\"\n    status: draft\n  \
         - id: REQ-3\n    type: requirement\n    title: \"Parser builds a lossless concrete syntax tree\"\n    status: draft\n",
    )
    .unwrap();

    // validate --format json: exactly one near-duplicate-intent diagnostic,
    // on REQ-2 (the later of the similar pair), none mentioning REQ-3.
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "validate",
            "--direct",
            "--format",
            "json",
        ])
        .output()
        .expect("rivet validate");
    let v: serde_json::Value =
        serde_json::from_str(&String::from_utf8_lossy(&out.stdout)).expect("validate JSON");
    let dups: Vec<&serde_json::Value> = v["diagnostics"]
        .as_array()
        .expect("diagnostics array")
        .iter()
        .filter(|d| d["rule"] == "near-duplicate-intent")
        .collect();
    assert_eq!(
        dups.len(),
        1,
        "exactly one near-duplicate-intent diagnostic expected, got {dups:?}"
    );
    assert_eq!(dups[0]["artifact_id"], "REQ-2");

    // rivet add with a similar title -> non-blocking note on stderr, still adds.
    let add_dup = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "add",
            "--type",
            "requirement",
            "--title",
            "Export should bundle the javascript for offline viewing",
            "--status",
            "draft",
        ])
        .output()
        .expect("rivet add");
    assert!(
        add_dup.status.success(),
        "add must still succeed (advisory)"
    );
    let add_err = String::from_utf8_lossy(&add_dup.stderr);
    assert!(
        add_err.contains("intent is") && add_err.contains("REQ-1"),
        "add must emit a near-duplicate note naming REQ-1; stderr: {add_err}"
    );

    // rivet add with a distinct title -> no note.
    let add_ok = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "add",
            "--type",
            "requirement",
            "--title",
            "Salsa incremental recomputation invalidates only changed inputs",
            "--status",
            "draft",
        ])
        .output()
        .expect("rivet add");
    let ok_err = String::from_utf8_lossy(&add_ok.stderr);
    assert!(
        !ok_err.contains("intent is"),
        "a distinct title must not emit a near-duplicate note; stderr: {ok_err}"
    );
}

/// REQ-161 / #408: `rivet validate --structural` gates only on structural
/// integrity. A broken link (structural) makes it FAIL; a project whose only
/// problems are coverage/lint (a missing required field) PASSes `--structural`
/// while normal validate FAILs.
#[test]
fn validate_structural_gates_on_structural_only() {
    let mk = |body: &str| {
        let tmp = tempfile::tempdir().expect("temp dir");
        let dir = tmp.path().to_path_buf();
        std::fs::write(
            dir.join("rivet.yaml"),
            "project:\n  name: t\n  version: \"0.1.0\"\n  schemas: [common, dev]\n\
             sources:\n  - path: artifacts\n    format: generic-yaml\n",
        )
        .unwrap();
        std::fs::create_dir_all(dir.join("artifacts")).unwrap();
        std::fs::write(dir.join("artifacts").join("r.yaml"), body).unwrap();
        (tmp, dir)
    };
    let run = |dir: &std::path::Path, args: &[&str]| {
        let mut a = vec!["--project", dir.to_str().unwrap(), "validate", "--direct"];
        a.extend_from_slice(args);
        Command::new(rivet_bin())
            .args(&a)
            .output()
            .expect("validate")
    };

    // (a) A broken link is STRUCTURAL -> --structural still FAILs.
    let (_t1, d1) = mk("artifacts:\n  - id: REQ-1\n    type: requirement\n    \
         title: One\n    status: draft\n    links:\n      - type: traces-to\n        target: GHOST-1\n");
    let s1 = run(&d1, &["--structural"]);
    assert!(
        !s1.status.success(),
        "a broken link must FAIL --structural; stdout:\n{}",
        String::from_utf8_lossy(&s1.stdout)
    );
    assert!(
        String::from_utf8_lossy(&s1.stdout).contains("does not exist"),
        "the broken-link diagnostic must be shown under --structural"
    );

    // (b) A schema-typed missing required field is COVERAGE/LINT. Use a type
    // with a required field; omit it. --structural PASSes even if normal fails.
    // (Use an undeclared field which is the unknown-field coverage rule —
    // simplest cross-schema case that is non-structural by our taxonomy.)
    let (_t2, d2) = mk("artifacts:\n  - id: REQ-1\n    type: requirement\n    \
         title: One\n    status: draft\n    fields:\n      bogus_undeclared: x\n");
    let s2 = run(&d2, &["--structural"]);
    assert!(
        s2.status.success(),
        "a project whose only issues are coverage/lint must PASS --structural; stdout:\n{}",
        String::from_utf8_lossy(&s2.stdout)
    );
}

/// REQ-167 / #426: `rivet trace <id>` is the discoverable namesake verb for the
/// per-artifact traceability view — it must exit 0, render the artifact + its
/// links, produce the SAME output as `validate --explain <id>`, and be
/// deterministic across runs (REQ-167 / #415 sort fix on the link lists).
// rivet: verifies REQ-167
#[test]
fn trace_command_renders_and_is_deterministic() {
    let root = project_root();
    let run = |args: &[&str]| {
        let mut a = vec!["--project", root.to_str().unwrap()];
        a.extend_from_slice(args);
        Command::new(rivet_bin()).args(&a).output().expect("rivet")
    };

    let t1 = run(&["trace", "REQ-001"]);
    assert!(t1.status.success(), "rivet trace must exit 0");
    let s1 = String::from_utf8_lossy(&t1.stdout);
    assert!(
        s1.contains("REQ-001") && s1.contains("Incoming links:"),
        "trace output must show the artifact and its links; got:\n{s1}"
    );

    // Deterministic across runs (link lists sorted, not HashMap-ordered).
    let t2 = run(&["trace", "REQ-001"]);
    assert_eq!(
        s1,
        String::from_utf8_lossy(&t2.stdout),
        "rivet trace output must be reproducible run-to-run"
    );

    // Same view as `validate --explain` (trace wraps cmd_explain).
    let explain = run(&["validate", "--explain", "REQ-001"]);
    assert_eq!(
        s1,
        String::from_utf8_lossy(&explain.stdout),
        "rivet trace must match validate --explain"
    );

    // Unknown subcommand previously; now a real command — unknown ID is a
    // clean not-found, not a clap error.
    let missing = run(&["trace", "NOPE-999"]);
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("not found"),
        "trace of a missing id should report not-found"
    );
}

// ── agent CLI ergonomics (REQ-188) ─────────────────────────────────────

// rivet: partially-verifies REQ-188
#[test]
fn link_positional_target_is_parsed() {
    // Regression: `rivet link <source> <target> --type <t>` (target as a second
    // positional) previously errored "unexpected argument '<target>'". The
    // positional must now be parsed (the command may still fail for unrelated
    // reasons, but never with a clap parse error about the second positional).
    let tmp = tempfile::tempdir().expect("create temp dir");
    let p = tmp.path().to_str().unwrap().to_string();
    let init = Command::new(rivet_bin())
        .args(["init", "--dir", &p])
        .output()
        .expect("init");
    assert!(init.status.success(), "init must succeed");
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            &p,
            "link",
            "REQ-001",
            "REQ-002",
            "--type",
            "traces-to",
        ])
        .output()
        .expect("link run");
    assert!(
        !String::from_utf8_lossy(&out.stderr).contains("unexpected argument"),
        "positional target must be parsed, not rejected by clap. stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn link_no_target_is_reported() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let p = tmp.path().to_str().unwrap().to_string();
    Command::new(rivet_bin())
        .args(["init", "--dir", &p])
        .output()
        .expect("init");
    let out = Command::new(rivet_bin())
        .args(["--project", &p, "link", "REQ-001", "--type", "traces-to"])
        .output()
        .expect("link run");
    assert!(
        !out.status.success(),
        "`rivet link` with no target must error, got exit 0"
    );
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("target"),
        "error must mention the missing target"
    );
}

// rivet: partially-verifies REQ-188
#[test]
fn init_preset_help_lists_all_presets() {
    // The --preset help must list every preset `resolve_preset` accepts, with
    // no duplicated/contradictory lines (the doc-comment had two partial,
    // conflicting lists). REQ-188.
    let out = Command::new(rivet_bin())
        .args(["init", "--help"])
        .output()
        .expect("init --help");
    let help = String::from_utf8_lossy(&out.stdout);
    for preset in [
        "aspice",
        "stpa-ai",
        "cybersecurity",
        "aadl",
        "eu-ai-act",
        "safety-case",
        "do-178c",
        "en-50128",
        "iec-61508",
        "iec-62304",
        "iso-pas-8800",
        "sotif",
    ] {
        assert!(
            help.contains(preset),
            "init --help must list preset '{preset}'; got:\n{help}"
        );
    }
}

// rivet: partially-verifies REQ-188
#[test]
fn modify_help_has_no_duplicated_summary() {
    let out = Command::new(rivet_bin())
        .args(["modify", "--help"])
        .output()
        .expect("modify --help");
    let help = String::from_utf8_lossy(&out.stdout);
    assert!(
        !help.contains("Modify an existing artifact Modify an existing artifact"),
        "modify --help must not stutter its summary; got:\n{help}"
    );
}

/// Issue #812: the top-level `rivet --help` command list must not carry
/// REQ ids, issue/PR refs, or in-repo doc paths, and each command's
/// description must fit on one line under 100 columns. Provenance belongs
/// in the artifacts, not in the help text a user reads first.
///
/// rivet: verifies REQ-298
#[test]
fn top_level_help_command_list_is_hygienic() {
    let out = Command::new(rivet_bin())
        .args(["--help"])
        .env("COLUMNS", "9999") // capture unwrapped so long paragraphs are visible
        .output()
        .expect("rivet --help");
    let help = String::from_utf8_lossy(&out.stdout);

    // The command list sits between the "Commands:" header and the blank line
    // before "Options:". Every line begins with two spaces + command-name.
    let mut in_commands = false;
    let mut offenders: Vec<String> = Vec::new();
    for line in help.lines() {
        if line.starts_with("Commands:") {
            in_commands = true;
            continue;
        }
        if in_commands && line.trim().is_empty() {
            break;
        }
        if !in_commands {
            continue;
        }
        // Skip the trailing continuation lines (indented further than the
        // command column); we only check the primary description line.
        if !line.starts_with("  ") || line.starts_with("      ") {
            continue;
        }
        // Provenance-ref check (REQ-*, #NNN, docs/foo.md); `help` command
        // is exempt from the ref scan since it prints no description at all.
        let has_req = line.contains("REQ-") && line.chars().any(|c| c.is_ascii_digit());
        let has_issue_ref = line
            .split_whitespace()
            .any(|w| w.starts_with('#') && w[1..].chars().take(3).all(|c| c.is_ascii_digit()));
        let has_doc_path = line.contains("docs/") && line.contains(".md");
        if has_req || has_issue_ref || has_doc_path {
            offenders.push(format!("REF: {line}"));
        }
        if line.chars().count() > 100 {
            offenders.push(format!("LEN {}: {}", line.chars().count(), line));
        }
    }

    assert!(
        offenders.is_empty(),
        "rivet --help command list must be free of REQ/#/doc-path refs and \
         under 100 columns per command. Offenders:\n  {}",
        offenders.join("\n  ")
    );
}

/// REQ-287 (P0 DATA LOSS regression): `rivet modify --add-tag` must not corrupt
/// the file when the artifact already carries a tag that needs quoting (e.g.
/// `"release: v1.0"`). The buggy path re-emitted the tag list unquoted
/// (`[alpha, release: v1.0, …]`), turning the flow list into a map so the WHOLE
/// FILE failed to parse — silently dropping EVERY artifact in it — while
/// `modify` still exited 0 reporting success.
///
/// rivet: verifies REQ-287
#[test]
fn modify_add_tag_preserves_quoted_tags_and_does_not_drop_the_file() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    // REQ-100 carries a legitimately-quoted tag with a `: ` flow indicator.
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: REQ-100\n    type: requirement\n    title: T\n    status: draft\n    \
             tags: [alpha, \"release: v1.0\", needs-review]\n  \
         - id: REQ-101\n    type: requirement\n    title: U\n    status: draft\n",
    )
    .unwrap();

    // A benign, unrelated add-tag — must not touch the pre-existing quoted tag.
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "modify",
            "REQ-100",
            "--add-tag",
            "simpletag",
        ])
        .output()
        .expect("modify --add-tag");
    assert!(out.status.success(), "modify --add-tag should succeed");

    // The whole file must still parse: BOTH artifacts survive (0 = data loss).
    let list = Command::new(rivet_bin())
        .args(["--project", dirs, "list", "--format", "json"])
        .output()
        .expect("list");
    let v: serde_json::Value = serde_json::from_slice(&list.stdout).expect("json");
    let ids: Vec<&str> = v["artifacts"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|a| a["id"].as_str())
        .collect();
    assert!(
        ids.contains(&"REQ-100") && ids.contains(&"REQ-101"),
        "both artifacts must survive an --add-tag; got {ids:?} (0/partial = whole-file data loss)"
    );
    // The quoted tag must remain quoted on disk so the file stays parseable.
    let on_disk = std::fs::read_to_string(dir.join("artifacts/a.yaml")).unwrap();
    assert!(
        on_disk.contains("\"release: v1.0\""),
        "the pre-existing quoted tag must stay quoted; file now:\n{on_disk}"
    );
}

/// `rivet query --format json` must carry the same `command` envelope field as
/// list/stats/coverage/validate, and expose the keys query-output.schema.json
/// documents. REQ-189 (envelope consistency).
// rivet: verifies REQ-189
#[test]
fn query_json_output_has_command_envelope() {
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "query",
            "--sexpr",
            r#"(= type "requirement")"#,
            "--format",
            "json",
        ])
        .output()
        .expect("query --format json");
    assert!(
        out.status.success(),
        "query --format json must succeed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid JSON");
    assert_eq!(
        v.get("command").and_then(|c| c.as_str()),
        Some("query"),
        "query JSON must carry command=\"query\" for envelope consistency with list/stats/coverage"
    );
    for key in ["filter", "count", "total", "truncated", "artifacts"] {
        assert!(
            v.get(key).is_some(),
            "query JSON must expose '{key}' (per query-output.schema.json)"
        );
    }
}

/// `rivet commits --format json` must carry the `command` envelope field like
/// every other machine-readable command (validate/get/list/stats/coverage/
/// query/matrix/diff/impact). commits was the last one missing it. REQ-192.
/// (Exit code is not asserted: a repo with broken trailers exits non-zero but
/// still emits the JSON document.)
// rivet: verifies REQ-192
#[test]
fn commits_json_output_has_command_envelope() {
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            project_root().to_str().unwrap(),
            "commits",
            "--format",
            "json",
        ])
        .output()
        .expect("commits --format json");
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("commits must emit valid JSON");
    assert_eq!(
        v.get("command").and_then(|c| c.as_str()),
        Some("commits"),
        "commits JSON must carry command=\"commits\" for envelope consistency"
    );
}

/// `rivet snapshot diff <baseline>` must accept the baseline path positionally
/// (previously it errored "unexpected argument" — only --baseline worked).
/// Mirrors the next-id/query/link positional shorthands. REQ-194.
// rivet: verifies REQ-194
#[test]
fn snapshot_diff_accepts_positional_baseline() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let p = tmp.path().to_str().unwrap().to_string();
    let snap = tmp.path().join("snap.json");
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--dir", &p])
            .output()
            .expect("init")
            .status
            .success(),
        "init must succeed"
    );
    let cap = Command::new(rivet_bin())
        .args([
            "--project",
            &p,
            "snapshot",
            "capture",
            "--output",
            snap.to_str().unwrap(),
        ])
        .output()
        .expect("snapshot capture");
    assert!(
        cap.status.success(),
        "capture must succeed: {}",
        String::from_utf8_lossy(&cap.stderr)
    );
    // Positional baseline (no --baseline flag).
    let out = Command::new(rivet_bin())
        .args(["--project", &p, "snapshot", "diff", snap.to_str().unwrap()])
        .output()
        .expect("snapshot diff");
    assert!(
        !String::from_utf8_lossy(&out.stderr).contains("unexpected argument"),
        "positional baseline must be parsed, not rejected by clap. stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.status.success(),
        "diff against the just-captured snapshot must succeed. stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `rivet variant solve --variant <name>` must resolve a bare name from
/// artifacts/variants/<name>.yaml, like `query --variant` already does (#466);
/// a direct path must still work (additive). REQ-195.
// rivet: verifies REQ-195
#[test]
fn variant_solve_accepts_bare_variant_name() {
    let root = project_root();
    let model = root.join("artifacts/feature-model.yaml");
    let path = root.join("artifacts/variants/dashboard-only.yaml");
    if !model.is_file() || !path.is_file() {
        return; // fixtures moved; nothing to assert
    }

    // Bare name (the regression — previously errored "No such file").
    let by_name = Command::new(rivet_bin())
        .args([
            "--project",
            root.to_str().unwrap(),
            "variant",
            "solve",
            "--model",
            model.to_str().unwrap(),
            "--variant",
            "dashboard-only",
        ])
        .output()
        .expect("variant solve by name");
    assert!(
        by_name.status.success(),
        "variant solve --variant <name> must resolve the name. stderr: {}",
        String::from_utf8_lossy(&by_name.stderr)
    );

    // Direct path still works (additive guarantee).
    let by_path = Command::new(rivet_bin())
        .args([
            "--project",
            root.to_str().unwrap(),
            "variant",
            "solve",
            "--model",
            model.to_str().unwrap(),
            "--variant",
            path.to_str().unwrap(),
        ])
        .output()
        .expect("variant solve by path");
    assert!(
        by_path.status.success(),
        "variant solve --variant <path> must still work. stderr: {}",
        String::from_utf8_lossy(&by_path.stderr)
    );
}

/// #518: a source file broken by a parse error must make MUTATING / ID-allocating
/// commands (next-id, add) HARD-FAIL — not silently skip the file and allocate an
/// ID that collides with its (now-invisible) artifacts.
// rivet: verifies REQ-216
#[test]
fn mutating_commands_refuse_on_parse_broken_source() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dirs])
        .output()
        .expect("init");
    assert!(
        init.status.success(),
        "init: {}",
        String::from_utf8_lossy(&init.stderr)
    );

    // Sanity: next-id succeeds on the clean store.
    let ok = Command::new(rivet_bin())
        .args(["--project", dirs, "next-id", "requirement"])
        .output()
        .expect("next-id");
    assert!(
        ok.status.success(),
        "next-id should succeed on a clean store"
    );

    // Corrupt an artifacts source with a YAML parse error (an unquoted colon).
    let target = std::fs::read_dir(dir.join("artifacts"))
        .expect("artifacts dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.extension().map(|x| x == "yaml").unwrap_or(false))
        .expect("an artifacts yaml");
    let mut content = std::fs::read_to_string(&target).unwrap();
    content.push_str("\n  - id: REQ-BROKEN\n    title: bad: unquoted colon\n");
    std::fs::write(&target, content).unwrap();

    // next-id must now REFUSE (non-zero) and explain why.
    let nid = Command::new(rivet_bin())
        .args(["--project", dirs, "next-id", "requirement"])
        .output()
        .expect("next-id");
    assert!(
        !nid.status.success(),
        "next-id must hard-fail when a source failed to parse (#518)"
    );
    let err = String::from_utf8_lossy(&nid.stderr);
    assert!(
        err.contains("refusing") && err.contains("parse"),
        "next-id refusal must explain the parse skip; got: {err}"
    );

    // add must also REFUSE.
    let add = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "add",
            "--type",
            "requirement",
            "--title",
            "x",
        ])
        .output()
        .expect("add");
    assert!(
        !add.status.success(),
        "add must hard-fail when a source failed to parse (#518)"
    );
}

/// #500: a clap parse failure (e.g. the non-global `--project` placed AFTER the
/// subcommand) used to leave stdout empty, so a `--format json` consumer got a
/// cryptic "EOF while parsing". Now such invocations also emit a one-line JSON
/// error envelope on stdout, while non-JSON invocations keep clap's stderr-only
/// behavior.
// rivet: verifies REQ-219
#[test]
fn json_consumers_get_an_error_envelope_on_parse_failure() {
    // `--project` after the subcommand is a parse error; with --format json we
    // must get a JSON envelope on stdout (not empty), exit non-zero.
    let bad = Command::new(rivet_bin())
        .args(["validate", "--format", "json", "--project", "."])
        .output()
        .expect("run rivet");
    assert!(
        !bad.status.success(),
        "a misplaced --project must still fail"
    );
    let stdout = String::from_utf8_lossy(&bad.stdout);
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout must be a JSON envelope, got {stdout:?}: {e}"));
    assert!(
        parsed.get("error").and_then(|v| v.as_str()).is_some(),
        "envelope must carry an 'error' string"
    );
    assert!(
        parsed
            .get("hint")
            .and_then(|v| v.as_str())
            .is_some_and(|h| h.contains("BEFORE the subcommand")),
        "envelope must hint at the arg-position fix; got: {stdout}"
    );

    // Same parse error WITHOUT a JSON request: stdout stays empty (clap writes
    // its message to stderr), preserving the human path.
    let bad_text = Command::new(rivet_bin())
        .args(["validate", "--project", "."])
        .output()
        .expect("run rivet");
    assert!(!bad_text.status.success());
    assert!(
        bad_text.stdout.is_empty(),
        "non-JSON parse error must not print an envelope to stdout; got: {}",
        String::from_utf8_lossy(&bad_text.stdout)
    );
}

/// #479: next-id must not reissue an ID that is claimed in git history (a
/// commit trailer / subject) but absent from the working tree — the
/// reverted-but-burned trap (e.g. REQ-209). Git awareness is best-effort and
/// can be disabled with RIVET_NEXTID_NO_GIT.
// rivet: verifies REQ-218
#[test]
fn next_id_skips_ids_burned_in_git_history() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dirs])
        .output()
        .expect("init");
    assert!(
        init.status.success(),
        "init: {}",
        String::from_utf8_lossy(&init.stderr)
    );

    // Establish a git repo and commit a message that *claims* a REQ id far above
    // anything in the working tree, then leave that id absent from the store —
    // exactly the shape of a reverted commit or an unmerged branch.
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "-q"]);
    git(&["config", "user.email", "t@example.com"]);
    git(&["config", "user.name", "t"]);
    git(&["add", "-A"]);
    git(&[
        "commit",
        "-q",
        "-m",
        "feat: burn an id\n\nImplements: REQ-994",
    ]);

    let next_id = |env_no_git: bool| -> (String, String) {
        let mut cmd = Command::new(rivet_bin());
        cmd.args(["--project", dirs, "next-id", "requirement"]);
        if env_no_git {
            cmd.env("RIVET_NEXTID_NO_GIT", "1");
        }
        let out = cmd.output().expect("next-id");
        assert!(
            out.status.success(),
            "next-id must succeed. stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        (
            String::from_utf8_lossy(&out.stdout).trim().to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        )
    };

    // Git-aware: must clear the burned REQ-994 -> REQ-995, with a stderr note.
    let (id, stderr) = next_id(false);
    assert_eq!(
        id, "REQ-995",
        "next-id must skip past the git-burned REQ-994; got {id}"
    );
    assert!(
        stderr.contains("git history") && stderr.contains("REQ-995"),
        "a skip must emit an explanatory stderr note; got: {stderr}"
    );

    // Escape hatch: RIVET_NEXTID_NO_GIT ignores git history entirely, so the
    // allocation falls back to the (much lower) working-tree maximum.
    let (bare, _) = next_id(true);
    assert_ne!(
        bare, "REQ-995",
        "RIVET_NEXTID_NO_GIT must allocate from the working tree only, ignoring REQ-994"
    );
    assert!(
        bare.starts_with("REQ-") && bare.as_str() < "REQ-994",
        "tree-only id must be below the burned id; got {bare}"
    );
}

// ── REQ-261: feature-model attribute_warnings surfaced by validate ──────────
// rivet: verifies REQ-261

/// Scaffold a project whose feature-model declares an `attribute-schema:` and
/// a per-feature `attributes:` map carrying ONE unknown key (`asil-numric`, a
/// typo of `asil-numeric`). That unknown key bypasses the type/range audit and
/// populates `FeatureModel::attribute_warnings`. Returns the project dir.
fn write_attribute_warning_project(unknown_key: bool) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );

    // `compliance` is declared + valid; the typo'd `asil-numric` is only
    // present in the unknown-key variant of the fixture.
    let unit_attrs = if unknown_key {
        "    attributes:\n      compliance: unece-r157\n      asil-numric: 3\n"
    } else {
        "    attributes:\n      compliance: unece-r157\n"
    };
    let model = format!(
        "kind: feature-model\nroot: app\nattribute-schema:\n  \
         compliance:\n    type: enum\n    values: [unece-r157]\nfeatures:\n  \
         app:\n    group: mandatory\n    children: [unit]\n  \
         unit:\n    group: leaf\n{unit_attrs}"
    );
    std::fs::write(dir.join("artifacts/feature-model.yaml"), model).unwrap();
    // Empty bindings keep the model+binding path clean of unknown-feature /
    // dangling-artifact errors, isolating the attribute-warning behaviour.
    std::fs::write(dir.join("artifacts/bindings.yaml"), "bindings: {}\n").unwrap();
    tmp
}

/// (a) A model with an unknown attribute key surfaces a `warning:`-prefixed
/// line on stderr through `validate --model … --binding …`, and still exits 0
/// (the load succeeded; the warning is advisory without `--strict-variants`).
#[test]
fn validate_model_binding_surfaces_attribute_warning_on_stderr() {
    let tmp = write_attribute_warning_project(true);
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "validate",
            "--model",
            dir.join("artifacts/feature-model.yaml").to_str().unwrap(),
            "--binding",
            dir.join("artifacts/bindings.yaml").to_str().unwrap(),
        ])
        .output()
        .expect("validate --model --binding");

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("warning: feature-model attribute:") && stderr.contains("asil-numric"),
        "unknown attribute key must be surfaced on stderr; stderr:\n{stderr}"
    );
    // Advisory only: exit 0.
    assert!(
        out.status.success(),
        "without --strict-variants the attribute warning must not fail the run; \
         stdout:\n{}\nstderr:\n{stderr}",
        String::from_utf8_lossy(&out.stdout)
    );
}

/// (b) `--strict-variants` escalates the attribute warning to a hard error, so
/// the run exits non-zero.
#[test]
fn validate_strict_variants_escalates_attribute_warning_to_error() {
    let tmp = write_attribute_warning_project(true);
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "validate",
            "--model",
            dir.join("artifacts/feature-model.yaml").to_str().unwrap(),
            "--binding",
            dir.join("artifacts/bindings.yaml").to_str().unwrap(),
            "--strict-variants",
        ])
        .output()
        .expect("validate --strict-variants");

    assert!(
        !out.status.success(),
        "--strict-variants must fail the run when the model has attribute warnings; \
         stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("asil-numric"),
        "the failing run must still name the offending key; stderr:\n{stderr}"
    );
}

/// (c) Regression: a model whose every attribute key IS declared produces no
/// attribute warning and passes clean (exit 0, no `feature-model attribute`
/// line on stderr) even under `--strict-variants`.
#[test]
fn validate_known_attributes_only_produces_no_warning() {
    let tmp = write_attribute_warning_project(false);
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "validate",
            "--model",
            dir.join("artifacts/feature-model.yaml").to_str().unwrap(),
            "--binding",
            dir.join("artifacts/bindings.yaml").to_str().unwrap(),
            "--strict-variants",
        ])
        .output()
        .expect("validate known-only --strict-variants");

    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !stderr.contains("feature-model attribute:"),
        "a model with only declared attribute keys must emit no attribute warning; \
         stderr:\n{stderr}"
    );
    assert!(
        out.status.success(),
        "known-only attributes must pass even under --strict-variants; stdout:\n{}\nstderr:\n{stderr}",
        String::from_utf8_lossy(&out.stdout)
    );
}

/// #812 part 2: the command list was the loudest offender, but the global
/// OPTIONS block had its own 184-character line (`--project`) plus two more
/// over 100. Those are the first thing `-h` shows above the command list.
///
/// `-h` is the scannable surface and must stay tight; `--help` is allowed to
/// carry `long_help` prose, which is what detailed help is for. So this asserts
/// on SHORT help only — the fix was to give `--project` / `--schemas` a
/// one-line short help with the "pass it BEFORE the subcommand" detail moved to
/// `long_help`, and to drop the internal `(TCL design A5)` design reference from
/// `--qualification-mode`'s short line.
#[test]
fn short_help_options_block_stays_scannable() {
    let out = Command::new(rivet_bin())
        .args(["-h"])
        .env("COLUMNS", "9999") // unwrapped, so a long line cannot hide behind wrapping
        .output()
        .expect("rivet -h");
    let help = String::from_utf8_lossy(&out.stdout);

    let mut offenders: Vec<String> = Vec::new();
    for line in help.lines() {
        if line.chars().count() > 100 {
            offenders.push(format!("LEN {}: {}", line.chars().count(), line));
        }
        // Same provenance rule as the command list: internal ids belong in the
        // artifacts, where `rivet get <ID>` answers them and they stay correct.
        let has_req = line.contains("REQ-") && line.chars().any(|c| c.is_ascii_digit());
        let has_issue_ref = line.split_whitespace().any(|w| {
            w.starts_with('#') && w.len() > 3 && w[1..].chars().take(3).all(|c| c.is_ascii_digit())
        });
        if has_req || has_issue_ref {
            offenders.push(format!("REF: {line}"));
        }
    }

    assert!(
        offenders.is_empty(),
        "`rivet -h` must have no line over 100 columns and no REQ/# refs \
         (move detail to long_help, which `--help` still shows); found:\n{}",
        offenders.join("\n")
    );
}

// ── rivet context (issue #811) ──────────────────────────────────────────

/// Bootstrap a fresh dev project in a temp dir so `context` has real
/// input to reason about, without touching the caller's repo.
fn context_test_project() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let out = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("run rivet init for context tests");
    assert!(
        out.status.success(),
        "rivet init must succeed. stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    tmp
}

/// #811 primary ask: `rivet context --stdout` must print the document to
/// stdout and MUST NOT create `.rivet/agent-context.md` — a session-start
/// hook cannot leave an untracked directory behind in the consumer's tree.
///
/// rivet: verifies REQ-297
#[test]
fn context_stdout_does_not_mutate_working_tree() {
    let tmp = context_test_project();
    let dir = tmp.path();

    let out = Command::new(rivet_bin())
        .args(["--project", dir.to_str().unwrap(), "context", "--stdout"])
        .output()
        .expect("run rivet context --stdout");

    assert!(
        out.status.success(),
        "rivet context --stdout must exit 0. stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("# Rivet Agent Context"),
        "--stdout must print the document header, got:\n{stdout}"
    );
    assert!(
        stdout.contains("## Project"),
        "--stdout must print the Project section, got:\n{stdout}"
    );
    // The disk-writing path emits "Generated <path>" on stdout; that
    // banner would corrupt any downstream consumer of the document.
    assert!(
        !stdout.contains("Generated "),
        "--stdout must not print the 'Generated ...' banner (it would \
         corrupt a hook consuming the document); got:\n{stdout}"
    );

    // No `.rivet/` directory should have been created — the entire point
    // of --stdout is that a session-start hook leaves the tree clean.
    let rivet_dir = dir.join(".rivet");
    assert!(
        !rivet_dir.exists(),
        "--stdout must not create .rivet/ (found at {})",
        rivet_dir.display()
    );
}

/// Default (no `--stdout`): behaviour is unchanged — the document lands
/// at `.rivet/agent-context.md` and stdout carries only the banner.
///
/// rivet: verifies REQ-297
#[test]
fn context_default_still_writes_file() {
    let tmp = context_test_project();
    let dir = tmp.path();

    let out = Command::new(rivet_bin())
        .args(["--project", dir.to_str().unwrap(), "context"])
        .output()
        .expect("run rivet context");

    assert!(
        out.status.success(),
        "rivet context must exit 0. stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let context_path = dir.join(".rivet").join("agent-context.md");
    assert!(
        context_path.exists(),
        "default mode must write {}",
        context_path.display()
    );
    let body = std::fs::read_to_string(&context_path).expect("read agent-context.md");
    assert!(
        body.contains("# Rivet Agent Context"),
        "written document must contain the header, got:\n{body}"
    );

    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Generated ") && stdout.contains("agent-context.md"),
        "default mode must print the 'Generated ...' banner, got:\n{stdout}"
    );
}

/// `--brief --stdout` drops the schema/link/rule/commands reference (the
/// stable material better fetched via `rivet docs`), keeping the actual
/// state a hook wants: project, artifact counts, coverage gaps, verdict.
///
/// rivet: verifies REQ-297
#[test]
fn context_brief_is_smaller_and_drops_the_reference() {
    let tmp = context_test_project();
    let dir = tmp.path();

    let full = Command::new(rivet_bin())
        .args(["--project", dir.to_str().unwrap(), "context", "--stdout"])
        .output()
        .expect("run rivet context --stdout");
    let brief = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "context",
            "--stdout",
            "--brief",
        ])
        .output()
        .expect("run rivet context --stdout --brief");

    assert!(full.status.success(), "full --stdout must exit 0");
    assert!(brief.status.success(), "--brief --stdout must exit 0");

    let full = String::from_utf8_lossy(&full.stdout);
    let brief = String::from_utf8_lossy(&brief.stdout);

    // Brief must still carry the state a hook actually needs.
    for header in [
        "# Rivet Agent Context",
        "## Project",
        "## Artifacts",
        "## Coverage",
        "## Validation",
    ] {
        assert!(
            brief.contains(header),
            "--brief must retain '{header}', got:\n{brief}"
        );
    }
    // Brief must drop the stable reference material.
    for dropped in [
        "## Schema",
        "### Link Types",
        "## Traceability Rules",
        "## Commands",
    ] {
        assert!(
            !brief.contains(dropped),
            "--brief must drop '{dropped}' (available via `rivet docs`); got:\n{brief}"
        );
        assert!(
            full.contains(dropped),
            "regression: full mode must still carry '{dropped}'; got:\n{full}"
        );
    }
    assert!(
        brief.len() < full.len(),
        "brief must be strictly smaller than full (brief={}, full={})",
        brief.len(),
        full.len()
    );
}

// #808: silent empty load. A config typo or a wrong root key must not
// yield a green `validate` PASS with `coverage` at 100% — the exact
// "loudest-green over a zero read" trap this defense removes. Four
// regression tests, one per fix site.

/// Helper: fresh project with an `artifacts/` source and the two
/// canonical schemas.
fn empty_load_project(root_yaml: &str, artifact_yaml: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(dir.join("rivet.yaml"), root_yaml).unwrap();
    if !artifact_yaml.is_empty() {
        std::fs::write(dir.join("artifacts/a.yaml"), artifact_yaml).unwrap();
    }
    tmp
}

/// #808 fix #3 (revised) — `rivet.yaml` unknown top-level keys are a
/// Warning by default and an Error under `--strict`. Hard-failing
/// broke downstream projects (sigil ships a legitimate top-level
/// `schemas-path:`), so this is a warn-with-diagnostic rather than
/// a load-time refusal.
///
/// The trap this leaves — a mis-keyed `typo_sources:` also leaves
/// `sources:` unset, so nothing loads — is caught by the sibling
/// `no-sources` diagnostic (see the next test).
///
/// rivet: verifies REQ-294
#[test]
fn rivet_yaml_unknown_top_level_key_warns_and_escalates_under_strict() {
    // Downstream-style config: a legitimate extra top-level key
    // (`schemas-path:` is the sigil case that motivated the softening),
    // paired with a real `sources:` so we isolate the unknown-key
    // signal from the no-sources one.
    let tmp = empty_load_project(
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n\
         schemas-path: schemas\n",
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: X\n    status: draft\n",
    );
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let default = Command::new(rivet_bin())
        .args(["--project", dirs, "validate"])
        .output()
        .expect("validate");
    let default_combined = format!(
        "{}{}",
        String::from_utf8_lossy(&default.stderr),
        String::from_utf8_lossy(&default.stdout),
    );
    assert!(
        default.status.success(),
        "default validate must PASS on an unknown top-level key (downstream projects legitimately carry their own); combined:\n{default_combined}"
    );
    assert!(
        default_combined.contains("unknown-config-key")
            || default_combined.contains("`schemas-path:`"),
        "default validate must surface the unknown-config-key diagnostic; combined:\n{default_combined}"
    );

    let strict = Command::new(rivet_bin())
        .args(["--project", dirs, "validate", "--strict"])
        .output()
        .expect("validate --strict");
    assert!(
        !strict.status.success(),
        "--strict must fail on unknown top-level keys; combined:\n{}{}",
        String::from_utf8_lossy(&strict.stderr),
        String::from_utf8_lossy(&strict.stdout)
    );
}

/// #808 fix (case 2, corrected) — a `rivet.yaml` with zero
/// configured sources (either because `sources:` is unset, spelled
/// wrong, or explicitly `[]`) is exactly the silent-empty-load
/// trigger the naive downgrade of Fix 3 would reopen. Must fire
/// `no-sources` as an **Error by default** — not merely under
/// `--strict`.
///
/// The reproducer here is the exact issue case: `typo_sources:`
/// where `sources:` was meant. `sources:` ends up defaulted (empty),
/// the loop that emits `empty-source` has nothing to iterate, and
/// only this new diagnostic catches the silent state.
///
/// The default-exit assertion is the load-bearing one. Asserting only
/// that the message appears, plus that `--strict` fails, leaves the
/// default path green — and this repo's own Traceability job (the
/// most load-bearing gate in `ci.yml`) runs plain `rivet validate`
/// with no `--strict`. A `--strict`-only escalation would therefore
/// be inert exactly where #808 was found, which is the same
/// weak-green shape the issue is about.
///
/// `no-sources` is deliberately the only one of the four new
/// diagnostics that is Error-by-default; the others have legitimate
/// cases (see
/// `rivet_yaml_unknown_top_level_key_warns_and_escalates_under_strict`,
/// which asserts the sigil-shaped config still exits 0).
/// Zero configured sources does not — `rivet init` always scaffolds
/// `sources:`, so this cannot fire on the happy path.
///
/// rivet: verifies REQ-294
#[test]
fn typoed_sources_key_fires_no_sources_diagnostic() {
    let tmp = empty_load_project(
        "project:\n  name: p\n  schemas: [common, dev]\n\
         typo_sources:\n  - path: artifacts\n    format: generic-yaml\n",
        "",
    );
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let default = Command::new(rivet_bin())
        .args(["--project", dirs, "validate"])
        .output()
        .expect("validate");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&default.stderr),
        String::from_utf8_lossy(&default.stdout),
    );
    assert!(
        combined.contains("no-sources") || combined.contains("declares no `sources:`"),
        "default validate must surface the no-sources diagnostic on a typoed sources key; combined:\n{combined}"
    );
    // The gate must actually BITE without --strict. Surfacing the text
    // while exiting 0 is a weak green: CI reads the exit code, not the
    // prose, so a warning here would leave #808 reproducible in every
    // pipeline that runs plain `rivet validate` — including this repo's.
    assert!(
        !default.status.success(),
        "default validate on a zero-sources config must EXIT NON-ZERO, not just print a warning \
         — a green exit over zero loaded artifacts is the #808 defect itself; combined:\n{combined}"
    );
    // Also proves case-2 is really covered: the mis-keyed config
    // MUST NOT read as PASS/exit-0/no-warnings under --strict.
    let strict = Command::new(rivet_bin())
        .args(["--project", dirs, "validate", "--strict"])
        .output()
        .expect("validate --strict");
    assert!(
        !strict.status.success(),
        "--strict on a mis-keyed sources config must fail — this is the case-2 gap #808 exists to close; combined:\n{}{}",
        String::from_utf8_lossy(&strict.stderr),
        String::from_utf8_lossy(&strict.stdout)
    );
}

/// #808 fix #2 — near-miss root key. A generic-yaml file whose only
/// top-level key is `requirements:` (a plausible typo for
/// `artifacts:`) must surface as an `artifact-root-key-near-miss`
/// Warning at validate time, escalating to Error under `--strict`.
///
/// rivet: verifies REQ-294
#[test]
fn validate_flags_generic_yaml_near_miss_root_key() {
    let tmp = empty_load_project(
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
        "requirements:\n  - id: REQ-001\n    type: requirement\n    title: X\n    status: draft\n",
    );
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let default = Command::new(rivet_bin())
        .args(["--project", dirs, "validate"])
        .output()
        .expect("validate");
    let default_stderr_stdout = format!(
        "{}{}",
        String::from_utf8_lossy(&default.stderr),
        String::from_utf8_lossy(&default.stdout),
    );
    assert!(
        default.status.success(),
        "default validate must PASS (warning-severity, non-fatal); combined:\n{default_stderr_stdout}"
    );
    assert!(
        default_stderr_stdout.contains("artifact-root-key-near-miss")
            || default_stderr_stdout.contains("top-level `requirements:`"),
        "default validate must surface the near-miss diagnostic so the user sees it; combined:\n{default_stderr_stdout}"
    );

    let strict = Command::new(rivet_bin())
        .args(["--project", dirs, "validate", "--strict"])
        .output()
        .expect("validate --strict");
    assert!(
        !strict.status.success(),
        "--strict must fail on the near-miss (compliance-gate mode); combined:\n{}{}",
        String::from_utf8_lossy(&strict.stderr),
        String::from_utf8_lossy(&strict.stdout)
    );
}

/// A misspelled `artifacts:` key in one file of a source that still loads
/// other artifacts. empty-source cannot fire (the source is not empty), so
/// before this fix the file vanished with no diagnostic at all. Found by
/// the yaml_footguns fuzz target on main 08db01fd.
///
/// rivet: verifies REQ-294
#[test]
fn validate_flags_misspelled_artifacts_root_key() {
    let tmp = empty_load_project(
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: X\n    status: draft\n",
    );
    let dir = tmp.path();
    std::fs::write(
        dir.join("artifacts/b.yaml"),
        "artifcats:\n  - id: REQ-002\n    type: requirement\n    title: Y\n    status: draft\n",
    )
    .unwrap();
    let dirs = dir.to_str().unwrap();

    let default = Command::new(rivet_bin())
        .args(["--project", dirs, "validate"])
        .output()
        .expect("validate");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&default.stderr),
        String::from_utf8_lossy(&default.stdout),
    );
    assert!(
        default.status.success(),
        "default validate must PASS (warning-severity); combined:\n{combined}"
    );
    assert!(
        combined.contains("has top-level `artifcats:` — did you mean `artifacts:`?"),
        "validate must report the misspelled key as a diagnostic (a log line is not \
         enough: it does not count toward --strict); combined:\n{combined}"
    );

    let strict = Command::new(rivet_bin())
        .args(["--project", dirs, "validate", "--strict"])
        .output()
        .expect("validate --strict");
    assert!(
        !strict.status.success(),
        "--strict must fail on the misspelled key; combined:\n{}{}",
        String::from_utf8_lossy(&strict.stderr),
        String::from_utf8_lossy(&strict.stdout)
    );
}

/// #808 fix #1 — empty source (path exists, no artifacts produced) is
/// a warning by default and an error under `--strict`.
///
/// rivet: verifies REQ-294
#[test]
fn validate_flags_empty_source() {
    // Source path exists but produces nothing (no files at all).
    let tmp = empty_load_project(
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
        "",
    );
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let default = Command::new(rivet_bin())
        .args(["--project", dirs, "validate"])
        .output()
        .expect("validate");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&default.stderr),
        String::from_utf8_lossy(&default.stdout),
    );
    assert!(
        combined.contains("empty-source") || combined.contains("loaded 0 artifacts"),
        "default validate must surface the empty-source diagnostic; combined:\n{combined}"
    );

    let strict = Command::new(rivet_bin())
        .args(["--project", dirs, "validate", "--strict"])
        .output()
        .expect("validate --strict");
    assert!(
        !strict.status.success(),
        "--strict must fail on empty-source so a CI gate catches the silent-empty-load; combined:\n{}{}",
        String::from_utf8_lossy(&strict.stderr),
        String::from_utf8_lossy(&strict.stdout)
    );
}

/// #808 fix #4 — coverage must render `n/a` for empty-scope rules
/// (never `100.0%`) and exit non-zero under `--strict-empty` and under
/// `--fail-under` when the load was empty.
///
/// rivet: verifies REQ-294
#[test]
fn coverage_prints_n_a_and_exits_nonzero_on_empty_load() {
    let tmp = empty_load_project(
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
        "",
    );
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    // Text mode: `n/a` (never `100.0%`) for each rule, and a lead-in
    // banner naming the empty-load state.
    let text = Command::new(rivet_bin())
        .args(["--project", dirs, "coverage"])
        .output()
        .expect("coverage");
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(
        stdout.contains("No artifacts loaded"),
        "the coverage banner must name the empty-load state; stdout:\n{stdout}"
    );
    assert!(
        stdout.contains("n/a%"),
        "empty-scope rules must render as n/a, not 100.0%; stdout:\n{stdout}"
    );
    assert!(
        !stdout.contains("100.0%"),
        "coverage must NOT print 100% for a zero-denominator load — #808 regression; stdout:\n{stdout}"
    );

    // JSON mode: percentages are null, empty_scope is true.
    let json = Command::new(rivet_bin())
        .args(["--project", dirs, "coverage", "--format", "json"])
        .output()
        .expect("coverage --format json");
    let json_stdout = String::from_utf8_lossy(&json.stdout);
    let v: serde_json::Value = serde_json::from_str(&json_stdout).expect("coverage JSON parseable");
    assert_eq!(
        v["overall"]["empty_scope"],
        serde_json::Value::Bool(true),
        "overall.empty_scope must be true; got {v:#?}"
    );
    assert_eq!(
        v["overall"]["percentage"],
        serde_json::Value::Null,
        "overall.percentage must be null for empty scope; got {v:#?}"
    );
    for rule in v["rules"].as_array().expect("rules array") {
        assert_eq!(
            rule["empty_scope"],
            serde_json::Value::Bool(true),
            "each rule.empty_scope must be true when empty; got {rule:#?}"
        );
        assert_eq!(
            rule["percentage"],
            serde_json::Value::Null,
            "each rule.percentage must be null when empty; got {rule:#?}"
        );
    }

    // --strict-empty: exit non-zero.
    let strict = Command::new(rivet_bin())
        .args(["--project", dirs, "coverage", "--strict-empty"])
        .output()
        .expect("coverage --strict-empty");
    assert!(
        !strict.status.success(),
        "--strict-empty must exit non-zero on empty load; stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&strict.stdout),
        String::from_utf8_lossy(&strict.stderr)
    );

    // --fail-under: also exit non-zero (the historical "100% overall"
    // would have trivially satisfied any threshold; that's the trap).
    let threshold = Command::new(rivet_bin())
        .args(["--project", dirs, "coverage", "--fail-under", "50"])
        .output()
        .expect("coverage --fail-under");
    assert!(
        !threshold.status.success(),
        "--fail-under on empty load must exit non-zero — refusing to declare a passing gate over zero data; stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&threshold.stdout),
        String::from_utf8_lossy(&threshold.stderr)
    );
}
/// #854 (REQ-312): when external loading fails, cross-ref resolution never
/// runs — and the summary used to report `0 broken cross-refs`, which reads as
/// "the cross-repo graph is clean" when it means "the graph was never checked".
///
/// On the reporting project that cost a real diagnosis: 38 of 50 errors were
/// artifacts of the poisoned state and 12 genuine dangling refs were invisible
/// behind them, all beside a confident `0 broken cross-refs`.
///
/// Same shape as REQ-309 (a zero denominator rendering as 100%) and REQ-290
/// (an empty scan reading as a pass): an unrun check must never be
/// indistinguishable from a passing one.
///
/// rivet: verifies REQ-312
#[test]
fn a_dead_external_path_reports_cross_refs_not_checked_not_zero() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: dp\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n\
         externals:\n  ghost:\n    git: https://example.invalid/x.git\n\
         \x20   path: /nonexistent/definitely/not/here\n    prefix: ghost\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n\
         \x20   status: draft\n    links:\n      - type: traces-to\n\
         \x20       target: ghost:SPAR-REQ-001\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "validate"])
        .output()
        .expect("validate");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    // The premise: this fixture really does produce an unresolved-target error.
    // Without it the assertion below could pass on a run that found nothing.
    assert!(
        combined.contains("does not exist"),
        "fixture must produce an unresolved cross-repo target; combined:\n{combined}"
    );
    assert!(
        combined.contains("cross-refs NOT CHECKED"),
        "a failed external load must report cross-refs as NOT CHECKED; combined:\n{combined}"
    );
    assert!(
        !combined.contains("0 broken cross-refs"),
        "must not report a cross-ref count that resolution never produced; combined:\n{combined}"
    );
}

/// The counterpart: a project with no externals at all still reports normally.
/// Without this, the fix could have made every run say NOT CHECKED and the
/// test above would still pass.
///
/// rivet: verifies REQ-312
#[test]
fn a_project_without_externals_still_reports_a_normal_summary() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: n\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n\
         \x20   status: draft\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "validate"])
        .output()
        .expect("validate");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !combined.contains("NOT CHECKED"),
        "a project with no externals has nothing to check and must not be \
         flagged as unchecked; combined:\n{combined}"
    );
    assert!(combined.contains("Result: PASS"));
}

/// REQ-313 / #856: an acceptance criterion declared `blocked-by` the release
/// its own artifact is scoped to is a deadlock — the release cannot be cut
/// until the artifact verifies, and the artifact cannot verify until that
/// release ships.
///
/// The reporter hit exactly this and caught it only by re-reading the artifact
/// three weeks later: `validate` passed and `release status` said "not yet
/// verified", with nothing indicating it would stay that way forever.
///
/// Error rather than warning, because unlike a block on some OTHER release
/// this one can never be discharged — there is no in-flight state where it is
/// acceptable.
///
/// rivet: verifies REQ-313
#[test]
fn a_criterion_blocked_by_its_own_release_is_a_deadlock_error() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        r#"project:
  name: ac
  schemas: [common, dev]
sources:
  - path: artifacts
    format: generic-yaml
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        r#"artifacts:
  - id: FEAT-001
    type: feature
    title: t
    status: approved
    release: v3.2.6
    fields:
      acceptance-criteria:
        - text: "Given the next release, When it completes, Then X"
          status: blocked
          blocked-by: v3.2.6
"#,
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "validate"])
        .output()
        .expect("validate");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        combined.contains("criterion-blocked-by-own-release") || combined.contains("deadlock"),
        "a self-blocking criterion must be reported as a deadlock; combined:\n{combined}"
    );
    assert!(
        !out.status.success(),
        "it must fail the run, not merely mention it; combined:\n{combined}"
    );
}

/// The counterpart: a criterion blocked on a DIFFERENT release is a legitimate
/// in-flight declaration and must not error. Without this the check could have
/// flagged every blocked criterion and the test above would still pass.
///
/// rivet: verifies REQ-313
#[test]
fn a_criterion_blocked_by_another_release_is_not_an_error() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        r#"project:
  name: ac
  schemas: [common, dev]
sources:
  - path: artifacts
    format: generic-yaml
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        r#"artifacts:
  - id: FEAT-001
    type: feature
    title: t
    status: approved
    release: v3.2.6
    fields:
      acceptance-criteria:
        - text: "Given the follow-up, When it ships, Then X"
          status: blocked
          blocked-by: v3.3.0
"#,
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "validate"])
        .output()
        .expect("validate");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !combined.contains("criterion-blocked-by-own-release"),
        "a block on a different release is legitimate; combined:\n{combined}"
    );
    assert!(out.status.success(), "combined:\n{combined}");
}

/// REQ-313: the object form used to be dropped from the gherkin export without
/// a word — `as_str()` returned None and the loop skipped it, so the .feature
/// file carried a header and no scenarios at all.
///
/// rivet: verifies REQ-313
#[test]
fn gherkin_export_renders_object_form_criteria_instead_of_dropping_them() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        r#"project:
  name: ac
  schemas: [common, dev]
sources:
  - path: artifacts
    format: generic-yaml
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        r#"artifacts:
  - id: FEAT-002
    type: feature
    title: t
    status: approved
    release: v9.9.9
    fields:
      acceptance-criteria:
        - text: "Given the next release, When it completes, Then delta returns 200"
          status: blocked
          blocked-by: v1.0.0
"#,
    )
    .unwrap();

    let outdir = dir.join("gherkin");
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "export",
            "--format",
            "gherkin",
            "--output",
            outdir.to_str().unwrap(),
        ])
        .output()
        .expect("export");
    assert!(out.status.success());

    let feature = std::fs::read_to_string(outdir.join("feat_002.feature"))
        .expect("feature file for FEAT-002");
    assert!(
        feature.contains("delta returns 200"),
        "the criterion prose must survive the export; got:\n{feature}"
    );
    assert!(
        feature.contains("Scenario:"),
        "it must produce a scenario, not just a header; got:\n{feature}"
    );
    assert!(
        feature.contains("@blocked"),
        "a declared-blocked criterion must be tagged so a reader can tell it \
         from one expected to pass; got:\n{feature}"
    );
}

/// REQ-310 / #852: `validate --explain` printed `from one of []` for a rule
/// that omits `from-types`, which reads unambiguously as "no artifact type may
/// source this link" — i.e. structurally unsatisfiable. The reporter concluded
/// exactly that and was about to file a schema gap; `dev`'s `verification`
/// type declares `verifies -> [requirement]` and adding one flips the line to
/// satisfied immediately.
///
/// The two conditions must be distinguishable in the OUTPUT, not just in the
/// reader's head: a rule that did not enumerate its sources, and a rule nothing
/// can satisfy.
///
/// rivet: verifies REQ-310
#[test]
fn explain_derives_the_source_set_when_a_rule_omits_from_types() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        r#"project:
  name: e
  schemas: [common, dev]
sources:
  - path: artifacts
    format: generic-yaml
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        r#"artifacts:
  - id: REQ-001
    type: requirement
    title: t
    status: draft
"#,
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "validate", "--explain", "REQ-001"])
        .output()
        .expect("explain");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    // Premise: the verifies rule really is reported as missing here, otherwise
    // the assertion below could pass on output that never mentioned it.
    assert!(
        combined.contains("verifies"),
        "fixture must exercise the verifies rule; combined:\n{combined}"
    );
    assert!(
        !combined.contains("'verifies' from one of []"),
        "an omitted from-types must not render as an empty set — it reads as \
         'unsatisfiable', which is a different condition; combined:\n{combined}"
    );
    assert!(
        combined.contains("verification"),
        "the source set must be derived from types declaring the link; \
         combined:\n{combined}"
    );
}

/// The other half: a rule whose link genuinely nothing can source must SAY so,
/// rather than being indistinguishable from a rule that merely omitted its
/// from-types. Without this the fix could have replaced one silence with
/// another.
///
/// rivet: verifies REQ-310
#[test]
fn explain_names_a_genuinely_unsatisfiable_rule_as_such() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::create_dir_all(dir.join("schemas")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        r#"project:
  name: u
  schemas: [common, dev, ghostrule]
schemas-dir: schemas
sources:
  - path: artifacts
    format: generic-yaml
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("schemas/ghostrule.yaml"),
        r#"schema:
  name: ghostrule
  version: 0.1.0
traceability-rules:
  - name: impossible-rule
    description: needs a link nothing can source
    source-type: requirement
    required-backlink: nonexistent-link-type
    severity: warning
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        r#"artifacts:
  - id: REQ-001
    type: requirement
    title: t
    status: draft
"#,
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "validate", "--explain", "REQ-001"])
        .output()
        .expect("explain");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        combined.contains("unsatisfiable"),
        "a rule nothing can source must be named as unsatisfiable; \
         combined:\n{combined}"
    );
    assert!(
        !combined.contains("'nonexistent-link-type' from one of []"),
        "it must not fall back to the empty-set rendering; combined:\n{combined}"
    );
}

/// REQ-311 / #853: `rivet sync` always fetched each external's `ref:` head and
/// never read `rivet.lock`, so a consumer's committed lock pinned for
/// provenance while its federated CI validated against whatever the sibling
/// repos' heads happened to be. A sibling force-push, artifact rename or bad
/// commit silently changed what CI saw, and a run could not be reproduced.
///
/// The reporter's workaround was to make synth's federated job NON-required and
/// document the coupling in a comment — the tell that the tool could not
/// express what the workflow needed.
///
/// Builds a two-commit upstream and pins the lock to the OLDER one, so a pass
/// cannot be an accident of the head happening to match.
///
/// rivet: verifies REQ-311
#[test]
fn sync_locked_checks_out_the_pinned_commit_not_the_ref_head() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let up = tmp.path().join("upstream");
    std::fs::create_dir_all(up.join("artifacts")).unwrap();

    let git = |args: &[&str], cwd: &std::path::Path| {
        let out = Command::new("git")
            .args(args)
            .current_dir(cwd)
            .output()
            .expect("git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    git(&["init", "-q", "-b", "main"], &up);
    std::fs::write(
        up.join("rivet.yaml"),
        "project:\n  name: up\n  schemas: [common, dev]\nsources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        up.join("artifacts/a.yaml"),
        "artifacts:\n  - id: UP-001\n    type: requirement\n    title: first\n    status: draft\n",
    )
    .unwrap();
    git(&["add", "-A"], &up);
    git(
        &[
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "commit",
            "-qm",
            "first",
        ],
        &up,
    );
    let old = git(&["rev-parse", "HEAD"], &up);
    std::fs::write(
        up.join("artifacts/a.yaml"),
        "artifacts:\n  - id: UP-001\n    type: requirement\n    title: second\n    status: draft\n",
    )
    .unwrap();
    git(&["add", "-A"], &up);
    git(
        &[
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "commit",
            "-qm",
            "second",
        ],
        &up,
    );
    let new = git(&["rev-parse", "HEAD"], &up);
    assert_ne!(old, new, "fixture must have two distinct commits");

    let consumer = tmp.path().join("consumer");
    std::fs::create_dir_all(consumer.join("artifacts")).unwrap();
    let url = format!("file://{}", up.display());
    std::fs::write(
        consumer.join("rivet.yaml"),
        format!(
            "project:\n  name: c\n  schemas: [common, dev]\nsources:\n  - path: artifacts\n    format: generic-yaml\nexternals:\n  up:\n    git: {url}\n    ref: main\n    prefix: up\n"
        ),
    )
    .unwrap();
    std::fs::write(
        consumer.join("artifacts/a.yaml"),
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n    status: draft\n",
    )
    .unwrap();
    // pinned deliberately to the OLDER commit
    std::fs::write(
        consumer.join("rivet.lock"),
        format!("pins:\n  up:\n    git: {url}\n    commit: {old}\n    prefix: up\n"),
    )
    .unwrap();

    let cdir = consumer.to_str().unwrap();
    // Premise: a plain sync floats to the head, which is the reported defect.
    let out = Command::new(rivet_bin())
        .args(["--project", cdir, "sync"])
        .output()
        .expect("sync");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let head = git(&["rev-parse", "HEAD"], &consumer.join(".rivet/repos/up"));
    assert_eq!(head, new, "a plain sync tracks the ref head");

    // --locked must land on the pin instead.
    let out = Command::new(rivet_bin())
        .args(["--project", cdir, "sync", "--locked"])
        .output()
        .expect("sync --locked");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let head = git(&["rev-parse", "HEAD"], &consumer.join(".rivet/repos/up"));
    assert_eq!(
        head, old,
        "--locked must check out the commit recorded in rivet.lock"
    );
}

/// `--locked` fails rather than floating when it cannot honour the lock, which
/// is the whole point: silently falling back to a branch head is the behaviour
/// that made a committed lock decorative.
///
/// rivet: verifies REQ-311
#[test]
fn sync_locked_refuses_to_float_when_it_cannot_honour_the_lock() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: c\n  schemas: [common, dev]\nsources:\n  - path: artifacts\n    format: generic-yaml\nexternals:\n  up:\n    git: https://example.invalid/x.git\n    ref: main\n    prefix: up\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n    status: draft\n",
    )
    .unwrap();

    // no lockfile at all
    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "sync", "--locked"])
        .output()
        .expect("sync");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!out.status.success(), "combined:\n{combined}");
    assert!(combined.contains("no rivet.lock"), "combined:\n{combined}");

    // lockfile present but the external has no pin
    std::fs::write(dir.join("rivet.lock"), "pins: {}\n").unwrap();
    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "sync", "--locked"])
        .output()
        .expect("sync");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!out.status.success(), "combined:\n{combined}");
    assert!(combined.contains("has no pin"), "combined:\n{combined}");

    // --locked and --local are contradictory
    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "sync", "--locked", "--local"])
        .output()
        .expect("sync");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!out.status.success(), "combined:\n{combined}");
    assert!(combined.contains("contradictory"), "combined:\n{combined}");
}

/// `rivet schema validate` must resolve `required-backlink` against link-type
/// INVERSES, not just forward names (#876).
///
/// The built-in `safety-case` preset declares `supports`/`inverse: supported-by`
/// and rules that name the inverse. Checking those against the forward-name set
/// reported two errors on a preset with no local customisation at all.
///
/// rivet: verifies REQ-322
#[test]
fn schema_validate_resolves_inverse_backlink_names() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let init = Command::new(rivet_bin())
        .args(["init", "--dir", dirs])
        .output()
        .expect("run rivet init");
    assert!(init.status.success(), "init must exit 0");

    let cfg = dir.join("rivet.yaml");
    let text = std::fs::read_to_string(&cfg).expect("read rivet.yaml");
    std::fs::write(
        &cfg,
        text.replace("    - dev\n", "    - dev\n    - safety-case\n"),
    )
    .expect("enable safety-case");

    let out = Command::new(rivet_bin())
        .args(["-p", dirs, "schema", "validate"])
        .output()
        .expect("run rivet schema validate");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    assert!(
        !combined.contains("not a known link type"),
        "a built-in preset must validate clean; got:\n{combined}"
    );
    assert!(
        out.status.success(),
        "schema validate must exit 0 on a clean built-in preset; got:\n{combined}"
    );
}

/// The other half of #876: `rivet schema validate` printed `Result: N error(s)`
/// and exited 0 regardless, so it could never gate anything.
///
/// This pins that a genuinely unknown backlink — neither a forward name nor a
/// declared inverse — is still an error AND still fails the process. Without
/// it, widening the accepted set could quietly turn the check into a no-op.
///
/// rivet: verifies REQ-322
#[test]
fn schema_validate_fails_the_process_on_a_real_error() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let init = Command::new(rivet_bin())
        .args(["init", "--dir", dirs])
        .output()
        .expect("run rivet init");
    assert!(init.status.success(), "init must exit 0");

    let schemas = dir.join("schemas");
    std::fs::create_dir_all(&schemas).expect("create schemas dir");
    std::fs::write(
        schemas.join("bogus.yaml"),
        "\
schema:
  name: bogus
  version: \"0.1.0\"
  description: Fixture naming a backlink that resolves nowhere
artifact-types:
  - name: widget
    description: A widget
link-types:
  - name: uses
    inverse: used-by
    description: Widget uses widget
    source-types: [widget]
    target-types: [widget]
traceability-rules:
  - name: widget-needs-nonsense
    description: Names a backlink that is neither a forward name nor an inverse
    source-type: widget
    required-backlink: no-such-inverse
",
    )
    .expect("write bogus schema");

    let cfg = dir.join("rivet.yaml");
    let text = std::fs::read_to_string(&cfg).expect("read rivet.yaml");
    std::fs::write(
        &cfg,
        text.replace("    - dev\n", "    - dev\n    - bogus\n"),
    )
    .expect("enable bogus schema");

    let out = Command::new(rivet_bin())
        .args([
            "-p",
            dirs,
            "--schemas",
            schemas.to_str().unwrap(),
            "schema",
            "validate",
        ])
        .output()
        .expect("run rivet schema validate");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    assert!(
        combined.contains("no-such-inverse"),
        "an unknown backlink must still be reported; got:\n{combined}"
    );
    assert!(
        !out.status.success(),
        "schema validate must FAIL the process when it reports errors; got:\n{combined}"
    );
}

/// `rivet commits` must report an artifact that a merged commit claims to
/// implement but which is still sitting at `proposed`/`draft` (REQ-315).
///
/// A trailer is a LINK, not a state transition. `rivet commits` already checks
/// that trailers name real artifacts; nothing checked the converse, so shipped
/// scope reported as unshipped and release readiness — a query over `release:`
/// plus `status` — read as further away than it was.
///
/// rivet: verifies REQ-315
#[test]
fn commits_reports_trailer_named_artifacts_left_unadvanced() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();

    let init = Command::new(rivet_bin())
        .args(["init", "--dir", dirs])
        .output()
        .expect("run rivet init");
    assert!(init.status.success(), "init must exit 0");

    // IDs must be `PREFIX-<number>`; a name like `REQ-SHIPPED` is not parsed
    // out of a trailer at all, which would make this fixture exercise nothing.
    std::fs::write(
        dir.join("artifacts").join("requirements.yaml"),
        "\
artifacts:
  - id: REQ-001
    type: requirement
    title: Named by a commit trailer but never advanced
    status: proposed
  - id: REQ-002
    type: requirement
    title: No commit claims this one
    status: proposed
",
    )
    .expect("write artifacts");

    // `rivet init` writes no `commits:` section, and the command requires one.
    let cfg = dir.join("rivet.yaml");
    let mut text = std::fs::read_to_string(&cfg).expect("read rivet.yaml");
    text.push_str(
        r#"
commits:
  format: trailers
  trailers:
    Implements: implements
    Fixes: fixes
  exempt-types:
    - chore
  skip-trailer: "Trace: skip"
"#,
    );
    std::fs::write(&cfg, text).expect("add commits section");

    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .expect("run git");
        assert!(out.status.success(), "git {args:?} failed");
    };
    git(&["init", "-q"]);
    git(&["config", "user.email", "t@example.com"]);
    git(&["config", "user.name", "T"]);
    git(&["add", "-A"]);
    git(&[
        "commit",
        "-q",
        "-m",
        "feat(x): ship it\n\nImplements: REQ-001",
    ]);

    let run = |extra: &[&str]| {
        let mut args = vec!["-p", dirs, "commits"];
        args.extend_from_slice(extra);
        let out = Command::new(rivet_bin())
            .args(&args)
            .output()
            .expect("run rivet commits");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.success(), text)
    };

    let (ok, combined) = run(&[]);

    // Guard against a vacuous run: if the trailer never linked, the drift
    // section below could be absent for the wrong reason entirely.
    assert!(
        combined.contains("Linked:          1"),
        "fixture must produce exactly one LINKED commit, else this test proves \
         nothing; got:\n{combined}"
    );

    let section = combined
        .split("Artifacts named by a commit but not advanced:")
        .nth(1)
        .unwrap_or("")
        .split("\n\n")
        .next()
        .unwrap_or("")
        .to_string();
    assert!(
        section.contains("REQ-001"),
        "an artifact named by an Implements trailer but left at `proposed` must \
         be reported; got:\n{combined}"
    );
    // Scoped to the section: REQ-002 legitimately appears elsewhere in the
    // report (the no-commit-coverage list), so a whole-output check would be
    // satisfied by the wrong text.
    assert!(
        !section.contains("REQ-002"),
        "an artifact no commit claims must NOT be reported as drifted; \
         section was:\n{section}"
    );
    assert!(
        ok,
        "drift alone must not fail the default run — a genuinely partial \
         implementation may carry a trailer; got:\n{combined}"
    );

    let (strict_ok, strict_text) = run(&["--strict"]);
    assert!(
        !strict_ok,
        "--strict must fail on trailer/status drift so CI can enforce it; \
         got:\n{strict_text}"
    );
}

/// #807 Defect 2 / REQ-306: `check verification-evidence` asserted only that a
/// function of that NAME existed somewhere in the scanned tree, never that the
/// name belonged to a real test.
///
/// Two false passes follow, and the check is satisfiable by exactly the stub it
/// exists to catch:
///   * an EMPTY `#[test] fn <name>() {}` — the reporter's proof; dropping one
///     into `tests/` made a finding disappear,
///   * a plain non-test `fn <name>()` helper, since the extractor collected
///     every `fn` in the file.
///
/// rivet: verifies REQ-306
/// rivet: verifies REQ-295
#[test]
fn check_verification_evidence_rejects_hollow_and_non_test_names() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/lib.rs"),
        "#[test]\n\
         fn genuine_test() { assert!(1 + 1 == 2); }\n\
         \n\
         // The stub the check exists to catch, offered as its own evidence.\n\
         #[test]\n\
         fn hollow_test() {}\n\
         \n\
         // Not a test at all — a helper that merely shares the name.\n\
         fn helper_shaped_name() { let _ = 1; }\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: FV-001\n    type: requirement\n    title: v\n    status: implemented\n    \
             fields:\n      steps:\n        \
             - run: \"cargo test -p p genuine_test\"\n        \
             - run: \"cargo test -p p hollow_test\"\n        \
             - run: \"cargo test -p p helper_shaped_name\"\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "check",
            "verification-evidence",
            "--format",
            "json",
        ])
        .output()
        .expect("check");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");

    // Vacuity guard: if the steps did not parse, every assertion below would
    // hold for the wrong reason.
    assert_eq!(
        v["named_test_steps_checked"], 3,
        "all three cargo-test steps must be parsed and checked; got {v}"
    );

    let missing: Vec<&str> = v["missing"]
        .as_array()
        .expect("missing array")
        .iter()
        .filter_map(|m| m["filter"].as_str())
        .collect();
    assert!(
        missing.contains(&"hollow_test"),
        "an empty #[test] body is not evidence; missing was {missing:?}"
    );
    assert!(
        missing.contains(&"helper_shaped_name"),
        "a non-test fn is not evidence; missing was {missing:?}"
    );
    assert!(
        !missing.contains(&"genuine_test"),
        "a real, non-empty #[test] must still count; missing was {missing:?}"
    );
    assert!(
        !out.status.success(),
        "must exit non-zero when a step's evidence is hollow"
    );
}

/// REQ-320 (#871 part 2): a project may declare a preset rule as one it does
/// not model, and that declaration must FAIL when it stops being true.
///
/// Adopting `aspice` for SWE.1/SWE.6 drags in SWE.2/3/4 rows a project may
/// never intend to satisfy. Before this there was nowhere to say so, and an
/// unmodelled level rendered as an empty row forever — indistinguishable from
/// one someone forgot.
///
/// The staleness half is the point. An exemption that outlives its reason is
/// the same defect as the 100% it replaced: a number that stopped meaning what
/// it says. So a declared-unmodelled rule that acquires a population is an
/// ERROR, not a quiet re-inclusion.
///
/// rivet: verifies REQ-320
#[test]
fn coverage_declares_unmodelled_rules_and_fails_when_stale() {
    let write_project = |dir: &std::path::Path, declared: &str| {
        std::fs::create_dir_all(dir.join("artifacts")).unwrap();
        std::fs::write(
            dir.join("rivet.yaml"),
            format!(
                "project:\n  name: p\n  schemas: [common, dev]\n\
                 sources:\n  - path: artifacts\n    format: generic-yaml\n\
                 coverage:\n  unmodelled-rules:\n    - rule: {declared}\n      \
                 reason: modelled in a parallel spine, by design\n"
            ),
        )
        .unwrap();
        std::fs::write(
            dir.join("artifacts/a.yaml"),
            "artifacts:\n  \
             - id: REQ-001\n    type: requirement\n    title: t\n    status: draft\n",
        )
        .unwrap();
    };
    let run = |dir: &std::path::Path| {
        let out = Command::new(rivet_bin())
            .args([
                "--project",
                dir.to_str().unwrap(),
                "coverage",
                "--format",
                "json",
            ])
            .output()
            .expect("coverage");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        (out.status.success(), text)
    };

    // ── Happy path: `decision-justification` has an empty population in this
    // fixture (no design-decision artifacts), which is exactly the case the
    // requirement is about — an unmodelled level, not a forgotten one.
    let tmp_ok = tempfile::tempdir().expect("temp dir");
    write_project(tmp_ok.path(), "decision-justification");
    let (ok, text) = run(tmp_ok.path());
    assert!(
        text.contains("decision-justification"),
        "a declared rule must still be NAMED, not dropped — a hidden rule is \
         the failure this replaces; got:\n{text}"
    );
    assert!(
        text.contains("unmodelled"),
        "the rule must be marked as declared-unmodelled so a reader can tell it \
         from an empty population nobody claimed; got:\n{text}"
    );
    assert!(
        ok,
        "a truthful declaration must not fail the run; got:\n{text}"
    );

    // ── Stale: `requirement-verification` HAS a population here (REQ-001), so
    // declaring it unmodelled is a claim contradicted by the artifacts.
    let tmp_stale = tempfile::tempdir().expect("temp dir");
    write_project(tmp_stale.path(), "requirement-verification");
    let (stale_ok, stale_text) = run(tmp_stale.path());
    assert!(
        stale_text.contains("stale") || stale_text.contains("no longer"),
        "a declaration contradicted by a real population must say so; \
         got:\n{stale_text}"
    );
    assert!(
        !stale_ok,
        "a stale unmodelled declaration must FAIL — an exemption that outlives \
         its reason is the defect it replaced; got:\n{stale_text}"
    );
}

// ── #880: rivet add --id — the caller names the artifact ────────────────
//
// Without --id, `rivet add` picks the next number in some pre-existing series,
// and title/tags/target-file/--field id= all fail to influence it. The issue
// documents the workaround (hand-edit the id: line) as the exact thing the
// project's own guidance forbids. --id closes the workaround: the caller
// asserts the ID, and the tool validates shape and uniqueness before writing.

fn write_min_project(dir: &std::path::Path) {
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: t\n  version: \"0.1.0\"\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("artifacts").join("r.yaml"),
        "artifacts:\n  \
         - id: REQ-PIN-001\n    type: requirement\n    title: seed\n    status: draft\n",
    )
    .unwrap();
}

/// #880 happy path: `--id REQ-DRV-GRAPH-001` is honored verbatim on a repo
/// whose existing series is REQ-PIN-*, defeating the derived-ID surprise the
/// issue documents.
#[test]
fn add_id_flag_honors_explicit_id() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    write_min_project(dir);

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "add",
            "--type",
            "requirement",
            "--title",
            "The assembler is released, or a layers repository has nothing to consume",
            "--status",
            "draft",
            "--id",
            "REQ-DRV-GRAPH-001",
        ])
        .output()
        .expect("rivet add");
    assert!(
        out.status.success(),
        "add --id must succeed on a well-formed unique id; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("REQ-DRV-GRAPH-001"),
        "the printed id must be the caller's; got: {stdout}"
    );
    let yaml = std::fs::read_to_string(dir.join("artifacts").join("r.yaml")).unwrap();
    assert!(
        yaml.contains("id: REQ-DRV-GRAPH-001"),
        "the file must carry the caller's id, not a derived one; got:\n{yaml}"
    );
    assert!(
        !yaml.contains("REQ-PIN-002"),
        "no next-in-series id must be picked when --id is given; got:\n{yaml}"
    );
}

/// #880 uniqueness: --id collides with an existing artifact -> hard error,
/// nothing written. Piggybacks on the existing validate_add uniqueness check
/// so behavior stays consistent with a hand-edited duplicate.
#[test]
fn add_id_flag_rejects_duplicate_id() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    write_min_project(dir);

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "add",
            "--type",
            "requirement",
            "--title",
            "collides with the seed",
            "--status",
            "draft",
            "--id",
            "REQ-PIN-001",
        ])
        .output()
        .expect("rivet add");
    assert!(
        !out.status.success(),
        "duplicate --id must fail; stdout: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("already exists"),
        "the error must name the uniqueness failure; got: {stderr}"
    );
    let yaml = std::fs::read_to_string(dir.join("artifacts").join("r.yaml")).unwrap();
    let count = yaml.matches("REQ-PIN-001").count();
    assert_eq!(
        count, 1,
        "no second block may be appended on rejection; got:\n{yaml}"
    );
}

/// #880 shape: a lowercase, whitespace-containing, or ill-shaped id is refused
/// up-front with a message a caller can act on. Bad-id inputs are grouped in
/// one test so the shape contract is discoverable in one place.
///
/// Values are passed as `--id=VALUE` (equals form) because bare `--id -REQ-001`
/// would be consumed by clap as an unknown short flag before our validator saw
/// it. The equals form is the shape a caller reaches for once they hit that,
/// so testing it is closer to the real recovery path anyway.
#[test]
fn add_id_flag_rejects_malformed_ids() {
    // #1088: the acceptance was widened to the shapes the loader accepts, so the
    // no-dash case now reports a dash-structure error rather than a "numeric
    // suffix" error.
    let cases: &[(&str, &str)] = &[
        ("REQ-drv-001", "invalid character"),
        ("REQ 001", "invalid character"),
        ("-REQ-001", "must not start or end with"),
        ("REQ-001-", "must not start or end with"),
        ("REQ--001", "must not"),
        ("REQ", "at least one '-'"),
        ("REQ-", "must not start or end with"),
        ("-001", "must not start"),
        ("001-002", "uppercase letter"),
    ];
    for (bad, needle) in cases {
        let tmp = tempfile::tempdir().expect("temp dir");
        let dir = tmp.path();
        write_min_project(dir);

        let out = Command::new(rivet_bin())
            .args([
                "--project",
                dir.to_str().unwrap(),
                "add",
                "--type",
                "requirement",
                "--title",
                "shape check",
                "--status",
                "draft",
                &format!("--id={bad}"),
            ])
            .output()
            .expect("rivet add");
        assert!(
            !out.status.success(),
            "malformed --id '{bad}' must fail; stdout: {}",
            String::from_utf8_lossy(&out.stdout)
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains(needle),
            "malformed --id '{bad}' error must mention '{needle}'; got: {stderr}"
        );
    }
}

/// #1088 shape widening: the `--id` acceptance now matches what the loader
/// loads. A store that encodes a convention in its id suffix (e.g. meld's
/// `SWREQ-FALCON-PREARM-P<nn>`, pulseengine.eu's `REQ-README-ROSTER`) can mint
/// the next sibling through `rivet add --id` rather than hand-editing YAML,
/// which is the workaround the issue is about.
///
/// rivet: fixes REQ-007
#[test]
fn add_id_flag_accepts_loader_shapes() {
    for id in ["SWREQ-FALCON-PREARM-P04", "REQ-README-ROSTER"] {
        let tmp = tempfile::tempdir().expect("temp dir");
        let dir = tmp.path();
        write_min_project(dir);

        let out = Command::new(rivet_bin())
            .args([
                "--project",
                dir.to_str().unwrap(),
                "add",
                "--type",
                "requirement",
                "--title",
                "shape widening",
                "--status",
                "draft",
                &format!("--id={id}"),
            ])
            .output()
            .expect("rivet add");
        assert!(
            out.status.success(),
            "`--id={id}` must be accepted (the loader already carries this \
             shape); stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let yaml = std::fs::read_to_string(dir.join("artifacts").join("r.yaml")).unwrap();
        assert!(
            yaml.contains(&format!("id: {id}")),
            "the file must carry the caller's id verbatim; got:\n{yaml}"
        );
    }
}

/// #880 default preserved: without --id, the derived-next-in-series behavior is
/// unchanged. The regression guard here is that the shape check does not fire
/// on the derived id — otherwise the flag would break every existing caller.
#[test]
fn add_without_id_still_derives_next_in_series() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    write_min_project(dir);

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "add",
            "--type",
            "requirement",
            "--title",
            "second seed",
            "--status",
            "draft",
        ])
        .output()
        .expect("rivet add");
    assert!(
        out.status.success(),
        "default add must still succeed; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    assert_eq!(
        stdout, "REQ-PIN-002",
        "derived id must continue the existing series"
    );
}

/// Plain `rivet coverage` must say when source-marker evidence exists that its
/// link rules do not count (#788, REQ-329).
///
/// A marker-driven project sees `coverage --tests` report 100% and plain
/// `coverage` report 0% for the same requirement, from the same evidence. The
/// link rule counts graph-level `verifies` backlinks from test artifacts;
/// markers are not backlinks, so they are invisible to it — while `rivet verify`
/// accepts exactly those markers as sufficient evidence to advance a
/// requirement. Two views of one evidence set, 100 points apart, and a release
/// gate reading the wrong one has no way to tell.
///
/// Since REQ-389 A1 the rule credits full `verifies` markers, so the gap left
/// is a `partially-verifies` marker: evidence the rule does not count as full
/// verification. The note makes that visible, as the rest of this tool does
/// with empty scopes, unchecked cross-refs and unmodelled rules.
///
/// rivet: verifies REQ-329
#[test]
fn coverage_reports_marker_evidence_its_link_rules_cannot_see() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    let init = Command::new(rivet_bin())
        .args(["init", "--dir", dirs])
        .output()
        .expect("init");
    assert!(init.status.success());

    std::fs::write(
        dir.join("artifacts").join("requirements.yaml"),
        "artifacts:\n  \
         - id: REQ-001\n    type: requirement\n    title: verified by a marker only\n    \
         status: verified\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(
        dir.join("tests").join("t.rs"),
        "// rivet: partially-verifies REQ-001\n#[test]\nfn the_marker_test() { assert!(true); }\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "coverage"])
        .output()
        .expect("coverage");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    // Guard against a vacuous pass: the rule must really be reporting 0%.
    assert!(
        text.contains("requirement-verification"),
        "fixture must exercise the verification link rule; got:\n{text}"
    );
    assert!(
        text.contains("--tests"),
        "plain coverage must point at the marker view when markers exist that \
         its link rules cannot count; got:\n{text}"
    );
    assert!(
        text.to_lowercase().contains("marker"),
        "the note must name marker evidence explicitly, not just cross-reference \
         a flag; got:\n{text}"
    );
}

/// A requirement the link rule ALREADY counts as covered must not appear in the
/// note, even when it also carries a marker. Without this the note would list
/// every marker in the project and tell the reader nothing about the gap.
///
/// Added after a negative control failed to redden: dropping the
/// already-covered filter changed no test, which meant the filter was untested
/// rather than correct.
///
/// rivet: verifies REQ-329
#[test]
fn coverage_note_excludes_requirements_the_rule_already_covers() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    let init = Command::new(rivet_bin())
        .args(["init", "--dir", dirs])
        .output()
        .expect("init");
    assert!(init.status.success());

    // REQ-001 has a real `verifies` backlink AND a marker.
    // REQ-002 has only a `partially-verifies` marker, which the rule does not
    // credit (REQ-389 A1 credits only full `verifies` markers).
    std::fs::write(
        dir.join("artifacts").join("requirements.yaml"),
        "artifacts:\n  \
         - id: REQ-001\n    type: requirement\n    title: covered by a real backlink\n    status: verified\n  \
         - id: REQ-002\n    type: requirement\n    title: marker only\n    status: verified\n  \
         - id: VER-001\n    type: verification\n    title: a real verification artifact\n    status: verified\n    \
         links:\n      - type: verifies\n        target: REQ-001\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(
        dir.join("tests").join("t.rs"),
        "// rivet: verifies REQ-001\n#[test]\nfn a() { assert!(true); }\n\n\
         // rivet: partially-verifies REQ-002\n#[test]\nfn b() { assert!(true); }\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "coverage"])
        .output()
        .expect("coverage");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let note = text
        .split("DO carry source-marker")
        .nth(1)
        .unwrap_or("")
        .to_string();
    assert!(
        !note.is_empty(),
        "fixture must produce the note at all; got:\n{text}"
    );
    assert!(
        note.contains("REQ-002"),
        "the marker-only requirement must be named; note was:\n{note}"
    );
    assert!(
        !note.contains("REQ-001"),
        "a requirement the rule ALREADY covers must not be listed as an unseen \
         gap; note was:\n{note}"
    );
}

/// And it must stay quiet when there is nothing to say — a project with no
/// markers must not be told to go look at a view that would show it nothing.
///
/// rivet: verifies REQ-329
#[test]
fn coverage_stays_quiet_when_no_marker_evidence_exists() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    let init = Command::new(rivet_bin())
        .args(["init", "--dir", dirs])
        .output()
        .expect("init");
    assert!(init.status.success());
    std::fs::write(
        dir.join("artifacts").join("requirements.yaml"),
        "artifacts:\n  \
         - id: REQ-001\n    type: requirement\n    title: no marker anywhere\n    \
         status: draft\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "coverage"])
        .output()
        .expect("coverage");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        !text.to_lowercase().contains("marker evidence"),
        "must not advertise marker evidence when there is none; got:\n{text}"
    );
}
/// `next-id` given a hyphenated PREFIX must keep the hyphens (#887, REQ-330).
///
/// The positional argument routes through `prefix_for_type`, whose fallback
/// flattens hyphens — correct for a type name (`sw-req` -> `SWREQ`), wrong for
/// a prefix. `next-id REQ-DRV` returned `REQDRV-001`, which matches no existing
/// id in a project whose convention is `REQ-DRV-COMPONENT-NNN`. The `--prefix`
/// flag was already correct, so the tool could name the series — just not by the
/// route the reporter took.
///
/// rivet: verifies REQ-330
#[test]
fn next_id_preserves_hyphens_in_a_literal_prefix() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    let init = Command::new(rivet_bin())
        .args(["init", "--dir", dirs])
        .output()
        .expect("init");
    assert!(init.status.success());
    std::fs::write(
        dir.join("artifacts").join("requirements.yaml"),
        "artifacts:\n  \
         - id: REQ-DRV-GPIO-001\n    type: requirement\n    title: t\n    status: draft\n",
    )
    .unwrap();

    let next = |arg: &str| -> String {
        let out = Command::new(rivet_bin())
            .args(["--project", dirs, "next-id", arg])
            .output()
            .expect("next-id");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };

    assert_eq!(next("REQ-DRV"), "REQ-DRV-001", "hyphens must survive");
    assert_eq!(
        next("REQ-DRV-GRAPH"),
        "REQ-DRV-GRAPH-001",
        "a multi-segment series must be nameable"
    );
    // Regression guard: a lowercase TYPE name must still resolve via the type,
    // which is what `prefix_for_type` is for. `requirement` has an existing
    // artifact, so the learned prefix wins.
    assert_eq!(
        next("requirement"),
        "REQ-DRV-GPIO-002",
        "a type name must still learn the project's convention"
    );
}

/// `add --field <base-field>=` must not silently misfile a first-class field
/// (#887, REQ-330).
///
/// `--field release=v0.7.1` landed under custom `fields:` rather than the
/// top-level `release:`, so `rivet list --release v0.7.1` returned 0 artifacts
/// while `rivet get` displayed the value as set. For this project that is
/// severe: release readiness IS a query over `release:`, so the artifact was
/// invisible to the thing the field exists for, and looked fine.
///
/// The reporter's own judgement: "A rejection would have been fine. Silence was
/// not."
///
/// rivet: verifies REQ-330
#[test]
fn add_rejects_a_base_field_passed_as_a_custom_field() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    let init = Command::new(rivet_bin())
        .args(["init", "--dir", dirs])
        .output()
        .expect("init");
    assert!(init.status.success());

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "add",
            "--type",
            "requirement",
            "--title",
            "t",
            "--field",
            "release=v0.7.1",
        ])
        .output()
        .expect("add");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        !out.status.success(),
        "a base field passed via --field must be rejected, not misfiled; got:\n{text}"
    );
    assert!(
        text.contains("release"),
        "the message must name the offending field; got:\n{text}"
    );
    assert!(
        text.contains("--release") || text.contains("set-release"),
        "the message must point at the flag that works; got:\n{text}"
    );

    // A genuinely custom field must still be accepted.
    let ok = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "add",
            "--type",
            "requirement",
            "--title",
            "t2",
            "--field",
            "priority=must",
        ])
        .output()
        .expect("add custom");
    assert!(
        ok.status.success(),
        "a real custom field must still work: {}",
        String::from_utf8_lossy(&ok.stderr)
    );
}

/// `rivet add --release <ver>` must create a release-scoped artifact in one
/// step (#962). Before this, `add` refused `--field release=…` and pointed to
/// `--release`, which `add` did not accept, so the caller had to run `add`
/// followed by `modify --set-release` to express one fact — a common release-
/// planning case where forgetting the second step silently drops the artifact
/// out of `rivet list --release`.
#[test]
fn add_assigns_a_release_in_one_step() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    let init = Command::new(rivet_bin())
        .args(["init", "--dir", dirs])
        .output()
        .expect("init");
    assert!(init.status.success());

    let add = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "add",
            "--type",
            "requirement",
            "--id",
            "REQ-VERIFYSTREAM-001",
            "--title",
            "verify stream",
            "--status",
            "approved",
            "--release",
            "v0.36.0",
        ])
        .output()
        .expect("add --release");
    assert!(
        add.status.success(),
        "add --release must succeed; got:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&add.stdout),
        String::from_utf8_lossy(&add.stderr)
    );

    // Release readiness IS a query over top-level `release:`. If `--release`
    // ended up in custom `fields:`, this listing returns nothing — which is
    // exactly the invisibility the base-field rejection was written to head
    // off. The new artifact must show up here.
    let list = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "list",
            "--release",
            "v0.36.0",
            "--format",
            "json",
        ])
        .output()
        .expect("list --release");
    assert!(
        list.status.success(),
        "list --release must succeed; got:\n{}",
        String::from_utf8_lossy(&list.stderr)
    );
    let body = String::from_utf8_lossy(&list.stdout);
    assert!(
        body.contains("REQ-VERIFYSTREAM-001"),
        "the added artifact must be visible to `list --release v0.36.0` — \
         if it isn't, --release landed in custom `fields:`; got:\n{body}"
    );

    // And it must be a top-level `release:` on the artifact, not filed under
    // custom `fields:`. `get` in yaml format shows the artifact as stored.
    let get = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "get",
            "REQ-VERIFYSTREAM-001",
            "--format",
            "yaml",
        ])
        .output()
        .expect("get yaml");
    assert!(get.status.success());
    let yaml = String::from_utf8_lossy(&get.stdout);
    let doc: rivet_yaml::Value = rivet_yaml::from_str(&yaml).expect("get output is valid YAML");
    assert_eq!(
        doc.get("release").and_then(|v| v.as_str()),
        Some("v0.36.0"),
        "`release:` must be a top-level base field on the artifact; got:\n{yaml}"
    );
    if let Some(fields) = doc.get("fields") {
        assert!(
            fields.get("release").is_none(),
            "`release` must not also be filed under custom `fields:`; got:\n{yaml}"
        );
    }
}

// ── rivet stamp: provenance is merged, not replaced (#912) ──────────────

/// Build a temp project holding one fully-stamped artifact.
///
/// The provenance block carries every sub-field `stamp` knows about, so a
/// test can assert on whichever one it cares about.
fn stamp_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: REQ-001\n    type: requirement\n    title: t\n    status: draft\n    \
             provenance:\n      created-by: ai-assisted\n      \
             model: claude-opus-5\n      session-id: sess-42\n      \
             timestamp: 2026-04-07T03:40:26Z\n",
    )
    .unwrap();
    tmp
}

/// `rivet stamp` must MERGE into an existing provenance block, not replace it.
///
/// This is the exact invocation `.claude/settings.json` runs on every artifact
/// edit — `--created-by` only, no `--model`. Against the replace-entirely
/// behaviour it erased `model` on 270 artifacts and `session-id` on 4 in this
/// repository's own tree, and advanced `timestamp` on 575. `model.rs` documents
/// the field as "ISO 8601 timestamp of creation" and the Polarion export maps
/// it to `WorkItem.created`, so advancing it falsifies a creation date rather
/// than updating a modification one.
///
// rivet: verifies REQ-337
#[test]
fn stamp_preserves_provenance_fields_the_caller_did_not_supply() {
    let tmp = stamp_fixture();
    let dir = tmp.path();

    let out = Command::new(rivet_bin())
        .args(["stamp", "REQ-001", "--created-by", "ai-assisted"])
        .current_dir(dir)
        .output()
        .expect("failed to execute rivet stamp");
    assert!(
        out.status.success(),
        "rivet stamp must exit 0. stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let after = std::fs::read_to_string(dir.join("artifacts/a.yaml")).unwrap();
    assert!(
        after.contains("model: claude-opus-5"),
        "stamp must not erase provenance.model when no --model is given \
         (EU AI Act: which model generated this IS the provenance). Got:\n{after}"
    );
    assert!(
        after.contains("session-id: sess-42"),
        "stamp must not erase provenance.session-id. Got:\n{after}"
    );
    assert!(
        after.contains("timestamp: 2026-04-07T03:40:26Z"),
        "stamp must preserve an existing creation timestamp rather than \
         advancing it to now. Got:\n{after}"
    );
}

/// An explicitly supplied field still wins — merge must not become read-only.
///
// rivet: verifies REQ-337
#[test]
fn stamp_overwrites_provenance_fields_that_are_supplied() {
    let tmp = stamp_fixture();
    let dir = tmp.path();

    let out = Command::new(rivet_bin())
        .args([
            "stamp",
            "REQ-001",
            "--created-by",
            "human",
            "--model",
            "claude-sonnet-5",
        ])
        .current_dir(dir)
        .output()
        .expect("failed to execute rivet stamp");
    assert!(out.status.success(), "rivet stamp must exit 0");

    let after = std::fs::read_to_string(dir.join("artifacts/a.yaml")).unwrap();
    assert!(
        after.contains("model: claude-sonnet-5"),
        "an explicit --model must overwrite. Got:\n{after}"
    );
    assert!(
        after.contains("created-by: human"),
        "an explicit --created-by must overwrite. Got:\n{after}"
    );
    assert!(
        after.contains("session-id: sess-42"),
        "an unsupplied field must still survive an overwrite of a sibling. Got:\n{after}"
    );
}

/// A previously unstamped artifact still gets a fresh timestamp — the
/// create-only rule must not degrade into never-set.
///
// rivet: verifies REQ-337
#[test]
fn stamp_sets_timestamp_when_the_artifact_has_no_provenance() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  - id: REQ-002\n    type: requirement\n    title: t\n    status: draft\n",
    )
    .unwrap();

    let out = Command::new(rivet_bin())
        .args(["stamp", "REQ-002", "--created-by", "ai-assisted"])
        .current_dir(dir)
        .output()
        .expect("failed to execute rivet stamp");
    assert!(out.status.success(), "rivet stamp must exit 0");

    let after = std::fs::read_to_string(dir.join("artifacts/a.yaml")).unwrap();
    assert!(
        after.contains("timestamp:"),
        "an artifact with no provenance must receive a timestamp. Got:\n{after}"
    );
    assert!(
        after.contains("created-by: ai-assisted"),
        "an artifact with no provenance must receive created-by. Got:\n{after}"
    );
}

/// #1358: recording a reviewer goes through `rivet stamp --reviewed-by`, it
/// keeps `created-by: human`, and `--set-field provenance.reviewed-by` is
/// refused instead of storing a dotted key under `fields:`.
///
// rivet: verifies REQ-337
#[test]
fn stamp_reviewed_by_keeps_the_author_and_set_field_into_provenance_is_refused() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    let before = "artifacts:\n  - id: REQ-033\n    type: requirement\n    title: t\n    \
                  status: draft\n    provenance:\n      created-by: human\n      \
                  timestamp: 2026-12-16T11:04:50Z\n";
    std::fs::write(dir.join("artifacts/a.yaml"), before).unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "modify",
            "REQ-033",
            "--set-field",
            "provenance.reviewed-by=x",
        ])
        .current_dir(dir)
        .output()
        .expect("failed to execute rivet modify");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "modify must refuse. stderr: {stderr}"
    );
    assert!(stderr.contains("--reviewed-by"), "stderr: {stderr}");
    assert_eq!(
        std::fs::read_to_string(dir.join("artifacts/a.yaml")).unwrap(),
        before,
        "a refused modify must leave the file untouched"
    );

    let out = Command::new(rivet_bin())
        .args(["stamp", "REQ-033", "--reviewed-by", "alice"])
        .current_dir(dir)
        .output()
        .expect("failed to execute rivet stamp");
    assert!(
        out.status.success(),
        "rivet stamp must exit 0. stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("artifacts/a.yaml")).unwrap(),
        "artifacts:\n  - id: REQ-033\n    type: requirement\n    title: t\n    \
         status: draft\n    provenance:\n      created-by: human\n      \
         timestamp: 2026-12-16T11:04:50Z\n      reviewed-by: alice\n"
    );
}

// ── rivet release notes (REQ-327) ───────────────────────────────────────

/// A project with one release-ready artifact carrying a source marker, and
/// one that is scoped but not ready.
fn release_notes_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: REQ-001\n    type: requirement\n    title: shipped\n    \
             status: verified\n    release: v1.0.0\n  \
         - id: REQ-002\n    type: requirement\n    title: not ready\n    \
             status: proposed\n    release: v1.0.0\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/lib.rs"),
        "// rivet: verifies REQ-001\n#[test]\nfn covers_req_001() { assert!(true); }\n",
    )
    .unwrap();
    tmp
}

/// Verification evidence must be the UNION of `verifies` links and source
/// markers.
///
/// Counting only links reproduces #788 / REQ-329, where the same evidence read
/// 0% through the link rules and 100% through the marker scan. This repository
/// verifies almost entirely by marker, so a link-only release note would report
/// every verified artifact as unverified — in a document meant as release
/// evidence.
///
// rivet: verifies REQ-327
#[test]
fn release_notes_counts_source_markers_as_verification_evidence() {
    let tmp = release_notes_fixture();
    let out = Command::new(rivet_bin())
        .args(["release", "notes", "v1.0.0"])
        .current_dir(tmp.path())
        .output()
        .expect("failed to execute rivet release notes");
    let text = String::from_utf8_lossy(&out.stdout);

    // Assert the POSITIVE outcome. An earlier version of this test asserted
    // `text.contains("source marker")` and the absence of a no-evidence
    // string — both of which a links-only implementation also satisfies,
    // because its failure message reads "neither a `verifies` link nor a
    // source marker" and it routes the artifact down a different branch
    // entirely. The negative control (reverting to links-only) did not
    // redden, which is how the vacuity was found.
    assert!(
        text.contains("Every delivered artifact carries evidence."),
        "REQ-001's `// rivet: verifies` marker is its only evidence, so a \
         marker-aware note must find the delivered scope fully evidenced. \
         Got:\n{text}"
    );
    assert!(
        text.contains("`REQ-001` — 0 link(s), 1 source marker(s)"),
        "the note must report the evidence kinds separately, and REQ-001 has \
         exactly one marker and no links. Got:\n{text}"
    );
}

/// Artifacts committed to the release but not release-ready are named, not
/// dropped — ASPICE 11-03 "limitations in relation to the committed scope".
///
// rivet: verifies REQ-327
#[test]
fn release_notes_names_the_withheld_scope() {
    let tmp = release_notes_fixture();
    let out = Command::new(rivet_bin())
        .args(["release", "notes", "v1.0.0"])
        .current_dir(tmp.path())
        .output()
        .expect("failed to execute rivet release notes");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("Limitations in relation to the committed scope"),
        "11-03 requires this section. Got:\n{text}"
    );
    assert!(
        text.contains("REQ-002"),
        "a scoped-but-unready artifact must be named. Got:\n{text}"
    );
    assert!(
        text.contains("Not covered by this note"),
        "the note must declare the 11-03 elements it does not compute. Got:\n{text}"
    );
}

/// A note over an empty scope describes nothing and must not be produced —
/// the same reasoning as `release status` refusing to green an empty scope.
///
// rivet: verifies REQ-327
#[test]
fn release_notes_refuses_an_empty_scope() {
    let tmp = release_notes_fixture();
    let out = Command::new(rivet_bin())
        .args(["release", "notes", "v9.9.9"])
        .current_dir(tmp.path())
        .output()
        .expect("failed to execute rivet release notes");
    assert!(
        !out.status.success(),
        "an empty release scope must not yield a note"
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("no artifacts scoped"),
        "the error must say why. Got:\n{err}"
    );
}

// ── release status / notes: externals must not gate the local verdict (#907)

/// Consumer project with an external whose artifact shares the release label.
///
/// This is #907's shape: kiln's v0.5.0 was permanently NOT cuttable because
/// gale happened to use the same version string, and gale's `proposed`
/// requirements landed in kiln's readiness query. External artifacts carry a
/// `prefix:ID` id, which is how they are told apart.
fn shared_release_label_fixture() -> (tempfile::TempDir, std::path::PathBuf) {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let supplier = tmp.path().join("supplier");
    let consumer = tmp.path().join("consumer");

    for (dir, name) in [(&supplier, "supplier"), (&consumer, "consumer")] {
        let out = Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
            .output()
            .expect("init");
        assert!(
            out.status.success(),
            "init {name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    // The supplier ships an UNVERIFIED artifact under the same release label.
    std::fs::write(
        supplier.join("artifacts").join("reqs.yaml"),
        "artifacts:\n  \
         - id: REQ-EXT-1\n    type: requirement\n    title: someone else's work\n    \
             status: proposed\n    release: v0.5.0\n",
    )
    .expect("write supplier reqs");

    std::fs::write(
        consumer.join("rivet.yaml"),
        format!(
            "project:\n  name: consumer\n  version: \"0.1.0\"\n  schemas: [common, dev]\n\
             externals:\n  sup:\n    path: {}\n    prefix: sup\n\
             sources:\n  - path: artifacts\n    format: generic-yaml\n",
            supplier.display()
        ),
    )
    .expect("write consumer rivet.yaml");

    // Every LOCAL artifact is release-ready.
    std::fs::write(
        consumer.join("artifacts").join("reqs.yaml"),
        "artifacts:\n  \
         - id: REQ-LOCAL-1\n    type: requirement\n    title: my work\n    \
             status: verified\n    release: v0.5.0\n",
    )
    .expect("write consumer reqs");

    let sync = Command::new(rivet_bin())
        .args(["--project", consumer.to_str().unwrap(), "sync"])
        .output()
        .expect("rivet sync");
    assert!(
        sync.status.success(),
        "sync: {}",
        String::from_utf8_lossy(&sync.stderr)
    );

    (tmp, consumer)
}

/// A local release whose own artifacts are all verified must be CUTTABLE, even
/// when an external project uses the same version label for unverified work.
///
/// Before #907 was fixed the verdict depended on another project's schedule, so
/// it could never go green no matter what this project did.
///
// rivet: verifies REQ-338
#[test]
fn release_status_verdict_ignores_external_artifacts() {
    let (_tmp, consumer) = shared_release_label_fixture();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            consumer.to_str().unwrap(),
            "release",
            "status",
            "v0.5.0",
        ])
        .output()
        .expect("rivet release status");
    let text = String::from_utf8_lossy(&out.stdout);

    assert!(
        out.status.success(),
        "every LOCAL artifact is verified, so the release must be cuttable. \
         stdout:\n{text}"
    );
    assert!(
        text.contains("Cuttable"),
        "the verdict must read cuttable. Got:\n{text}"
    );
}

/// The external work stays VISIBLE — cross-repo sight is a feature. It just
/// must not feed the verdict (#907 option 3, the reporter's preference).
///
// rivet: verifies REQ-338
#[test]
fn release_status_still_reports_external_artifacts_separately() {
    let (_tmp, consumer) = shared_release_label_fixture();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            consumer.to_str().unwrap(),
            "release",
            "status",
            "v0.5.0",
            "--format",
            "json",
        ])
        .output()
        .expect("rivet release status");
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("release status JSON must parse");

    assert_eq!(
        v.get("cuttable").and_then(serde_json::Value::as_bool),
        Some(true),
        "external artifacts must not block the verdict: {v}"
    );
    let ext = v
        .get("external")
        .and_then(serde_json::Value::as_array)
        .expect("an `external` array must be reported");
    assert_eq!(
        ext.len(),
        1,
        "the external artifact must still be visible, just not gating: {v}"
    );
    assert!(
        v.get("not_verified")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|a| a.is_empty()),
        "not_verified must hold LOCAL artifacts only: {v}"
    );
}

/// `release notes` inherits the same scoping and must not describe another
/// project's artifacts as this release's withheld scope.
///
// rivet: verifies REQ-338
#[test]
fn release_notes_does_not_claim_external_artifacts_as_withheld_scope() {
    let (_tmp, consumer) = shared_release_label_fixture();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            consumer.to_str().unwrap(),
            "release",
            "notes",
            "v0.5.0",
            "--format",
            "json",
        ])
        .output()
        .expect("rivet release notes");
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("release notes JSON must parse");

    let withheld = v
        .get("withheld")
        .and_then(serde_json::Value::as_array)
        .expect("withheld array");
    assert!(
        withheld.is_empty(),
        "an external project's unverified artifact is not this release's \
         withheld scope — a release note must not claim it: {v}"
    );
    let delivered = v
        .get("delivered")
        .and_then(serde_json::Value::as_array)
        .expect("delivered array");
    assert_eq!(delivered.len(), 1, "only the local artifact ships: {v}");
}

// ── dev schema: verification measures need real fields (#748) ───────────

/// The `dev` schema's `verification` type must support the fields a project
/// actually records, and must be able to verify dev's own types.
///
/// #721 added the type, which made `requirement-verification` satisfiable.
/// But `verifies` accepted only `requirement`, and `test-name`,
/// `test-location` and `steps` were undeclared — so spar (142 artifacts with
/// `steps`, 64 each with `test-name`/`test-location`) would have swapped
/// undeclared-field warnings on `feature` for the same warnings on
/// `verification`, relocating the workaround rather than removing it.
///
// rivet: verifies REQ-339
#[test]
fn dev_verification_declares_test_fields_and_verifies_dev_types() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    let out = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
        .output()
        .expect("init dev project");
    assert!(
        out.status.success(),
        "init: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    std::fs::write(
        dir.join("artifacts").join("probe.yaml"),
        "artifacts:\n  \
         - id: REQ-900\n    type: requirement\n    title: a requirement\n    \
             status: implemented\n  \
         - id: FEAT-900\n    type: feature\n    title: a feature\n    \
             status: implemented\n    links:\n      - type: satisfies\n        \
             target: REQ-900\n  \
         - id: VER-900\n    type: verification\n    title: a test suite\n    \
             status: verified\n    method: automated-test\n    fields:\n      \
             test-name: my_test\n      test-location: 'tests/foo.rs:42'\n      \
             steps:\n        - run it\n    links:\n      - type: verifies\n        \
             target: REQ-900\n  \
         - id: VER-901\n    type: verification\n    title: acceptance test\n    \
             status: verified\n    links:\n      - type: verifies\n        \
             target: FEAT-900\n",
    )
    .expect("write probe");

    let v = Command::new(rivet_bin())
        .args(["--project", dir.to_str().unwrap(), "validate"])
        .output()
        .expect("rivet validate");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&v.stdout),
        String::from_utf8_lossy(&v.stderr)
    );

    for field in ["test-name", "test-location", "steps"] {
        assert!(
            !text.contains(&format!("field '{field}' is not defined in schema")),
            "`{field}` must be declared on the dev `verification` type. Got:\n{text}"
        );
    }
    assert!(
        !text.contains("allowed target types: [\"requirement\"]"),
        "a verification must be able to verify a feature, not only a \
         requirement. Got:\n{text}"
    );
    assert!(
        v.status.success(),
        "the probe project must validate cleanly. Got:\n{text}"
    );
}

/// A project with real git history, so the `--since` changes section actually
/// renders.
///
/// Without git history the changes section is never produced, so every
/// assertion about it passes on empty output. An earlier test asserting the
/// no-false-closure guarantee did exactly that: it ran `release notes` with no
/// `--since`, and passed against a build that still printed "closes #N".
/// It was removed rather than kept, because a test that greenlights the defect
/// it names is a worse signal than no test. Found by negative control.
fn release_notes_git_fixture() -> (tempfile::TempDir, std::path::PathBuf) {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path().to_path_buf();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n\
         commits:\n  format: trailers\n  trailers:\n    Fixes: fixes\n\
         \x20 exempt-types: [chore]\n  skip-trailer: \"Trace: skip\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts").join("a.yaml"),
        "artifacts:\n  \
         - id: REQ-001\n    type: requirement\n    title: shipped thing\n    \
             status: verified\n    release: v1.0.0\n",
    )
    .unwrap();

    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "-q"]);
    git(&["config", "user.email", "t@example.com"]);
    git(&["config", "user.name", "T"]);
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "chore: base\n\nTrace: skip"]);

    // A squash-merge-shaped subject: the (#77) is the PULL REQUEST, and #42 is
    // the issue. From the subject alone they are indistinguishable, which is
    // why the note must report both as refs and assert closure of neither.
    std::fs::write(dir.join("artifacts").join("b.yaml"), "artifacts: []\n").unwrap();
    git(&["add", "."]);
    git(&[
        "commit",
        "-q",
        "-m",
        "fix(thing): repair the thing (#42) (#77)\n\nFixes: REQ-001",
    ]);

    (tmp, dir)
}

/// The `--since` changes section must render, list the commit, and report its
/// `#N` tokens as REFERENCES — never as an asserted closure.
///
// rivet: verifies REQ-327
#[test]
fn release_notes_changes_section_lists_commits_as_refs_not_closures() {
    let (_tmp, dir) = release_notes_git_fixture();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "release",
            "notes",
            "v1.0.0",
            "--since",
            "HEAD~1",
        ])
        .current_dir(&dir)
        .output()
        .expect("rivet release notes --since");
    let text = String::from_utf8_lossy(&out.stdout);

    // Assert the section RENDERED. Without this the rest is vacuous — the
    // original version of this guarantee passed on a note that produced no
    // changes section at all.
    assert!(
        text.contains("Changes since HEAD~1"),
        "the --since section must render. Got:\n{text}"
    );
    assert!(
        text.contains("repair the thing"),
        "a commit whose trailer names an artifact in this release must be \
         listed. Got:\n{text}"
    );
    assert!(
        text.contains("refs #42") || text.contains("refs #42, #77"),
        "`#N` tokens must be reported as refs. Got:\n{text}"
    );
    assert!(
        !text.contains("closes #"),
        "a release note must never assert a closure it cannot verify: under \
         squash-merge a subject's `#N` is usually the PR, not an issue. \
         Got:\n{text}"
    );
}

/// A commit whose trailers name no artifact in this release must not appear.
///
// rivet: verifies REQ-327
#[test]
fn release_notes_changes_section_excludes_unrelated_commits() {
    let (_tmp, dir) = release_notes_git_fixture();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "release",
            "notes",
            "v1.0.0",
            "--since",
            "HEAD~1",
        ])
        .current_dir(&dir)
        .output()
        .expect("rivet release notes --since");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        !text.contains("chore: base"),
        "the base commit names no artifact in this release and must be \
         excluded from the changes section. Got:\n{text}"
    );
}

// ── release status: unscoped work must be visible (REQ-345) ─────────────

/// A project with scoped and UNSCOPED artifacts.
///
/// The unscoped ones carry no `release:` at all, which is the state that makes
/// them invisible: a readiness query filters on `release: <version>`, so an
/// artifact without one appears in no query and is never decided about.
fn unscoped_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts").join("a.yaml"),
        "artifacts:\n  \
         - id: REQ-SCOPED-1\n    type: requirement\n    title: in the release\n    \
             status: verified\n    release: v1.0.0\n  \
         - id: REQ-UNSCOPED-1\n    type: requirement\n    title: no release field\n    \
             status: draft\n  \
         - id: REQ-UNSCOPED-2\n    type: requirement\n    title: also no release\n    \
             status: proposed\n  \
         - id: REQ-DONE-1\n    type: requirement\n    title: approved, no release\n    \
             status: approved\n",
    )
    .unwrap();
    tmp
}

/// `release status` must report how much unstarted work carries no `release:`.
///
/// 601 of 706 artifacts in this repository have no release field, and 165 of
/// those are draft/proposed — real unstarted work that no readiness query can
/// surface. #104 sat five months for exactly this reason: it was tracked by
/// REQ-059, which had no release, so nothing ever asked about it. Absence of a
/// `release:` resembles a decision from a distance; `backlog` is one.
///
// rivet: verifies REQ-345
#[test]
fn release_status_reports_unscoped_unstarted_work() {
    let tmp = unscoped_fixture();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "release",
            "status",
            "v1.0.0",
        ])
        .output()
        .expect("rivet release status");
    let text = String::from_utf8_lossy(&out.stdout);

    assert!(
        text.contains("Unscoped"),
        "release status must surface unscoped work. Got:\n{text}"
    );
    // Exactly the two draft/proposed ones — NOT the approved one, which is a
    // finished artifact for which a release field is meaningless.
    assert!(
        text.contains("2 artifact(s)"),
        "exactly the two draft/proposed unscoped artifacts must be counted, \
         not the approved one. Got:\n{text}"
    );
}

/// The count must be in the JSON too — a release query consumed by tooling
/// should not have to scrape text for it.
///
// rivet: verifies REQ-345
#[test]
fn release_status_json_carries_the_unscoped_count() {
    let tmp = unscoped_fixture();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "release",
            "status",
            "v1.0.0",
            "--format",
            "json",
        ])
        .output()
        .expect("rivet release status --format json");
    let v: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("release status JSON must parse");
    assert_eq!(
        v.get("unscoped_unstarted")
            .and_then(serde_json::Value::as_u64),
        Some(2),
        "JSON must carry the unscoped draft/proposed count: {v}"
    );
}

/// Unscoped work must NOT change the cuttable verdict — it is information,
/// not a gate. A release whose own scope is ready stays ready.
///
// rivet: verifies REQ-345
#[test]
fn unscoped_work_does_not_block_the_verdict() {
    let tmp = unscoped_fixture();
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "release",
            "status",
            "v1.0.0",
        ])
        .output()
        .expect("rivet release status");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "the scoped artifact is verified, so the release is cuttable regardless \
         of unscoped work elsewhere. Got:\n{text}"
    );
    assert!(
        text.contains("Cuttable"),
        "verdict must still read cuttable. Got:\n{text}"
    );
}

// ── REQ-383 / REQ-384: evidence judged by each type's schema rules ───────

/// A dev-schema project scoped to v1.0.0 with:
/// - REQ-001 accepted, satisfied by DD-001 (its `requirement-coverage` rule is
///   met; `requirement-verification`, a warning, is not);
/// - DD-001 accepted, reviewed by `alice`, satisfying REQ-001 — its type's
///   error-severity `decision-justification` rule is met;
/// - DD-002 accepted with NO satisfies link — it misses that error rule.
fn evidence_fixture(release_block: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        format!(
            "project:\n  name: p\n  schemas: [common, dev]\n\
             sources:\n  - path: artifacts\n    format: generic-yaml\n{release_block}"
        ),
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: REQ-001\n    type: requirement\n    title: need\n    \
             status: accepted\n    release: v1.0.0\n  \
         - id: DD-001\n    type: design-decision\n    title: justified\n    \
             status: accepted\n    release: v1.0.0\n    \
             provenance:\n      created-by: human\n      reviewed-by: alice\n    \
             links:\n      - type: satisfies\n        target: REQ-001\n  \
         - id: DD-002\n    type: design-decision\n    title: unjustified\n    \
             status: accepted\n    release: v1.0.0\n",
    )
    .unwrap();
    tmp
}

/// The note judges a design decision by ITS rule (`satisfies -> requirement`),
/// not by the `verifies` test that used to report every decision in a release
/// as having "NO verification evidence".
///
// rivet: verifies REQ-383
#[test]
fn release_notes_judge_each_type_by_its_schema_rules() {
    let tmp = evidence_fixture("");
    let out = Command::new(rivet_bin())
        .args(["release", "notes", "v1.0.0"])
        .current_dir(tmp.path())
        .output()
        .expect("rivet release notes");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("`DD-001` — 0 link(s), 0 source marker(s); decision-justification met"),
        "DD-001 meets its type's rule with no `verifies` evidence at all. Got:\n{text}"
    );
    assert!(
        text.contains("`DD-002` — decision-justification"),
        "DD-002 misses an error-severity rule and must be named for it. Got:\n{text}"
    );
    assert!(
        text.contains("1 of 3 delivered artifact(s) carry NO evidence"),
        "exactly DD-002 has no evidence of any kind. Got:\n{text}"
    );
    assert!(
        text.contains("1 delivered artifact(s) miss a warning- or info-severity rule"),
        "REQ-001 misses requirement-verification (a warning); the headline must \
         not hide it. Got:\n{text}"
    );
    assert!(
        text.contains("1 of 3 delivered artifact(s) carry a `reviewed-by` record.")
            && text.contains("alice — 1 artifact(s)"),
        "the approval section reports DD-001's reviewer. Got:\n{text}"
    );

    let out = Command::new(rivet_bin())
        .args(["release", "notes", "v1.0.0", "--format", "json"])
        .current_dir(tmp.path())
        .output()
        .expect("rivet release notes --format json");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
    assert_eq!(v["without_evidence"], serde_json::json!(["DD-002"]));
    // the old verifies-only field is kept unchanged for existing consumers
    assert_eq!(
        v["without_verification_evidence"],
        serde_json::json!(["DD-001", "DD-002", "REQ-001"])
    );
    assert_eq!(
        v["missing_error_rules"],
        serde_json::json!([{"id": "DD-002", "rules": ["decision-justification"]}])
    );
    let dd1 = v["delivered"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["id"] == "DD-001")
        .unwrap();
    assert_eq!(dd1["reviewed_by"], "alice");
    assert_eq!(
        dd1["rules"],
        serde_json::json!([{"rule": "decision-justification", "severity": "error", "state": "satisfied"}])
    );
}

/// `require: evidence` withholds an accepted artifact that misses an
/// error-severity rule of its type; a missing warning rule does not block.
///
// rivet: verifies REQ-384
#[test]
fn release_status_require_evidence_gates_on_error_rules_only() {
    let tmp = evidence_fixture("release:\n  require: evidence\n");
    let out = Command::new(rivet_bin())
        .args(["release", "status", "v1.0.0", "--format", "json"])
        .current_dir(tmp.path())
        .output()
        .expect("rivet release status");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
    assert_eq!(v["cuttable"], false);
    assert_eq!(
        v["not_verified"],
        serde_json::json!([{
            "id": "DD-002", "status": "accepted", "title": "unjustified",
            "missing_error_rules": ["decision-justification"],
        }]),
        "only DD-002 is withheld; REQ-001 misses only a warning rule"
    );
    assert!(
        !out.status.success(),
        "a withheld artifact must fail the gate"
    );

    let out = Command::new(rivet_bin())
        .args(["release", "status", "v1.0.0"])
        .current_dir(tmp.path())
        .output()
        .expect("rivet release status");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("missing error-severity rule(s): decision-justification"),
        "the text output says WHY an accepted artifact is not ready. Got:\n{text}"
    );

    // A rule the project declares unmodelled (REQ-320) does not block.
    let tmp = evidence_fixture(
        "release:\n  require: evidence\n\
         coverage:\n  unmodelled-rules:\n    - rule: decision-justification\n      \
         reason: decisions are traced in another project\n",
    );
    let out = Command::new(rivet_bin())
        .args(["release", "status", "v1.0.0", "--format", "json"])
        .current_dir(tmp.path())
        .output()
        .expect("rivet release status");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
    assert_eq!(
        v["cuttable"], true,
        "an unmodelled error rule must not withhold DD-002: {v}"
    );

    // Default mode: the same project is cuttable — status alone decides.
    let tmp = evidence_fixture("");
    let out = Command::new(rivet_bin())
        .args(["release", "status", "v1.0.0", "--format", "json"])
        .current_dir(tmp.path())
        .output()
        .expect("rivet release status");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("JSON");
    assert_eq!(v["cuttable"], true);
    assert!(out.status.success());
}

/// An unknown `release.require` value is an error, not a silent fall-back to
/// `status` — a typo used to leave the project believing it gated on
/// something it did not.
///
// rivet: verifies REQ-384
#[test]
fn release_status_rejects_an_unknown_require_value() {
    let tmp = evidence_fixture("release:\n  require: coverag\n");
    let out = Command::new(rivet_bin())
        .args(["release", "status", "v1.0.0"])
        .current_dir(tmp.path())
        .output()
        .expect("rivet release status");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "a typo must fail the command");
    assert!(
        err.contains(
            "release.require: unknown value 'coverag' (expected one of: status, coverage, evidence, results)"
        ),
        "the error names the bad value and the valid ones. Got:\n{err}"
    );
}

// ── REQ-385 / #1008: --set-field writes the schema's declared type ──────

/// The #1008 report, end to end: a boolean `backlog` field drives a rule's
/// `exempt-when-field`. `rivet modify --set-field backlog=true` used to write
/// the STRING `"true"`, so the exemption silently did not apply and the
/// artifact stayed uncovered. `rivet batch` shares the write path.
///
// rivet: verifies REQ-385
#[test]
fn set_field_true_on_a_boolean_field_makes_exempt_when_field_apply() {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::create_dir_all(dir.join("schemas")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev, local]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("schemas/local.yaml"),
        "schema:\n  name: local\n  version: 0.1.0\n  extends: [dev]\n\
         artifact-types:\n  - name: requirement\n    description: r\n    fields:\n      \
         - name: backlog\n        type: boolean\n        required: false\n\
         traceability-rules:\n  - name: parked-or-verified\n    \
         description: verified unless parked\n    source-type: requirement\n    \
         required-backlink: verifies\n    exempt-when-field: backlog\n    severity: error\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("artifacts/a.yaml"),
        "artifacts:\n  \
         - id: REQ-1\n    type: requirement\n    title: parked via modify\n    status: draft\n  \
         - id: REQ-2\n    type: requirement\n    title: parked via batch\n    status: draft\n",
    )
    .unwrap();
    let uncovered = || -> Vec<String> {
        let out = Command::new(rivet_bin())
            .args(["coverage", "--format", "json"])
            .current_dir(dir)
            .output()
            .expect("rivet coverage");
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("coverage JSON");
        let rule = v["rules"]
            .as_array()
            .or_else(|| v["entries"].as_array())
            .expect("rule list")
            .iter()
            .find(|r| r["name"] == "parked-or-verified")
            .expect("the local rule is reported")
            .clone();
        serde_json::from_value(rule["uncovered_ids"].clone()).unwrap()
    };
    assert_eq!(
        uncovered(),
        vec!["REQ-1", "REQ-2"],
        "baseline: both uncovered"
    );

    let out = Command::new(rivet_bin())
        .args(["modify", "REQ-1", "--set-field", "backlog=true"])
        .current_dir(dir)
        .output()
        .expect("rivet modify");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    std::fs::write(
        dir.join("batch.yaml"),
        "mutations:\n  - action: modify\n    id: REQ-2\n    set_fields:\n      \
         - key: backlog\n        value: \"true\"\n",
    )
    .unwrap();
    let out = Command::new(rivet_bin())
        .args(["batch", "batch.yaml"])
        .current_dir(dir)
        .output()
        .expect("rivet batch");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let written = std::fs::read_to_string(dir.join("artifacts/a.yaml")).unwrap();
    assert_eq!(
        written.matches("backlog: true\n").count(),
        2,
        "both writes must be an unquoted YAML boolean. Got:\n{written}"
    );
    assert_eq!(
        uncovered(),
        Vec::<String>::new(),
        "a boolean `true` exempts both from the rule"
    );

    // A value that is not a boolean is refused and nothing is written.
    let out = Command::new(rivet_bin())
        .args(["modify", "REQ-1", "--set-field", "backlog=yes"])
        .current_dir(dir)
        .output()
        .expect("rivet modify");
    assert!(!out.status.success());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("'yes' is not a boolean (use true or false)"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("artifacts/a.yaml")).unwrap(),
        written
    );
}

// ── REQ-387 / #956 items 1–2: every surface agrees on coverage ───────────

/// A project whose `sources:` load no artifacts (every rule has nothing to
/// score) and which declares one rule unmodelled. Shared by the CLI, serve and
/// MCP agreement tests.
pub fn empty_scope_unmodelled_fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("create temp dir");
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n\
         coverage:\n  unmodelled-rules:\n    - rule: requirement-verification\n      \
         reason: verified in a sibling repository\n",
    )
    .unwrap();
    tmp
}

/// An empty scope is `n/a` (JSON `null`) everywhere the CLI states coverage,
/// and a coverage gate cannot pass on it: `--fail-under` used to exit 1 while
/// its own JSON said `"passed": true`. `rivet context`, written for agents,
/// said "Overall: 100.0%" and "All rules at 100% coverage".
///
// rivet: verifies REQ-387
#[test]
fn coverage_on_an_empty_scope_is_na_on_every_cli_surface() {
    let tmp = empty_scope_unmodelled_fixture();
    let dir = tmp.path();
    let out = Command::new(rivet_bin())
        .args(["coverage", "--format", "json", "--fail-under", "50"])
        .current_dir(dir)
        .output()
        .expect("rivet coverage");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("coverage JSON");
    assert!(
        !out.status.success(),
        "an empty scope cannot meet a threshold"
    );
    assert_eq!(
        v["threshold"]["passed"], false,
        "JSON agrees with the exit code: {v}"
    );
    assert_eq!(v["overall"]["percentage"], serde_json::Value::Null);
    let rule = v["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "requirement-verification")
        .expect("rule reported")
        .clone();
    assert_eq!(rule["percentage"], serde_json::Value::Null);
    assert_eq!(rule["unmodelled"], "verified in a sibling repository");

    let out = Command::new(rivet_bin())
        .args(["context", "--stdout"])
        .current_dir(dir)
        .output()
        .expect("rivet context");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("**Overall: n/a**"), "rivet context:\n{text}");
    assert!(
        !text.contains("100.0%") && !text.contains("All rules at 100% coverage"),
        "an empty scope must not read as full coverage:\n{text}"
    );
}

/// REQ-401 item 3: the docs scanner reads only the top level of a `docs:`
/// entry. A nested `.md` with frontmatter used to be dropped without a word;
/// `rivet validate` now names it. It stays silent when the file is excluded,
/// or when its directory is its own `docs:` entry (which then loads it).
///
/// rivet: verifies REQ-401
#[test]
fn validate_names_a_nested_document_it_does_not_load() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    std::fs::create_dir_all(dir.join("docs/design")).unwrap();
    std::fs::write(
        dir.join("docs/design/arch.md"),
        "---\nid: DOC-ARCH\ntitle: Architecture\n---\nbody\n",
    )
    .unwrap();
    let config = std::fs::read_to_string(dir.join("rivet.yaml")).unwrap();
    let validate = |config: &str| {
        std::fs::write(dir.join("rivet.yaml"), config).unwrap();
        let out = Command::new(rivet_bin())
            .args(["--project", dirs, "validate"])
            .output()
            .expect("validate");
        String::from_utf8_lossy(&out.stderr).into_owned()
    };
    let with_docs = |entries: &str| {
        let mut c: String = config
            .lines()
            .filter(|l| !l.starts_with("docs:") && !l.starts_with("  - docs"))
            .collect::<Vec<_>>()
            .join("\n");
        c.push_str(&format!("\ndocs:\n{entries}"));
        c
    };

    let stderr = validate(&with_docs("  - docs\n"));
    assert!(
        stderr.contains("does not descend into subdirectories")
            && stderr.contains("design/arch.md has YAML frontmatter and is not loaded"),
        "the nested document must be named; stderr: {stderr}"
    );
    assert!(
        stderr.contains("1 nested not scanned"),
        "the summary must count it; stderr: {stderr}"
    );

    let stderr = validate(&with_docs(
        "  - path: docs\n    exclude:\n      - \"design/**\"\n",
    ));
    assert!(
        !stderr.contains("does not descend"),
        "an excluded nested file must not be reported; stderr: {stderr}"
    );

    let stderr = validate(&with_docs("  - docs\n  - docs/design\n"));
    assert!(
        !stderr.contains("does not descend"),
        "a directory that is its own docs entry must not be reported; stderr: {stderr}"
    );
}

/// REQ-400: the compute step of `validate` prints nothing to stdout. Before
/// it was split out, `--baseline` printed "Baseline: <name> (N artifacts in
/// scope)" to stdout unconditionally, so `--format json --baseline` emitted a
/// non-JSON first line and the output did not parse.
///
/// rivet: verifies REQ-400
#[test]
fn validate_json_with_baseline_is_pure_json() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    let mut config = std::fs::read_to_string(dir.join("rivet.yaml")).unwrap();
    config.push_str("\nbaselines:\n  - name: v1\n");
    std::fs::write(dir.join("rivet.yaml"), config).unwrap();

    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "validate",
            "--format",
            "json",
            "--baseline",
            "v1",
        ])
        .output()
        .expect("validate");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let parsed: Result<serde_json::Value, _> = serde_json::from_str(&stdout);
    assert!(
        parsed.is_ok(),
        "validate --format json --baseline must print only JSON; stdout: {stdout}"
    );

    let text = Command::new(rivet_bin())
        .args(["--project", dirs, "validate", "--baseline", "v1"])
        .output()
        .expect("validate");
    assert!(
        String::from_utf8_lossy(&text.stdout).contains("Baseline: v1 ("),
        "text mode still shows the baseline header"
    );
}

/// #956 lower tier: the EU AI Act nav badge in the static HTML export showed
/// nothing for a loaded schema with no artifacts, while the dashboard nav
/// showed `0`. Both now show `0`.
///
/// rivet: verifies REQ-400
#[test]
fn export_nav_shows_a_zero_eu_ai_act_badge_like_the_dashboard() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--schema", "eu-ai-act", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    for entry in std::fs::read_dir(dir.join("artifacts")).unwrap() {
        std::fs::remove_file(entry.unwrap().path()).unwrap();
    }
    let out_dir = dir.join("dist");
    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "export", "--format", "html", "--output"])
        .arg(&out_dir)
        .output()
        .expect("export");
    assert!(
        out.status.success(),
        "export must succeed; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let index = std::fs::read_to_string(out_dir.join("index.html")).expect("index.html");
    assert!(
        index.contains("EU AI Act<span class=\"nav-badge\">0</span>"),
        "the export nav must show a 0 badge for a loaded EU AI Act schema with no artifacts"
    );
}

/// REQ-401 item 2: `export --format html` documented `--homepage`,
/// `--version-label`, `--versions` and a generated `config.js`, and ignored
/// all of them. It now writes `config.js`, every page loads it with a root
/// prefix that matches its depth, the label defaults to rivet.yaml's version,
/// a malformed `--versions` is an error, and the single page loads it too.
///
/// rivet: verifies REQ-401
#[test]
fn export_html_writes_and_loads_config_js() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    let export = |out: &str, extra: &[&str]| {
        Command::new(rivet_bin())
            .args(["--project", dirs, "export", "--format", "html", "--output"])
            .arg(dir.join(out))
            .args(extra)
            .output()
            .expect("export")
    };

    let out = export(
        "d",
        &[
            "--homepage",
            "https://example.org/projects/",
            "--version-label",
            "v9",
            "--versions",
            r#"[{"label":"v8","path":"../v8/"}]"#,
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let config = std::fs::read_to_string(dir.join("d/config.js")).expect("config.js is written");
    assert!(
        config.contains("homepage: \"https://example.org/projects/\""),
        "{config}"
    );
    assert!(config.contains("versionLabel: \"v9\""), "{config}");
    assert!(
        config.contains("\"label\": \"v8\", \"path\": \"../v8/\""),
        "{config}"
    );
    let index = std::fs::read_to_string(dir.join("d/index.html")).unwrap();
    assert!(
        index.contains("<script src=\"config.js\"></script>"),
        "index loads config.js"
    );
    assert!(index.contains("window.RIVET_EXPORT_ROOT=\"\";"));
    assert!(index.contains("id=\"home-link\"") && index.contains("id=\"version-select\""));
    let nested = std::fs::read_dir(dir.join("d/help/schema"))
        .expect("help/schema pages")
        .filter_map(|e| e.ok())
        .find(|e| e.path().extension().is_some_and(|x| x == "html"))
        .expect("a nested page")
        .path();
    let nested = std::fs::read_to_string(nested).unwrap();
    assert!(nested.contains("<script src=\"../../config.js\"></script>"));
    assert!(nested.contains("window.RIVET_EXPORT_ROOT=\"../../\";"));

    let out = export("e", &[]);
    assert!(out.status.success());
    let config = std::fs::read_to_string(dir.join("e/config.js")).unwrap();
    assert!(
        config.contains("versionLabel: \"0.1.0\""),
        "the label defaults to rivet.yaml's project.version; {config}"
    );

    let out = export("f", &["--versions", "not json"]);
    assert!(!out.status.success(), "a malformed --versions is an error");
    assert!(String::from_utf8_lossy(&out.stderr).contains("--versions must be a JSON array"));

    let out = export(
        "s",
        &["--single-page", "--homepage", "https://example.org/"],
    );
    assert!(out.status.success());
    assert!(
        dir.join("s/config.js").exists(),
        "the single page gets config.js"
    );
    let single = std::fs::read_to_string(dir.join("s/index.html")).unwrap();
    assert!(single.contains("<script src=\"./config.js\"></script>"));
}

/// REQ-400 (residual of REQ-387): `export --single-page` applies the
/// project's `coverage.unmodelled-rules`, showing the declared reason like the
/// dashboard and `rivet coverage`, instead of a bare n/a.
///
/// rivet: verifies REQ-400
#[test]
fn single_page_export_shows_the_declared_unmodelled_reason() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    let mut config = std::fs::read_to_string(dir.join("rivet.yaml")).unwrap();
    config.push_str(
        "\ncoverage:\n  unmodelled-rules:\n    - rule: requirement-coverage\n      reason: handled elsewhere\n",
    );
    std::fs::write(dir.join("rivet.yaml"), config).unwrap();
    let out_dir = dir.join("s");
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dirs,
            "export",
            "--format",
            "html",
            "--single-page",
            "--output",
        ])
        .arg(&out_dir)
        .output()
        .expect("export");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = std::fs::read_to_string(out_dir.join("index.html")).unwrap();
    assert!(
        html.contains("n/a — unmodelled: handled elsewhere"),
        "the single page must show the declared unmodelled reason"
    );
}

/// #956 lower tier: the HTML export carried 10 of the dashboard's 18 nav
/// sections. It now exports traceability, verification, document linkage and
/// test results (and externals when configured), links them in its nav, and
/// leaves out the server-only views; no page carries the "use rivet serve"
/// stub.
///
/// rivet: verifies REQ-400
#[test]
fn export_html_carries_the_static_dashboard_sections() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    let out_dir = dir.join("d");
    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "export", "--format", "html", "--output"])
        .arg(&out_dir)
        .output()
        .expect("export");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let index = std::fs::read_to_string(out_dir.join("index.html")).unwrap();
    for page in ["traceability", "verification", "doc-linkage", "results"] {
        assert!(
            out_dir.join(page).join("index.html").exists(),
            "{page}/index.html must be exported"
        );
        assert!(
            index.contains(&format!("href=\"{page}/index.html\"")),
            "the nav must link {page}"
        );
    }
    assert!(
        !out_dir.join("externals").exists() && !index.contains("externals/index.html"),
        "no externals configured, so no externals page or nav entry"
    );
    for page in ["diff", "variants", "source"] {
        assert!(!out_dir.join(page).exists(), "{page} is server-only");
    }
    for entry in walk(&out_dir) {
        let html = std::fs::read_to_string(&entry).unwrap_or_default();
        assert!(
            !html.contains("not yet available in VS Code"),
            "{} carries the VS Code stub",
            entry.display()
        );
    }

    fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else if p.extension().is_some_and(|x| x == "html") {
                out.push(p);
            }
        }
        out
    }
}

/// REQ-389 (A1): a `// rivet: verifies <ID>` source marker is verification
/// evidence for `rivet validate` and `rivet coverage`, as it already was for
/// `rivet verify`, so a marker-verified requirement no longer reads as
/// unverified, and an unmarked one still does.
///
/// rivet: verifies REQ-389
#[test]
fn verifies_markers_count_for_validate_and_coverage() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    std::fs::write(
        dir.join("artifacts/requirements.yaml"),
        "artifacts:\n  - id: REQ-1\n    type: requirement\n    title: T\n    status: implemented\n  - id: REQ-2\n    type: requirement\n    title: U\n    status: implemented\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(
        dir.join("tests/t.rs"),
        "// rivet: verifies REQ-1\nfn t() {}\n",
    )
    .unwrap();
    let json = |args: &[&str]| -> serde_json::Value {
        let out = Command::new(rivet_bin())
            .args(["--project", dirs])
            .args(args)
            .args(["--format", "json"])
            .output()
            .expect("run rivet");
        serde_json::from_slice(&out.stdout).expect("json")
    };

    let verification_findings: Vec<String> = json(&["validate"])["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["rule"] == "requirement-verification")
        .map(|d| d["artifact_id"].as_str().unwrap_or_default().to_string())
        .collect();
    assert_eq!(
        verification_findings,
        vec!["REQ-2".to_string()],
        "only the unmarked requirement is reported"
    );

    let coverage = json(&["coverage"]);
    let rule = coverage["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "requirement-verification")
        .expect("the rule")
        .clone();
    assert_eq!(rule["covered"], 1, "{rule}");
    assert_eq!(rule["total"], 2, "{rule}");
}

/// A requirement marked `corrective: true` fixes a defect or closes a gap: it
/// is satisfied by its fix, not by a feature, so the dev schema exempts it
/// from requirement-coverage (maintainer decision). It still needs
/// verification. validate (salsa and --direct) and coverage agree.
// rivet: verifies REQ-389
#[test]
fn corrective_requirements_are_exempt_from_requirement_coverage_only() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    std::fs::write(
        dir.join("artifacts").join("requirements.yaml"),
        "artifacts:\n  \
         - id: REQ-001\n    type: requirement\n    title: a fix\n    status: implemented\n    \
         fields:\n      corrective: true\n  \
         - id: REQ-002\n    type: requirement\n    title: a capability\n    status: implemented\n",
    )
    .unwrap();

    let flagged = |args: &[&str], rule: &str| -> Vec<String> {
        let out = Command::new(rivet_bin())
            .args(["--project", dirs])
            .args(args)
            .args(["--format", "json"])
            .output()
            .expect("validate");
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
        let mut ids: Vec<String> = v["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .filter(|d| d["rule"] == rule)
            .filter_map(|d| d["artifact_id"].as_str().map(str::to_string))
            .collect();
        ids.sort();
        ids
    };
    for args in [&["validate"][..], &["validate", "--direct"][..]] {
        assert_eq!(
            flagged(args, "requirement-coverage"),
            vec!["REQ-002"],
            "{args:?}: the corrective requirement is exempt"
        );
        assert_eq!(
            flagged(args, "requirement-verification"),
            vec!["REQ-001", "REQ-002"],
            "{args:?}: verification is still required of both"
        );
    }

    let out = Command::new(rivet_bin())
        .args(["--project", dirs, "coverage", "--format", "json"])
        .output()
        .expect("coverage");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json");
    let rule = v["rules"]
        .as_array()
        .expect("rules")
        .iter()
        .find(|r| r["name"] == "requirement-coverage")
        .expect("the rule")
        .clone();
    assert_eq!(
        rule["total"], 1,
        "coverage leaves the exempt source out: {rule}"
    );
}

/// An explicit `target: ""` is a malformed link: both validate paths report it
/// as a broken link (maintainer decision). The salsa path used to drop it, so
/// the default `rivet validate` passed where `--direct` failed. Found by the
/// yaml_footguns fuzzer, which failed on it every scheduled run.
// rivet: verifies REQ-028
#[test]
fn an_empty_link_target_fails_validate_on_both_paths() {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    let dirs = dir.to_str().unwrap();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--dir", dirs])
            .output()
            .expect("init")
            .status
            .success()
    );
    std::fs::write(
        dir.join("artifacts").join("requirements.yaml"),
        "artifacts:\n  \
         - id: REQ-001\n    type: requirement\n    title: Seed\n    status: draft\n    \
         links:\n      - type: derives-from\n        target: \"\"\n",
    )
    .unwrap();
    for args in [&["validate"][..], &["validate", "--direct"][..]] {
        let out = Command::new(rivet_bin())
            .args(["--project", dirs])
            .args(args)
            .output()
            .expect("validate");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(
            !out.status.success(),
            "{args:?} must fail on an empty link target; stdout:\n{text}"
        );
        assert!(
            text.contains("link 'derives-from' targets '' which does not exist"),
            "{args:?} must name the broken link; stdout:\n{text}"
        );
    }
}

// ── rivet yaml to-json (REQ-408, #1094) ─────────────────────────────────

/// Run `rivet yaml to-json <args>` in an empty directory (no rivet.yaml),
/// feeding `stdin`; returns (exit ok, stdout, stderr).
fn yaml_to_json(args: &[&str], stdin: Option<&str>) -> (bool, String, String) {
    use std::io::Write as _;
    let dir = tempfile::tempdir().expect("temp dir");
    let mut child = Command::new(rivet_bin())
        .args(["yaml", "to-json"])
        .args(args)
        .current_dir(dir.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn rivet");
    {
        let mut pipe = child.stdin.take().expect("stdin pipe");
        if let Some(text) = stdin {
            pipe.write_all(text.as_bytes()).expect("write stdin");
        }
    }
    let out = child.wait_with_output().expect("wait");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn yaml_file(text: &str) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("in.yaml");
    std::fs::write(&path, text).expect("write yaml");
    let p = path.to_str().expect("utf8 path").to_string();
    (dir, p)
}

// rivet: verifies REQ-408
#[test]
fn yaml_to_json_prints_exact_pretty_json_in_document_order() {
    let (_d, path) = yaml_file("zeta: 1\nalpha:\n  - x\n  - {k: v}\nmid: null\nempty: []\n");
    let (ok, stdout, stderr) = yaml_to_json(&[&path], None);
    assert!(ok, "stderr: {stderr}");
    assert_eq!(
        stdout,
        "{\n  \"zeta\": 1,\n  \"alpha\": [\n    \"x\",\n    {\n      \"k\": \"v\"\n    }\n  ],\n  \"mid\": null,\n  \"empty\": []\n}\n"
    );
}

// rivet: verifies REQ-408
#[test]
fn yaml_to_json_compact_is_one_line() {
    let (_d, path) = yaml_file("b: 1\na: [x, true]\n");
    let (ok, stdout, _) = yaml_to_json(&["--compact", &path], None);
    assert!(ok);
    assert_eq!(stdout, "{\"b\":1,\"a\":[\"x\",true]}\n");
}

// rivet: verifies REQ-408
#[test]
fn yaml_to_json_reads_stdin_with_dash() {
    let (ok, stdout, stderr) = yaml_to_json(&["-", "--compact"], Some("k: v\n"));
    assert!(ok, "stderr: {stderr}");
    assert_eq!(stdout, "{\"k\":\"v\"}\n");
}

// rivet: verifies REQ-408
#[test]
fn yaml_to_json_refuses_a_tag_with_line_and_column() {
    let (_d, path) = yaml_file("a: 1\nb: !t x\n");
    let (ok, stdout, stderr) = yaml_to_json(&[&path], None);
    assert!(!ok, "a tag must exit non-zero");
    assert_eq!(stdout, "", "nothing on stdout on error");
    assert!(
        stderr.contains("in.yaml:2:4: "),
        "stderr must carry file:line:column, got: {stderr}"
    );
}

// rivet: verifies REQ-408
#[test]
fn yaml_to_json_refuses_complex_keys_and_multi_document() {
    // An explicit key is refused at its `?` indicator (#1254).
    for (src, at) in [
        ("? [a]\n: 1\n", "in.yaml:1:1: "),
        ("a: 1\n---\nb: 2\n", "in.yaml:2:1: "),
        ("a: [\n", "in.yaml:2:1: "),
    ] {
        let (_d, path) = yaml_file(src);
        let (ok, stdout, stderr) = yaml_to_json(&[&path], None);
        assert!(!ok, "{src:?} must be refused");
        assert_eq!(stdout, "");
        assert!(stderr.contains(at), "{src:?}: {stderr}");
    }
}

// rivet: verifies REQ-408
#[test]
fn yaml_to_json_stringifies_numeric_and_bool_keys() {
    let (ok, stdout, stderr) = yaml_to_json(&["-", "--compact"], Some("1: a\ntrue: b\n2.5: c\n"));
    assert!(ok, "stderr: {stderr}");
    assert_eq!(stdout, "{\"1\":\"a\",\"true\":\"b\",\"2.5\":\"c\"}\n");
}

// rivet: verifies REQ-408
#[test]
fn yaml_to_json_rejects_null_key() {
    let (ok, stdout, stderr) = yaml_to_json(&["-"], Some("~: 1\n"));
    assert!(!ok);
    assert_eq!(stdout, "");
    assert!(stderr.contains("mapping key #1 is null"), "{stderr}");
}

// rivet: verifies REQ-408
#[test]
fn yaml_to_json_rejects_nan_and_infinity() {
    for src in ["a: .nan\n", "a: [1, .inf]\n"] {
        let (ok, stdout, stderr) = yaml_to_json(&["-"], Some(src));
        assert!(!ok, "{src:?}");
        assert_eq!(stdout, "");
        assert!(
            stderr.contains("NaN and infinity cannot be represented in JSON"),
            "{stderr}"
        );
    }
}

// rivet: verifies REQ-408
#[test]
fn yaml_to_json_expands_anchors() {
    let (ok, stdout, _) = yaml_to_json(&["-", "--compact"], Some("a: &x [1, 2]\nb: *x\n"));
    assert!(ok);
    assert_eq!(stdout, "{\"a\":[1,2],\"b\":[1,2]}\n");
}

// rivet: verifies REQ-408
#[test]
fn yaml_to_json_missing_file_fails_without_stdout() {
    let (ok, stdout, stderr) = yaml_to_json(&["/nonexistent/none.yaml"], None);
    assert!(!ok);
    assert_eq!(stdout, "");
    assert!(stderr.contains("none.yaml"), "{stderr}");
}

/// The fenced block of language `lang` in the rivet-yaml README.
fn readme_block(lang: &str) -> String {
    let readme = std::fs::read_to_string(project_root().join("rivet-yaml/README.md"))
        .expect("rivet-yaml/README.md");
    let fence = format!("```{lang}\n");
    let start = readme
        .find(&fence)
        .unwrap_or_else(|| panic!("no {lang} block"))
        + fence.len();
    let end = readme[start..].find("```").expect("closing fence") + start;
    readme[start..end].to_string()
}

// rivet: verifies REQ-408
#[test]
fn readme_shell_examples_are_commands_the_cli_accepts() {
    let sh = readme_block("sh");
    let (_d, path) = yaml_file("a: 1\n");
    let mut seen = 0;
    for line in sh.lines().filter(|l| l.contains("rivet yaml to-json")) {
        // Take the text after `rivet yaml to-json`, up to a `#` comment.
        let tail = line.split("rivet yaml to-json").nth(1).unwrap();
        let tail = tail.split('#').next().unwrap().trim();
        let stdin = line.contains("| rivet");
        let args: Vec<String> = tail
            .split_whitespace()
            .map(|a| {
                if a == "config.yml" {
                    path.clone()
                } else {
                    a.to_string()
                }
            })
            .collect();
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let (ok, stdout, stderr) = yaml_to_json(&refs, stdin.then_some("a: 1\n"));
        assert!(ok, "README command `{line}` failed: {stderr}");
        assert!(
            stdout.contains("\"a\""),
            "README command `{line}`: {stdout}"
        );
        seen += 1;
    }
    assert_eq!(seen, 3, "README should show three to-json invocations");
}

// rivet: verifies REQ-408
#[test]
fn readme_python_example_runs_against_the_real_binary() {
    let snippet = readme_block("python");
    assert!(
        snippet.contains(r#"["rivet", "yaml", "to-json", path]"#),
        "the README snippet must call exactly `rivet yaml to-json <path>`"
    );
    if Command::new("python3").arg("--version").output().is_err() {
        // A skip must be loud: the exact-command assertion above still ran.
        eprintln!("SKIPPED python run: python3 not installed; command text was checked");
        return;
    }
    let (_d, path) = yaml_file("name: demo\nitems: [1, 2]\n1: one\n");
    let bin_dir = rivet_bin().parent().unwrap().to_path_buf();
    let script = format!(
        "{snippet}\nd = load_yaml({path:?})\nassert d == {{'name': 'demo', 'items': [1, 2], '1': 'one'}}, d\nprint('ok')\n"
    );
    let mut paths = vec![bin_dir];
    paths.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let out = Command::new("python3")
        .arg("-I")
        .arg("-c")
        .arg(&script)
        .env("PATH", std::env::join_paths(paths).unwrap())
        .output()
        .expect("run python3");
    assert!(
        out.status.success(),
        "python example failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "ok");
}

// ── recorded results as evidence (#1128 / #1129) ───────────────────────

/// A dev project with four approved requirements in release v1 and one
/// hand-written hardware-in-the-loop run recorded straight against them —
/// pass, fail, skip, and one never run. `rivet_yaml_extra` is appended to
/// rivet.yaml (a `results:` key, a `release:` block).
fn recorded_results_project(rivet_yaml_extra: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("artifacts")).unwrap();
    std::fs::create_dir_all(dir.join("results")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        format!(
            "project:\n  name: hitl\n  schemas: [common, dev]\nsources:\n  - path: artifacts\n    \
             format: generic-yaml\n{rivet_yaml_extra}"
        ),
    )
    .unwrap();
    let mut arts = String::from("artifacts:\n");
    for (id, status) in [
        ("REQ-PIX-001", "verified"),
        ("REQ-PIX-002", "verified"),
        ("REQ-PIX-003", "verified"),
        ("REQ-PIX-004", "verified"),
    ] {
        arts.push_str(&format!(
            "  - id: {id}\n    type: requirement\n    title: {id}\n    status: {status}\n    \
             release: v1\n"
        ));
    }
    std::fs::write(dir.join("artifacts/reqs.yaml"), arts).unwrap();
    std::fs::write(
        dir.join("results/hitl.yaml"),
        "run:\n  id: hitl-2026-10-27\n  timestamp: \"2026-10-27T10:00:00Z\"\n  \
         environment: hitl-pixhawk-6x\nresults:\n  - artifact: REQ-PIX-001\n    status: pass\n  \
         - artifact: REQ-PIX-002\n    status: fail\n  - artifact: REQ-PIX-003\n    status: skip\n",
    )
    .unwrap();
    tmp
}

fn rivet_json(dir: &std::path::Path, args: &[&str]) -> (bool, serde_json::Value) {
    let out = Command::new(rivet_bin())
        .args(["--project", dir.to_str().unwrap()])
        .args(args)
        .output()
        .expect("run rivet");
    let v = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "{args:?}: not JSON ({e}). stdout: {} stderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    });
    (out.status.success(), v)
}

/// #1128: a passing hardware run recorded against a requirement covers it;
/// a failing or only-skipped one does not, and says why.
// rivet: verifies REQ-414
#[test]
fn coverage_tests_counts_a_passing_recorded_result() {
    let tmp = recorded_results_project("results: results\n");
    let (_, v) = rivet_json(tmp.path(), &["coverage", "--tests", "--format", "json"]);
    let by_results = &v["covered_by_results"];
    assert_eq!(by_results.as_array().map(Vec::len), Some(1), "{v:#}");
    assert_eq!(by_results[0][0], "REQ-PIX-001");
    assert_eq!(by_results[0][1][0]["environment"], "hitl-pixhawk-6x");
    assert_eq!(
        v["uncovered"],
        serde_json::json!(["REQ-PIX-002", "REQ-PIX-003", "REQ-PIX-004"])
    );
    assert_eq!(
        v["uncovered_evidence"],
        serde_json::json!({"REQ-PIX-002": "failing", "REQ-PIX-003": "not-exercised"})
    );
}

/// #1128: a project that declares no `results:` gets exactly the JSON shape
/// it got before — the new fields are additive and omitted when empty.
// rivet: verifies REQ-414
#[test]
fn coverage_tests_json_is_unchanged_without_results() {
    let tmp = recorded_results_project("");
    let (_, v) = rivet_json(tmp.path(), &["coverage", "--tests", "--format", "json"]);
    let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        ["broken_refs", "covered", "total_markers", "uncovered"]
    );
    assert_eq!(v["uncovered"].as_array().map(Vec::len), Some(4));
}

/// #1129: under `release.require: results` a verified requirement is ready
/// only with a passing recorded result; a failing, only-skipped or missing
/// result withholds it, and the JSON row says which.
// rivet: verifies REQ-413
#[test]
fn release_status_require_results_withholds_without_a_passing_result() {
    let tmp = recorded_results_project("results: results\nrelease:\n  require: results\n");
    let (ok, v) = rivet_json(tmp.path(), &["release", "status", "v1", "--format", "json"]);
    assert!(!ok, "not cuttable must exit non-zero: {v:#}");
    assert_eq!(v["cuttable"], false);
    let rows: Vec<(String, String)> = v["not_verified"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["id"].as_str().unwrap().to_string(),
                r["result_evidence"]
                    .as_str()
                    .unwrap_or("(absent)")
                    .to_string(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("REQ-PIX-002".to_string(), "failing".to_string()),
            ("REQ-PIX-003".to_string(), "not-exercised".to_string()),
            ("REQ-PIX-004".to_string(), "no-results".to_string()),
        ]
    );
}

/// #1129: the mode refuses to run with nowhere to read results from, rather
/// than report every artifact as having no result.
// rivet: verifies REQ-413
#[test]
fn release_status_require_results_needs_a_results_directory() {
    let tmp = recorded_results_project("release:\n  require: results\n");
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            tmp.path().to_str().unwrap(),
            "release",
            "status",
            "v1",
        ])
        .output()
        .expect("run rivet");
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("needs a `results:` directory"), "{stderr}");
}

/// #1129: the default is unchanged. With the same recorded failures on disk,
/// the status-mode gate still cuts on status alone and its JSON gains no key.
// rivet: verifies REQ-413
#[test]
fn release_status_default_mode_ignores_recorded_results() {
    let tmp = recorded_results_project("results: results\n");
    let (ok, v) = rivet_json(tmp.path(), &["release", "status", "v1", "--format", "json"]);
    assert!(ok, "{v:#}");
    assert_eq!(v["cuttable"], true);
    assert_eq!(v["not_verified"], serde_json::json!([]));
    let tmp = recorded_results_project("results: results\nrelease:\n  require: evidence\n");
    let (_, v) = rivet_json(tmp.path(), &["release", "status", "v1", "--format", "json"]);
    for row in v["not_verified"].as_array().unwrap() {
        assert!(
            row.get("result_evidence").is_none(),
            "evidence mode gained a key: {row}"
        );
    }
}

/// #1241: a requirement that declares `verify-on` is ready under
/// `require: results` only with a pass in every listed environment; a
/// missing one is named, in the text and in the JSON row.
// rivet: verifies REQ-429
#[test]
fn release_status_require_results_needs_a_pass_on_each_verify_on_environment() {
    let tmp = recorded_results_project("results: results\nrelease:\n  require: results\n");
    let dir = tmp.path();
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        "artifacts:\n  - id: REQ-PIX-001\n    type: requirement\n    title: on two boards\n    \
         status: verified\n    release: v1\n    fields:\n      verify-on: [hitl-pixhawk-6x, rpi5]\n",
    )
    .unwrap();
    let (ok, v) = rivet_json(dir, &["release", "status", "v1", "--format", "json"]);
    assert!(!ok, "a missing environment must withhold: {v:#}");
    let row = &v["not_verified"][0];
    assert_eq!(row["id"], "REQ-PIX-001", "{v:#}");
    assert_eq!(row["result_evidence"], "not-exercised");
    assert_eq!(row["not_exercised_on"], serde_json::json!(["rpi5"]));
    let out = Command::new(rivet_bin())
        .args([
            "--project",
            dir.to_str().unwrap(),
            "release",
            "status",
            "v1",
        ])
        .output()
        .expect("run rivet");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("not exercised on rpi5 (verify-on)"),
        "{stdout}"
    );

    std::fs::write(
        dir.join("results/rpi5.yaml"),
        "run:\n  id: rpi5-2026-10-28\n  timestamp: \"2026-10-28T10:00:00Z\"\n  \
         environment: rpi5\nresults:\n  - artifact: REQ-PIX-001\n    status: pass\n",
    )
    .unwrap();
    let (ok, v) = rivet_json(dir, &["release", "status", "v1", "--format", "json"]);
    assert!(ok, "a pass on each listed environment is ready: {v:#}");
    assert_eq!(v["cuttable"], true);
}

/// #1146: `rivet link --help` / `rivet unlink --help` must name `verifies`
/// in the link-type examples (it is the link type most-commonly needed to
/// record that a test verifies a requirement) and point to the schema-list
/// and docs commands that enumerate the full set. An agent reading `--help`
/// alone must be able to find the type without consulting the user guide.
///
/// rivet: verifies REQ-007
#[test]
fn link_and_unlink_help_name_verifies_and_point_to_schema_discovery() {
    for subcmd in ["link", "unlink"] {
        let out = Command::new(rivet_bin())
            .args([subcmd, "--help"])
            .env("COLUMNS", "9999") // keep paragraphs unwrapped
            .output()
            .unwrap_or_else(|e| panic!("rivet {subcmd} --help: {e}"));
        assert!(
            out.status.success(),
            "rivet {subcmd} --help exited non-zero: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let help = String::from_utf8_lossy(&out.stdout);
        assert!(
            help.contains("verifies"),
            "`rivet {subcmd} --help` must name `verifies` as a link-type example; got:\n{help}"
        );
        assert!(
            help.contains("rivet schema list") || help.contains("rivet docs artifact-format"),
            "`rivet {subcmd} --help` must point to `rivet schema list` or \
             `rivet docs artifact-format` for the full set of link types; got:\n{help}"
        );
    }
}

// ── #838 / REQ-308: `rivet verify` clause discharge ─────────────────────────

/// A dev project whose REQ-1 states three numbered clauses and REQ-2 none,
/// both implemented with marker evidence. Returns the temp dir and a runner.
fn clause_project(extra: &str) -> (tempfile::TempDir, impl Fn(&[&str]) -> std::process::Output) {
    let tmp = tempfile::tempdir().expect("temp dir");
    let dir = tmp.path().to_path_buf();
    assert!(
        Command::new(rivet_bin())
            .args(["init", "--preset", "dev", "--dir", dir.to_str().unwrap()])
            .current_dir(&dir)
            .output()
            .expect("init")
            .status
            .success()
    );
    std::fs::write(
        dir.join("artifacts/reqs.yaml"),
        format!(
            "artifacts:\n  - id: REQ-1\n    type: requirement\n    title: Three\n    status: implemented\n    description: |-\n      The gate must:\n      1. refuse without evidence\n      2. record the discharge\n      3. flag renumbering\n  - id: REQ-2\n    type: requirement\n    title: Plain\n    status: implemented\n    description: No list here.\n{extra}"
        ),
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("tests")).unwrap();
    std::fs::write(
        dir.join("tests/t.rs"),
        "// rivet: verifies REQ-1\n// rivet: verifies REQ-2\n// rivet: verifies REQ-3\nfn t() {}\n",
    )
    .unwrap();
    // `current_dir` keeps the embedded schemas in use: with no `schemas/` in
    // the project, rivet otherwise falls back to `./schemas` of the caller.
    let run = move |args: &[&str]| {
        Command::new(rivet_bin())
            .args(["--project", dir.to_str().unwrap()])
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("run rivet")
    };
    (tmp, run)
}

fn stderr_of(o: &std::process::Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn stdout_of(o: &std::process::Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// The fields block `rivet verify` wrote for REQ-1, line by line.
fn req1_fields(tmp: &tempfile::TempDir) -> Vec<String> {
    let yaml = std::fs::read_to_string(tmp.path().join("artifacts/reqs.yaml")).unwrap();
    let block = &yaml[..yaml.find("  - id: REQ-2").unwrap()];
    block
        .lines()
        .skip_while(|l| *l != "    fields:")
        .skip(1)
        .map(str::to_string)
        .collect()
}

/// A clause list makes `rivet verify` refuse until the discharge is
/// declared; a partial one needs a note; what is recorded is a real list, a
/// note and a fingerprint, and re-running it is idempotent.
// rivet: verifies REQ-308
#[test]
fn verify_clause_discharge_refuses_then_records() {
    let (tmp, run) = clause_project("");

    let o = run(&["verify", "REQ-1"]);
    assert!(!o.status.success());
    assert!(
        stderr_of(&o).contains(
            "refusing to verify 'REQ-1': the description states 3 numbered clause(s); \
             pass `--clauses-discharged 1-3` to advance"
        ),
        "{}",
        stderr_of(&o)
    );

    let o = run(&["verify", "REQ-1", "--clauses-discharged", "1,2"]);
    assert!(!o.status.success());
    assert!(
        stderr_of(&o).contains("clause(s) 3 are not discharged"),
        "{}",
        stderr_of(&o)
    );

    let o = run(&[
        "verify",
        "REQ-1",
        "--clauses-discharged",
        "1,2",
        "--note",
        "  ",
    ]);
    assert!(!o.status.success(), "a blank note is no note");
    assert!(stderr_of(&o).contains("clause(s) 3 are not discharged"));

    let o = run(&["verify", "REQ-1", "--clauses-discharged", "4"]);
    assert!(!o.status.success());
    assert!(
        stderr_of(&o).contains("clause 4 does not exist: the description states clauses 1-3"),
        "{}",
        stderr_of(&o)
    );

    let o = run(&["verify", "REQ-1", "--clauses-discharged", "x"]);
    assert!(!o.status.success());
    assert!(
        stderr_of(&o).contains("invalid --clauses-discharged"),
        "{}",
        stderr_of(&o)
    );
    assert!(req1_fields(&tmp).is_empty(), "no refusal may write");

    let o = run(&[
        "verify",
        "REQ-1",
        "--clauses-discharged",
        "2,1",
        "--note",
        "3 pending #99",
    ]);
    assert!(o.status.success(), "{}", stderr_of(&o));
    assert!(
        stdout_of(&o).contains("clauses: 2 of 3 discharged; pending [3]: 3 pending #99"),
        "{}",
        stdout_of(&o)
    );
    let fields = req1_fields(&tmp);
    assert_eq!(fields[0], "      discharged-clauses: [1, 2]", "{fields:?}");
    assert_eq!(
        fields[1], "      discharge-note: \"3 pending #99\"",
        "{fields:?}"
    );
    assert!(
        fields[2].starts_with("      discharge-fingerprint: sha256:") && fields[2].len() == 100,
        "{fields:?}"
    );
    let yaml = std::fs::read_to_string(tmp.path().join("artifacts/reqs.yaml")).unwrap();
    assert!(
        yaml.contains("    title: Three\n    status: verified\n"),
        "{yaml}"
    );

    // The same command again changes nothing on disk.
    let before = std::fs::read_to_string(tmp.path().join("artifacts/reqs.yaml")).unwrap();
    let o = run(&[
        "verify",
        "REQ-1",
        "--clauses-discharged",
        "1-2",
        "--note",
        "3 pending #99",
    ]);
    assert!(o.status.success(), "{}", stderr_of(&o));
    let after = std::fs::read_to_string(tmp.path().join("artifacts/reqs.yaml")).unwrap();
    assert_eq!(before, after);

    // No flags on a verified artifact is today's no-op.
    let o = run(&["verify", "REQ-1"]);
    assert!(o.status.success());
    assert!(stdout_of(&o).contains("REQ-1 is already verified — nothing to do."));

    // The recorded discharge validates: no unknown-field, no staleness.
    let v = run(&["validate", "--format", "json"]);
    let vj = stdout_of(&v);
    assert!(!vj.contains("discharge-stale"), "{vj}");
    assert!(!vj.contains("is not defined in schema"), "{vj}");
}

/// Once the pending clause lands, the discharge is recorded again on the
/// verified artifact; a full discharge must replace the old note rather than
/// leave it describing clause 3 as pending.
// rivet: verifies REQ-308
#[test]
fn verify_clause_discharge_rerecords_on_a_verified_artifact() {
    let (tmp, run) = clause_project("");
    let o = run(&[
        "verify",
        "REQ-1",
        "--clauses-discharged",
        "1-2",
        "--note",
        "3 pending",
    ]);
    assert!(o.status.success(), "{}", stderr_of(&o));

    let o = run(&[
        "verify",
        "REQ-1",
        "--clauses-discharged",
        "1-3",
        "--dry-run",
    ]);
    assert!(!o.status.success(), "the refusal also holds in a dry run");
    assert!(
        stderr_of(&o).contains(
            "it carries a discharge-note from an earlier partial discharge (\"3 pending\")"
        ),
        "{}",
        stderr_of(&o)
    );

    let o = run(&[
        "verify",
        "REQ-1",
        "--clauses-discharged",
        "1-3",
        "--note",
        "3 landed",
        "--dry-run",
    ]);
    assert!(o.status.success(), "{}", stderr_of(&o));
    assert!(
        stdout_of(&o).contains("clauses: all 3 discharged"),
        "{}",
        stdout_of(&o)
    );
    assert!(
        stdout_of(&o).contains("dry run: REQ-1 would have its discharge recorded again"),
        "{}",
        stdout_of(&o)
    );
    assert_eq!(req1_fields(&tmp)[0], "      discharged-clauses: [1, 2]");

    let o = run(&[
        "verify",
        "REQ-1",
        "--clauses-discharged",
        "1-3",
        "--note",
        "3 landed",
    ]);
    assert!(o.status.success(), "{}", stderr_of(&o));
    let fields = req1_fields(&tmp);
    assert_eq!(fields[0], "      discharged-clauses: [1, 2, 3]");
    assert_eq!(fields[1], "      discharge-note: 3 landed");
}

/// A full discharge on an artifact with no earlier note writes no note.
// rivet: verifies REQ-308
#[test]
fn verify_full_discharge_writes_no_note() {
    let (tmp, run) = clause_project("");
    let o = run(&[
        "verify",
        "REQ-1",
        "--clauses-discharged",
        "1-3",
        "--dry-run",
    ]);
    assert!(o.status.success(), "{}", stderr_of(&o));
    assert!(stdout_of(&o).contains("would be advanced implemented -> verified"));
    let o = run(&["verify", "REQ-1", "--clauses-discharged", "1-3"]);
    assert!(o.status.success(), "{}", stderr_of(&o));
    let fields = req1_fields(&tmp);
    assert_eq!(fields.len(), 2, "{fields:?}");
    assert_eq!(fields[0], "      discharged-clauses: [1, 2, 3]");
    assert!(fields[1].starts_with("      discharge-fingerprint: sha256:"));
}

/// A description with no clause list keeps today's flow, and a flag on it
/// is refused rather than recorded against nothing.
// rivet: verifies REQ-308
#[test]
fn verify_without_a_clause_list_is_unchanged() {
    let (tmp, run) = clause_project("");
    let o = run(&["verify", "REQ-2", "--clauses-discharged", "1"]);
    assert!(!o.status.success());
    assert!(
        stderr_of(&o).contains("the description states no numbered clause list"),
        "{}",
        stderr_of(&o)
    );
    let o = run(&["verify", "REQ-2", "--note", "   "]);
    assert!(!o.status.success(), "a blank --note is still a flag");
    assert!(stderr_of(&o).contains("the description states no numbered clause list"));
    let o = run(&["verify", "REQ-2"]);
    assert!(o.status.success(), "{}", stderr_of(&o));
    let yaml = std::fs::read_to_string(tmp.path().join("artifacts/reqs.yaml")).unwrap();
    let req2 = &yaml[yaml.find("  - id: REQ-2").unwrap()..];
    assert!(req2.contains("status: verified"), "{req2}");
    assert!(!req2.contains("discharge"), "{req2}");
}

/// `--explain-clauses` reports what detection sees, for any status, writes
/// nothing, and is allowed under `--qualification-mode`.
// rivet: verifies REQ-308
#[test]
fn verify_explain_clauses_reports_and_writes_nothing() {
    let extra = "  - id: REQ-3\n    type: requirement\n    title: Override\n    status: draft\n    description: |-\n      Two clauses, stated in prose.\n      # rivet: clauses = 2\n  - id: REQ-4\n    type: requirement\n    title: Ambiguous\n    status: implemented\n    description: |-\n      1. first\n      3. third\n";
    let (tmp, run) = clause_project(extra);
    let before = std::fs::read_to_string(tmp.path().join("artifacts/reqs.yaml")).unwrap();

    let o = run(&[
        "--qualification-mode",
        "verify",
        "REQ-1",
        "--explain-clauses",
    ]);
    assert!(o.status.success(), "{}", stderr_of(&o));
    assert_eq!(
        stdout_of(&o),
        "REQ-1: 3 clause(s):\n  1. refuse without evidence\n  2. record the discharge\n  3. flag renumbering\n"
    );
    let o = run(&["verify", "REQ-2", "--explain-clauses"]);
    assert!(
        stdout_of(&o).starts_with("REQ-2: no numbered clause list;"),
        "{}",
        stdout_of(&o)
    );
    let o = run(&["verify", "REQ-3", "--explain-clauses"]);
    assert!(
        o.status.success(),
        "a draft can be explained: {}",
        stderr_of(&o)
    );
    assert_eq!(
        stdout_of(&o),
        "REQ-3: 2 clause(s), set by `# rivet: clauses = 2`.\n"
    );
    let o = run(&["verify", "REQ-4", "--explain-clauses"]);
    assert!(
        stdout_of(&o).starts_with("REQ-4: ambiguous clause numbering ("),
        "{}",
        stdout_of(&o)
    );

    let o = run(&["verify", "REQ-4", "--clauses-discharged", "1"]);
    assert!(!o.status.success());
    assert!(
        stderr_of(&o).contains("cannot tell how many clauses"),
        "{}",
        stderr_of(&o)
    );

    let o = run(&[
        "--qualification-mode",
        "verify",
        "REQ-1",
        "--clauses-discharged",
        "1-3",
    ]);
    assert!(!o.status.success(), "a recording verify is still a write");
    assert!(
        stderr_of(&o).contains("--qualification-mode: refusing"),
        "{}",
        stderr_of(&o)
    );

    let o = run(&["verify", "REQ-1", "--explain-clauses", "--dry-run"]);
    assert_eq!(o.status.code(), Some(2), "explain conflicts with --dry-run");

    let after = std::fs::read_to_string(tmp.path().join("artifacts/reqs.yaml")).unwrap();
    assert_eq!(before, after);
}

/// Editing a clause after the discharge is recorded makes `rivet validate`
/// report `discharge-stale` on that artifact; recording it again clears it.
// rivet: verifies REQ-308
#[test]
fn verify_discharge_goes_stale_when_a_clause_is_edited() {
    let (tmp, run) = clause_project("");
    let stale = |run: &dyn Fn(&[&str]) -> std::process::Output| {
        let v = run(&["validate", "--format", "json"]);
        let j: serde_json::Value = serde_json::from_slice(&v.stdout).expect("validate json");
        j["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["rule"] == "discharge-stale")
            .map(|d| d["artifact_id"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let o = run(&["verify", "REQ-1", "--clauses-discharged", "1-3"]);
    assert!(o.status.success(), "{}", stderr_of(&o));
    assert_eq!(stale(&run), Vec::<String>::new());

    let path = tmp.path().join("artifacts/reqs.yaml");
    let yaml = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        yaml.replace("2. record the discharge", "2. record the discharge durably"),
    )
    .unwrap();
    assert_eq!(stale(&run), vec!["REQ-1".to_string()]);

    let o = run(&["verify", "REQ-1", "--clauses-discharged", "1-3"]);
    assert!(o.status.success(), "{}", stderr_of(&o));
    assert_eq!(stale(&run), Vec::<String>::new());
}

/// A backtick line inside a clause could hide the clauses after it from a
/// fence parser, so a description mixing fences and numbered lines is refused
/// as ambiguous until its count is stated; discharging clause 1 never passes
/// as full.
// rivet: verifies REQ-308
#[test]
fn verify_refuses_a_fence_beside_numbered_clauses_until_counted() {
    let extra = "  - id: REQ-3\n    type: requirement\n    title: Fence\n    status: implemented\n    description: |-\n      The tool shall:\n      1. refuse the force flag:\n         ```--force``` is never accepted\n      2. log every refusal\n      3. exit non-zero\n";
    let (tmp, run) = clause_project(extra);
    let o = run(&["verify", "REQ-3", "--clauses-discharged", "1"]);
    assert!(!o.status.success(), "{}", stdout_of(&o));
    assert!(
        stderr_of(&o).contains("the description has a code fence and a line opening with a number"),
        "{}",
        stderr_of(&o)
    );
    let path = tmp.path().join("artifacts/reqs.yaml");
    let yaml = std::fs::read_to_string(&path).unwrap();
    assert!(!yaml[yaml.find("  - id: REQ-3").unwrap()..].contains("status: verified"));

    // Stating the count settles it, and clause 1 alone is then partial.
    std::fs::write(&path, format!("{yaml}      # rivet: clauses = 3\n")).unwrap();
    let o = run(&["verify", "REQ-3", "--clauses-discharged", "1"]);
    assert!(!o.status.success());
    assert!(
        stderr_of(&o).contains("clause(s) 2,3 are not discharged"),
        "{}",
        stderr_of(&o)
    );
}

/// #1168: `coverage --tests`, `trace` and `trace-results` show the recorded
/// clause discharge next to the marker count: `2/3` for a partial discharge,
/// `stale` once the clauses are edited, and no fraction for a requirement
/// whose description states no clause list.
// rivet: verifies REQ-308
#[test]
fn coverage_and_trace_show_clause_discharge() {
    let (tmp, run) = clause_project("");
    let o = run(&[
        "verify",
        "REQ-1",
        "--clauses-discharged",
        "1,2",
        "--note",
        "3 pending #99",
    ]);
    assert!(o.status.success(), "{}", stderr_of(&o));
    let o = run(&["verify", "REQ-2"]);
    assert!(o.status.success(), "{}", stderr_of(&o));

    let lines = |o: &std::process::Output| -> Vec<String> {
        stdout_of(o).lines().map(str::to_string).collect()
    };
    let json_of = |o: &std::process::Output| -> serde_json::Value {
        serde_json::from_str(&stdout_of(o)).expect("json")
    };

    // Partial discharge: text and JSON.
    let o = run(&["coverage", "--tests"]);
    let text = lines(&o);
    assert!(
        text.contains(&"  REQ-1  1 test marker  clauses 2/3".to_string()),
        "{text:#?}"
    );
    assert!(
        text.contains(&"  REQ-2  1 test marker  clauses \u{2014}".to_string()),
        "{text:#?}"
    );
    let j = json_of(&run(&["coverage", "--tests", "--format", "json"]));
    assert_eq!(
        j["discharge"]["REQ-1"],
        serde_json::json!({"discharged": 2, "total": 3, "stale": false}),
        "{j:#}"
    );
    assert!(j["discharge"].get("REQ-2").is_none(), "{j:#}");

    let text = lines(&run(&["trace", "REQ-1"]));
    assert!(
        text.contains(&"  clauses discharged: 2/3".to_string()),
        "{text:#?}"
    );
    let text = lines(&run(&["trace-results", "REQ-1"]));
    assert!(
        text.contains(&"  clauses discharged: 2/3".to_string()),
        "{text:#?}"
    );
    let j = json_of(&run(&["trace-results", "REQ-1", "--format", "json"]));
    assert_eq!(
        j["discharge"],
        serde_json::json!({"discharged": 2, "total": 3, "stale": false}),
        "{j:#}"
    );

    // No clause list: no fraction anywhere.
    assert!(!stdout_of(&run(&["trace", "REQ-2"])).contains("clauses discharged"));
    assert!(!stdout_of(&run(&["trace-results", "REQ-2"])).contains("clauses discharged"));
    let j = json_of(&run(&["trace-results", "REQ-2", "--format", "json"]));
    assert!(j.get("discharge").is_none(), "{j:#}");

    // Edit a clause: the record is stale, and its old fraction is not shown.
    let path = tmp.path().join("artifacts/reqs.yaml");
    let yaml = std::fs::read_to_string(&path).unwrap();
    let edited = yaml.replace("2. record the discharge", "2. record the judgement");
    assert_ne!(yaml, edited);
    std::fs::write(&path, edited).unwrap();

    let text = lines(&run(&["coverage", "--tests"]));
    assert!(
        text.contains(&"  REQ-1  1 test marker  clauses stale".to_string()),
        "{text:#?}"
    );
    let j = json_of(&run(&["coverage", "--tests", "--format", "json"]));
    assert_eq!(
        j["discharge"]["REQ-1"],
        serde_json::json!({"discharged": null, "total": 3, "stale": true}),
        "{j:#}"
    );
    let text = lines(&run(&["trace", "REQ-1"]));
    assert!(
        text.contains(&"  clauses discharged: stale".to_string()),
        "{text:#?}"
    );
    let j = json_of(&run(&["trace-results", "REQ-1", "--format", "json"]));
    assert_eq!(j["discharge"]["stale"], serde_json::json!(true), "{j:#}");
}

/// #1403 kill criterion: `rivet coverage --format json` shows
/// `swe1-allocated-to-swe2` as covered/total, and one more unallocated sw-req
/// raises that rule's warning count by exactly one.
// rivet: verifies REQ-010
#[test]
fn swe1_allocated_to_swe2_counts_unallocated_sw_reqs() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("rivet.yaml"),
        "project:\n  name: t\n  schemas: [common, aspice]\n\
         sources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.path().join("artifacts")).unwrap();
    let base = "artifacts:\n  \
                - id: SWR-1\n    type: sw-req\n    title: a\n    status: approved\n  \
                - id: SWR-2\n    type: sw-req\n    title: b\n    status: approved\n  \
                - id: ARC-1\n    type: sw-arch-component\n    title: c\n    status: approved\n    \
                links:\n      - type: allocated-from\n        target: SWR-1\n";
    let run = |args: &[&str]| -> serde_json::Value {
        let out = Command::new(rivet_bin())
            .args(args)
            .current_dir(dir.path())
            .output()
            .expect("run rivet");
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "{args:?} must print JSON ({e}). stdout: {} stderr: {}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        })
    };
    let rule = |cov: &serde_json::Value| -> serde_json::Value {
        cov["rules"]
            .as_array()
            .expect("coverage rules")
            .iter()
            .find(|r| r["name"] == "swe1-allocated-to-swe2")
            .cloned()
            .expect("swe1-allocated-to-swe2 in coverage")
    };
    let warnings = |v: &serde_json::Value| -> Vec<String> {
        v["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .filter(|d| d["rule"] == "swe1-allocated-to-swe2" && d["severity"] == "warning")
            .map(|d| d["artifact_id"].as_str().unwrap_or_default().to_string())
            .collect()
    };

    std::fs::write(dir.path().join("artifacts/a.yaml"), base).unwrap();
    let r = rule(&run(&["coverage", "--format", "json"]));
    assert_eq!(
        (r["covered"].as_u64(), r["total"].as_u64()),
        (Some(1), Some(2))
    );
    assert_eq!(r["uncovered_ids"], serde_json::json!(["SWR-2"]));
    assert_eq!(
        warnings(&run(&["validate", "--format", "json"])),
        vec!["SWR-2"]
    );

    let more =
        format!("{base}  - id: SWR-3\n    type: sw-req\n    title: d\n    status: approved\n");
    std::fs::write(dir.path().join("artifacts/a.yaml"), more).unwrap();
    let r = rule(&run(&["coverage", "--format", "json"]));
    assert_eq!(
        (r["covered"].as_u64(), r["total"].as_u64()),
        (Some(1), Some(3))
    );
    assert_eq!(
        warnings(&run(&["validate", "--format", "json"])),
        vec!["SWR-2", "SWR-3"]
    );
}

/// A dev project in a temp dir with `artifacts/a.yaml` set to `artifacts`.
fn dev_project(artifacts: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp dir");
    let init = Command::new(rivet_bin())
        .args(["init", "--preset", "dev", "--dir"])
        .arg(dir.path())
        .output()
        .expect("init");
    assert!(init.status.success());
    std::fs::remove_file(dir.path().join("artifacts/requirements.yaml")).unwrap();
    std::fs::write(dir.path().join("artifacts/a.yaml"), artifacts).unwrap();
    dir
}

/// #1284: `coverage` and `validate` counted a source marker as verification,
/// `check gaps-json` and `validate --explain` listed the same rule as open.
// rivet: verifies REQ-389
#[test]
fn gaps_json_and_explain_count_source_markers() {
    let dir = dev_project(
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: marked\n    status: approved\n  - id: REQ-002\n    type: requirement\n    title: not\n    status: approved\n",
    );
    std::fs::create_dir(dir.path().join("tests")).unwrap();
    std::fs::write(
        dir.path().join("tests/t.rs"),
        "// rivet: verifies REQ-001\n#[test]\nfn t() {}\n",
    )
    .unwrap();
    let run = |args: &[&str]| {
        let out = Command::new(rivet_bin())
            .arg("--project")
            .arg(dir.path())
            .args(args)
            .output()
            .expect("run rivet");
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let gaps: serde_json::Value = serde_json::from_str(&run(&["check", "gaps-json"])).unwrap();
    let unverified: Vec<_> = gaps["gaps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| g.to_string().contains("requirement-verification"))
        .map(|g| g["artifact_id"].as_str().unwrap())
        .collect();
    assert_eq!(unverified, ["REQ-002"], "{gaps}");
    let explain = |id| run(&["validate", "--explain", id]);
    let marked = explain("REQ-001");
    assert!(marked.contains("source marker"), "{marked}");
    assert!(!explain("REQ-002").contains("source marker"));
}

/// #1167: a project without `schemas/` took the caller's `./schemas`, so its
/// verdict depended on the directory rivet was started from.
// rivet: verifies REQ-010
#[test]
fn schemas_do_not_come_from_the_callers_directory() {
    let dir = dev_project(
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n    status: draft\n",
    );
    let elsewhere = tempfile::tempdir().unwrap();
    std::fs::create_dir(elsewhere.path().join("schemas")).unwrap();
    std::fs::write(
        elsewhere.path().join("schemas/dev.yaml"),
        "schema:\n  name: dev\n  version: \"9.9.9\"\nartifact-types: []\n",
    )
    .unwrap();
    let validate = |cwd: &std::path::Path| {
        let out = Command::new(rivet_bin())
            .current_dir(cwd)
            .arg("--project")
            .arg(dir.path())
            .arg("validate")
            .output()
            .expect("run rivet");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };
    let here = validate(dir.path());
    assert!(here.0, "{}", here.1);
    assert_eq!(validate(elsewhere.path()), here);
}

/// #1352: a proof had to be recorded as `analysis`.
// rivet: verifies REQ-010
#[test]
fn dev_verification_method_accepts_formal_verification() {
    let refused = |method: &str| {
        let dir = dev_project(&format!(
            "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n    status: draft\n  - id: VER-001\n    type: verification\n    title: proof\n    status: draft\n    fields:\n      method: {method}\n    links:\n      - type: verifies\n        target: REQ-001\n"
        ));
        let out = Command::new(rivet_bin())
            .arg("--project")
            .arg(dir.path())
            .args(["validate", "--format", "json"])
            .output()
            .expect("run rivet");
        String::from_utf8_lossy(&out.stdout).contains("field 'method'")
    };
    assert!(!refused("formal-verification"));
    assert!(refused("guesswork"));
}

/// The output of `rivet --project dir args…`: exit code, stdout, stderr.
fn run_in(dir: &std::path::Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(rivet_bin())
        .arg("--project")
        .arg(dir)
        .args(args)
        .output()
        .expect("run rivet");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// #1438 made `NON-ASCII` in a trailer an unknown id. Next to an id it is a
/// word; alone it is taken for a mistyped id.
// rivet: verifies REQ-239
#[test]
fn an_uppercase_word_next_to_an_id_is_not_an_unknown_id() {
    let dir = dev_project(
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n  - id: REQ-SEAM-WIT\n    type: requirement\n    title: s\n",
    );
    let config = dir.path().join("rivet.yaml");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str("commits:\n  trailers:\n    Refs: relates-to\n");
    std::fs::write(&config, text).unwrap();
    let check = |refs: &str| {
        let msg = dir.path().join("msg");
        std::fs::write(&msg, format!("fix: x\n\nRefs: {refs}\n")).unwrap();
        run_in(dir.path(), &["commit-msg-check", msg.to_str().unwrap()])
    };
    for ok in ["REQ-001, NON-ASCII names", "REQ-SEAM-WIT"] {
        let (code, _, err) = check(ok);
        assert_eq!(code, Some(0), "{ok}: {err}");
    }
    for (bad, id) in [
        ("REQ-SEAM-WAT", "REQ-SEAM-WAT"),
        ("REQ-001, REQ-002", "REQ-002"),
    ] {
        let (code, _, err) = check(bad);
        assert_eq!(code, Some(1), "{bad}");
        assert!(
            err.contains("unknown artifact IDs") && err.contains(id),
            "{err}"
        );
    }
}

/// #1057: `add --field` stored a reserved key as a literal under `fields:`,
/// which `modify --set-field` refuses.
// rivet: verifies REQ-031
#[test]
fn add_refuses_the_reserved_fields_that_modify_refuses() {
    let dir = dev_project("artifacts:\n");
    let (code, _, err) = run_in(
        dir.path(),
        &[
            "add",
            "-t",
            "requirement",
            "--title",
            "t",
            "--field",
            "provenance.reviewed-by=me",
        ],
    );
    assert_eq!(code, Some(1));
    assert!(err.contains("reserved top-level key 'provenance'"), "{err}");
}

/// `source-file` is reserved, but the stpa schema declares it on `controller`.
// rivet: verifies REQ-007
#[test]
fn add_accepts_a_reserved_name_that_the_type_declares() {
    let dir = dev_project("artifacts:\n");
    let config = dir.path().join("rivet.yaml");
    let text = std::fs::read_to_string(&config).unwrap();
    assert!(text.contains("dev"), "{text}");
    std::fs::write(&config, text.replacen("dev", "stpa", 1)).unwrap();
    let args = [
        "add",
        "-t",
        "controller",
        "--title",
        "c",
        "--field",
        "source-file=a.c",
    ];
    let (code, out, err) = run_in(dir.path(), &args);
    assert_eq!(code, Some(0), "{out}{err}");
    let id = out.lines().last().unwrap();
    let args = ["modify", id, "--set-field", "source-file=b.c"];
    let (code, out, err) = run_in(dir.path(), &args);
    assert_eq!(code, Some(0), "{out}{err}");
}

/// #1332: the rule table ignored `--scan-paths`, and a path that does not
/// exist was not an error.
// rivet: verifies REQ-389
#[test]
fn coverage_scan_paths_apply_to_the_rule_table() {
    let dir = dev_project(
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n    status: approved\n",
    );
    std::fs::create_dir(dir.path().join("tests")).unwrap();
    std::fs::write(
        dir.path().join("controls.toml"),
        "# rivet: verifies REQ-001\n",
    )
    .unwrap();
    let covered = |extra: &[&str]| {
        let mut args = vec!["coverage", "--format", "json"];
        args.extend_from_slice(extra);
        let (code, out, err) = run_in(dir.path(), &args);
        assert_eq!(code, Some(0), "{err}");
        let json: serde_json::Value = serde_json::from_str(&out).unwrap();
        json["rules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["name"] == "requirement-verification")
            .unwrap()["covered"]
            .as_u64()
    };
    assert_eq!(covered(&[]), Some(0));
    assert_eq!(covered(&["--scan-paths", "controls.toml"]), Some(1));
    for tests in [&["--tests"][..], &[]] {
        let args = [&["coverage", "--scan-paths", "gone"], tests].concat();
        let (code, _, err) = run_in(dir.path(), &args);
        assert_eq!(code, Some(2), "{err}");
        assert!(err.contains("does not exist"), "{err}");
    }
}

/// #1119: the refusal asked for an incoming `verifies` link, which an artifact
/// that does the verifying cannot get.
// rivet: verifies REQ-007
#[test]
fn verify_names_the_marker_route_for_a_verification_artifact() {
    let dir = dev_project(
        "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n    status: implemented\n  - id: VER-001\n    type: verification\n    title: v\n    status: implemented\n    links:\n      - type: verifies\n        target: REQ-001\n",
    );
    let (code, _, err) = run_in(dir.path(), &["verify", "VER-001"]);
    assert_eq!(code, Some(1));
    assert!(err.contains("`// rivet: verifies VER-001` marker"), "{err}");
    assert!(!err.contains("incoming"), "{err}");
    std::fs::create_dir(dir.path().join("tests")).unwrap();
    std::fs::write(
        dir.path().join("tests/t.rs"),
        "// rivet: verifies VER-001\n#[test]\nfn t() {}\n",
    )
    .unwrap();
    let (code, _, err) = run_in(dir.path(), &["verify", "VER-001"]);
    assert_eq!(code, Some(0), "{err}");
}

/// #1309: a field that holds one id is a reference, not prose.
// rivet: verifies REQ-004
#[test]
fn a_field_holding_only_an_id_is_not_a_prose_mention() {
    let mentions = |rationale: &str| {
        let dir = dev_project(&format!(
            "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n    status: draft\n  - id: DD-001\n    type: design-decision\n    title: d\n    status: draft\n    fields:\n      rationale: {rationale}\n"
        ));
        let (_, out, _) = run_in(dir.path(), &["validate"]);
        out.contains("prose mentions 'REQ-001'")
    };
    assert!(!mentions("REQ-001"));
    assert!(mentions("because of REQ-001"));
}

/// #1444: no blank line after a new file's root key, and `modify` takes
/// `--status` as `add` does.
// rivet: verifies REQ-031
#[test]
fn modify_takes_status_and_add_leaves_no_blank_first_line() {
    let dir = dev_project("artifacts:\n");
    let file = dir.path().join("artifacts/a.yaml");
    let path = file.to_str().unwrap();
    let (code, _, err) = run_in(
        dir.path(),
        &["add", "-t", "requirement", "--title", "t", "--file", path],
    );
    assert_eq!(code, Some(0), "{err}");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("artifacts:\n  - id: REQ-001\n"), "{text}");
    let (code, _, err) = run_in(dir.path(), &["modify", "REQ-001", "--status", "approved"]);
    assert_eq!(code, Some(0), "{err}");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("status: approved"), "{text}");
}
