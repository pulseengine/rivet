//! Test-to-requirement source scanner.
//!
//! Scans source files for marker comments/attributes that link tests to
//! requirements, then computes test coverage against the artifact store.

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
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::schema::Schema;
use crate::store::Store;

// ---------------------------------------------------------------------------
// Data types
// ---------------------------------------------------------------------------

/// A single test marker found in source code.
#[derive(Debug, Clone, Serialize)]
pub struct TestMarker {
    /// Function/method name if detectable, otherwise "file:line".
    pub test_name: String,
    /// Source file containing the marker.
    pub file: PathBuf,
    /// Line number (1-based) where the marker was found.
    pub line: usize,
    /// Link type: "verifies" or "partially-verifies".
    pub link_type: String,
    /// Target artifact ID (e.g., "REQ-001").
    pub target_id: String,
}

/// A compiled regex pattern for detecting test markers in a specific language.
#[derive(Debug, Clone)]
pub struct MarkerPattern {
    /// Language this pattern applies to (e.g., "rust", "python", "generic").
    pub language: String,
    /// Compiled regex with capture groups.
    pub pattern: Regex,
    /// Capture group index for the link type.
    pub link_type_group: usize,
    /// Capture group index for the artifact ID.
    pub id_group: usize,
}

/// Test coverage report computed from markers and the artifact store.
#[derive(Debug, Clone, Serialize)]
pub struct TestCoverage {
    /// Artifact IDs that have at least one test marker, with their markers.
    pub covered: Vec<(String, Vec<TestMarker>)>,
    /// Artifact IDs with no test markers.
    pub uncovered: Vec<String>,
    /// Total number of markers found.
    pub total_markers: usize,
    /// Markers referencing artifact IDs that do not exist in the store.
    pub broken_refs: Vec<TestMarker>,
}

/// What recorded results add to a marker-based [`TestCoverage`] (#1128),
/// from [`result_coverage`]. A separate type rather than new fields on
/// `TestCoverage`, which is exhaustively constructible through the public
/// API: growing it would break every such literal.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ResultCoverage {
    /// IDs the markers left uncovered that have a PASSING recorded result,
    /// for the requirement itself or for something tracing to it — a HITL or
    /// silicon run, an imported JUnit result — with the passing hits.
    pub covered_by_results: Vec<(String, Vec<crate::result_trace::EvidenceHit>)>,
    /// Uncovered IDs that DO have recorded results, none passing: why a
    /// recorded run did not count.
    pub uncovered_evidence: BTreeMap<String, crate::result_trace::EvidenceState>,
    /// The marker report's uncovered IDs that are still uncovered.
    pub still_uncovered: Vec<String>,
}

// ---------------------------------------------------------------------------
// Default patterns
// ---------------------------------------------------------------------------

/// Build the set of default marker patterns for supported languages.
pub fn default_patterns() -> Vec<MarkerPattern> {
    vec![
        // Rust comment: // rivet: verifies REQ-001
        MarkerPattern {
            language: "rust".into(),
            pattern: Regex::new(r"//!?\s*rivet:\s*(verifies|partially-verifies)\s+([\w-]+)")
                .expect("valid regex"),
            link_type_group: 1,
            id_group: 2,
        },
        // Rust attribute: #[rivet::verifies("REQ-001")]
        MarkerPattern {
            language: "rust".into(),
            pattern: Regex::new(r#"#\[rivet::(verifies|partially_verifies)\("([\w-]+)"\)\]"#)
                .expect("valid regex"),
            link_type_group: 1,
            id_group: 2,
        },
        // Config comment (YAML/TOML): # rivet: verifies REQ-001 (REQ-352)
        MarkerPattern {
            language: "config".into(),
            pattern: Regex::new(r"#\s*rivet:\s*(verifies|partially-verifies)\s+([\w-]+)")
                .expect("valid regex"),
            link_type_group: 1,
            id_group: 2,
        },
        // Python comment: # rivet: verifies REQ-001
        MarkerPattern {
            language: "python".into(),
            pattern: Regex::new(r"#\s*rivet:\s*(verifies|partially-verifies)\s+([\w-]+)")
                .expect("valid regex"),
            link_type_group: 1,
            id_group: 2,
        },
        // Shell comment: # rivet: verifies REQ-001
        MarkerPattern {
            language: "shell".into(),
            pattern: Regex::new(r"#\s*rivet:\s*(verifies|partially-verifies)\s+([\w-]+)")
                .expect("valid regex"),
            link_type_group: 1,
            id_group: 2,
        },
        // Robot Framework comment: # rivet: verifies REQ-001 (#1105)
        MarkerPattern {
            language: "robot".into(),
            pattern: Regex::new(r"#\s*rivet:\s*(verifies|partially-verifies)\s+([\w-]+)")
                .expect("valid regex"),
            link_type_group: 1,
            id_group: 2,
        },
        // Python decorator: @rivet_verifies("REQ-001")
        MarkerPattern {
            language: "python".into(),
            pattern: Regex::new(r#"@rivet_(verifies|partially_verifies)\("([\w-]+)"\)"#)
                .expect("valid regex"),
            link_type_group: 1,
            id_group: 2,
        },
        // Generic comment (C, C++, Java, etc.): // rivet: verifies REQ-001
        MarkerPattern {
            language: "generic".into(),
            pattern: Regex::new(r"//!?\s*rivet:\s*(verifies|partially-verifies)\s+([\w-]+)")
                .expect("valid regex"),
            link_type_group: 1,
            id_group: 2,
        },
        // Lean line comment: -- rivet: verifies VER-036 (#992)
        // Proof files are the artefacts PulseEngine's soundness stories rest
        // on — a Lean file carrying `#print axioms` IS the verification, and
        // the source-marker scanner previously had no `lean` entry so a
        // `.lean` file was skipped before any pattern ran. Same shape as the
        // shell gap (REQ-319) and the yaml/toml gap (REQ-352).
        MarkerPattern {
            language: "lean".into(),
            pattern: Regex::new(r"--\s*rivet:\s*(verifies|partially-verifies)\s+([\w-]+)")
                .expect("valid regex"),
            link_type_group: 1,
            id_group: 2,
        },
        // Lean block comment on a single line: /- rivet: verifies VER-036 -/
        // Multi-line block comments are out of scope; the reporter's use case
        // is a one-line marker at the top of an `AxiomCheck.lean` file.
        MarkerPattern {
            language: "lean".into(),
            pattern: Regex::new(r"/-\s*rivet:\s*(verifies|partially-verifies)\s+([\w-]+)\s*-/")
                .expect("valid regex"),
            link_type_group: 1,
            id_group: 2,
        },
        // Rocq/Coq block comment: (* rivet: verifies VER-036 *)
        // `(* ... *)` is the only comment form in Rocq, so a distinct
        // language is needed rather than reusing "generic" (which is `//`).
        MarkerPattern {
            language: "rocq".into(),
            pattern: Regex::new(r"\(\*\s*rivet:\s*(verifies|partially-verifies)\s+([\w-]+)\s*\*\)")
                .expect("valid regex"),
            link_type_group: 1,
            id_group: 2,
        },
    ]
}

/// Detect the language category from a file extension.
fn detect_language(path: &Path) -> Option<&'static str> {
    // Bazel reads these without an extension as well (#1294).
    if path
        .file_name()
        .is_some_and(|n| n == "BUILD" || n == "WORKSPACE")
    {
        return Some("python");
    }
    let ext = path.extension()?.to_str()?;
    match ext {
        "rs" => Some("rust"),
        // Starlark (`BUILD.bazel`, `defs.bzl`) has Python's comments and `def`.
        "py" | "pyi" | "bzl" | "bazel" => Some("python"),
        "c" | "h" | "cpp" | "cxx" | "cc" | "hpp" | "hxx" => Some("generic"),
        "java" => Some("generic"),
        "js" | "ts" | "jsx" | "tsx" => Some("generic"),
        "go" => Some("generic"),
        "swift" => Some("generic"),
        "kt" | "kts" => Some("generic"),
        // #870 / REQ-319: shell uses the same `#` comment convention as
        // Python, but had no entry here at all — so `scan_file` returned
        // before any pattern ran and a shell gate could never be evidence for
        // a requirement. Its own category rather than an alias for "python",
        // because the enclosing-function regex differs.
        "sh" | "bash" | "zsh" | "ksh" => Some("shell"),
        // REQ-352: a CI gate IS evidence, and CI gates live in YAML and TOML.
        // Without an entry here `scan_file` returns before any pattern runs, so
        // a workflow or a deny.toml policy could never be evidence for a
        // requirement — the identical gap #870/REQ-319 fixed for shell.
        // REQ-343 (the probe's runs-on) and REQ-347 (the advisories check) are
        // both CI-config changes with no test to carry a marker.
        "yml" | "yaml" | "toml" => Some("config"),
        // #992: proof files are the artefacts PulseEngine's soundness stories
        // rest on — Lean's `#guard_msgs`-pinned `#print axioms` IS the
        // verification, and there was no `lean` entry so a `.lean` file with
        // `-- rivet: verifies VER-NNN` was skipped before any pattern ran.
        // Own category rather than an alias for "generic" because Lean uses
        // `--` and `/- -/`, neither of which the generic `//` pattern matches.
        "lean" => Some("lean"),
        // `.v` is Rocq/Coq. (Verilog also uses `.v`, but the marker keyword is
        // `rivet:` and a Verilog file would only match if it carried one.)
        "v" => Some("rocq"),
        // #1105: Robot Framework suites (`.robot`) and resource files
        // (`.resource`) use `#` comments; test cases are not functions, so
        // the language has its own enclosing-name finder.
        "robot" | "resource" => Some("robot"),
        _ => None,
    }
}

/// Detect a script language from a `#!` line.
///
/// #870 / REQ-319: a shell gate frequently has no extension at all —
/// `tools/no-key-on-disk` rather than `tools/no-key-on-disk.sh`. Extension
/// detection alone silently skips those.
///
/// Deliberately only consulted for EXTENSIONLESS files (see `scan_file`), so a
/// tree full of images and binaries is not read looking for one.
fn detect_language_from_shebang(content: &str) -> Option<&'static str> {
    let first = content.lines().next()?;
    if !first.starts_with("#!") {
        return None;
    }
    if first.contains("bash") || first.contains("zsh") || first.contains("ksh") {
        return Some("shell");
    }
    // `/bin/sh`, `/usr/bin/env sh` — match on a word boundary so `shellcheck`
    // or a path containing "sh" does not qualify.
    if first.split(['/', ' ']).any(|t| t == "sh") {
        return Some("shell");
    }
    if first.contains("python") {
        return Some("python");
    }
    None
}

/// Try to find the enclosing function/method name by scanning backwards
/// from the marker line.
fn find_enclosing_function(lines: &[&str], marker_line: usize, language: &str) -> Option<String> {
    // Config files have no enclosing function. Returning None here rather than
    // falling through to the catch-all is deliberate: that regex matches
    // `function name(`, which appears inside a YAML `run: |` shell block, so
    // the catch-all would attribute a workflow marker to a shell helper several
    // steps away. The caller falls back to `file:line`, which is unambiguous —
    // and guessing a plausible-but-wrong name is exactly how REQ-326 happened.
    //
    // The same reasoning applies to proof files. Lean and Rocq name their
    // proofs `theorem foo :`, `lemma foo :`, `Theorem Foo :`, `Definition
    // Foo :` — none of which the generic catch-all (`fn|func|function|def|
    // void|int|bool|auto`) matches by intent. Falling through would attribute
    // a proof marker to a `def foo` inside a doc comment or a nearby unrelated
    // structure. `AxiomCheck.lean:1` beats a guessed proof name.
    if language == "config" || language == "lean" || language == "rocq" {
        return None;
    }
    if language == "robot" {
        return find_enclosing_robot_case(lines, marker_line);
    }
    // Compiled once per process. Compiling per marker cost most of a scan
    // (1,034 markers on rivet's own tree, seconds in a debug build), which
    // delayed dashboard startup once the dashboard scanned markers (REQ-389).
    static RUST: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"(?:pub\s+)?(?:async\s+)?fn\s+(\w+)").ok());
    static PYTHON: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"def\s+(\w+)").ok());
    // `name() {` and `function name {` are both POSIX-ish shell forms.
    static SHELL: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"(?:function\s+)?([A-Za-z_][\w-]*)\s*\(\s*\)").ok());
    // Generic: covers C/C++/Java/Go-style function declarations
    static GENERIC: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(r"(?:pub\s+)?(?:fn|func|function|def|void|int|bool|auto)\s+(\w+)\s*\(").ok()
    });
    let fn_pattern = match language {
        "rust" => &*RUST,
        "python" => &*PYTHON,
        "shell" => &*SHELL,
        _ => &*GENERIC,
    }
    .as_ref()?;

    // #892 / #787: look FORWARD first, but only across lines that can
    // legitimately sit between a marker and the item it annotates —
    // attributes, comments and blank lines. A marker written in the
    // conventional place
    //
    //     // rivet: verifies REQ-1
    //     #[test]
    //     fn the_test_it_annotates() { ... }
    //
    // used to be attributed to the function ABOVE it, because this function
    // only ever scanned backwards. The requirement mapping stayed right, so
    // `verify` still worked; the EVIDENCE LINE named the wrong test, which is
    // the part a reader auditing the V actually depends on.
    //
    // The walk must be bounded rather than unconditional. A marker inside a
    // body —
    //
    //     fn foo() {
    //         // rivet: verifies REQ-1
    //         assert!(...);
    //     }
    //
    // has real code on the next line, so the forward walk stops there and the
    // backward scan below correctly returns `foo`. Scanning forward without
    // that stop would attribute it to whatever `fn` came next.
    for line in lines.iter().skip(marker_line) {
        let t = line.trim();
        if let Some(caps) = fn_pattern.captures(line) {
            if let Some(name) = caps.get(1) {
                return Some(name.as_str().to_string());
            }
        }
        // Only these may separate a marker from what it annotates. Kept
        // deliberately small: `#` already covers Rust attributes (`#[test]`),
        // inner attributes (`#!`) and shell/Python comments, so spelling those
        // separately added disjuncts no test could distinguish. `pub` and
        // `async` were also dropped — they sit on the `fn` line itself, which
        // the pattern above already matches, so as separate lines they never
        // occur.
        let is_separator =
            t.is_empty() || t.starts_with('#') || t.starts_with("//") || t.starts_with('@');
        if !is_separator {
            break;
        }
    }

    // Scan backwards from the marker line to find the nearest function
    // declaration — the marker-inside-a-body case.
    for i in (0..marker_line).rev() {
        if let Some(caps) = fn_pattern.captures(lines[i]) {
            if let Some(name) = caps.get(1) {
                return Some(name.as_str().to_string());
            }
        }
    }
    None
}

/// Robot Framework: a test case (or keyword/task) is a NON-INDENTED line
/// under a `*** Test Cases ***` style section header; its body is indented.
/// A marker on the comment lines just before a case names that case; a
/// marker inside a body names the case it sits in. Only the case-bearing
/// sections (Test Cases, Tasks, Keywords) hold names: a non-indented line
/// under `*** Settings ***` or `*** Variables ***` is a setting or a
/// variable, not a test, and a marker there falls back to `file:line`
/// (None), as does a marker with no case around it. Neither scan crosses a
/// section header.
fn find_enclosing_robot_case(lines: &[&str], marker_line: usize) -> Option<String> {
    // The section header on `l`, if any: Some(true) when it is a case-bearing
    // section. Robot accepts any number of leading `*`, optional trailing
    // `*`, any case, and singular or plural names.
    let header = |l: &str| -> Option<bool> {
        if !l.starts_with('*') {
            return None;
        }
        let name = l.trim_matches(|c: char| c == '*' || c.is_whitespace());
        let name = name.to_ascii_lowercase();
        Some(matches!(
            name.as_str(),
            "test cases" | "test case" | "tasks" | "task" | "keywords" | "keyword"
        ))
    };
    let is_name = |l: &str| {
        let starts_col0 = l.chars().next().is_some_and(|c| !c.is_whitespace());
        starts_col0 && !l.starts_with('#') && header(l).is_none()
    };
    // Is the marker inside a case-bearing section? Nearest header above it.
    let in_case_section = lines[..marker_line.min(lines.len())]
        .iter()
        .rev()
        .find_map(|l| header(l))
        .unwrap_or(false);
    if !in_case_section {
        return None;
    }
    // Forward over blank and comment lines to the case the marker precedes.
    for line in lines.iter().skip(marker_line) {
        let t = line.trim();
        if is_name(line) {
            return Some(line.trim_end().to_string());
        }
        if !(t.is_empty() || t.starts_with('#')) {
            break;
        }
    }
    // Backward: the case whose body holds the marker.
    for i in (0..marker_line).rev() {
        if header(lines[i]).is_some() {
            break;
        }
        if is_name(lines[i]) {
            return Some(lines[i].trim_end().to_string());
        }
    }
    None
}

/// Normalise link types: convert underscores to hyphens.
fn normalise_link_type(raw: &str) -> String {
    raw.replace('_', "-")
}

// ---------------------------------------------------------------------------
// Scanning
// ---------------------------------------------------------------------------

/// Scan a list of paths (files or directories) for test markers.
///
/// Recursively walks directories.  For each file, detects the language from
/// its extension and applies the matching patterns.
///
/// With no project root known, each scanned directory is its own project
/// root: ignore files inside it apply, none above it is read. Callers that
/// scan sub-roots of a project should use [`scan_source_files_in_project`].
pub fn scan_source_files(paths: &[PathBuf], patterns: &[MarkerPattern]) -> Vec<TestMarker> {
    scan_with_root(None, paths, patterns)
}

/// Like [`scan_source_files`], for scan paths that live inside `project`.
///
/// Ignore files from the project root down to each scan root, and below,
/// apply (a `.gitignore` at the project root still governs `<project>/src`);
/// ignore files in directories ABOVE the project root are never read, so a
/// stray `.gitignore` in the user's home directory cannot hide evidence. A
/// scan path that is not inside the project is treated as its own root.
pub fn scan_source_files_in_project(
    project: &Path,
    paths: &[PathBuf],
    patterns: &[MarkerPattern],
) -> Vec<TestMarker> {
    scan_with_root(Some(project), paths, patterns)
}

fn scan_with_root(
    project: Option<&Path>,
    paths: &[PathBuf],
    patterns: &[MarkerPattern],
) -> Vec<TestMarker> {
    let mut markers = Vec::new();

    for path in paths {
        if path.is_dir() {
            scan_directory(project.unwrap_or(path), path, patterns, &mut markers);
        } else if path.is_file() {
            scan_file(path, patterns, &mut markers);
        }
    }

    markers
}

/// Name of the project-local ignore file honoured by marker scanning
/// (same syntax as a `.gitignore`), on top of `.gitignore`, `.ignore` and
/// `.git/info/exclude`.
pub const RIVETIGNORE_FILE: &str = ".rivetignore";

/// Where to start the walk and which directory is being scanned.
///
/// The walk starts at the project root and is pruned to the path down to
/// `dir`, so the ignore crate applies every ancestor's ignore files with
/// correct anchoring and reads nothing above the project root. Returns
/// `(walk_root, target)`, `target` being `dir` spelled under `walk_root`.
/// A `dir` outside the project, a symlinked `dir` or any path that cannot be
/// resolved is its own root.
fn walk_root_and_target(project: &Path, dir: &Path) -> (PathBuf, PathBuf) {
    let own = || (dir.to_path_buf(), dir.to_path_buf());
    if std::fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink()) {
        return own();
    }
    let (Ok(cp), Ok(cd)) = (project.canonicalize(), dir.canonicalize()) else {
        return own();
    };
    match cd.strip_prefix(&cp) {
        Ok(rel) => (project.to_path_buf(), project.join(rel)),
        Err(_) => own(),
    }
}

/// Recursively walk a directory and scan each source file.
///
/// The walk never follows symlinks: a symlinked directory is not entered, so
/// a link into a huge foreign tree (WSL's `/mnt/c`) or a link cycle cannot
/// stall validation. Symlinked files are skipped too, because a file reached
/// through a link is either also reachable by its real path or lives outside
/// the scanned tree. Ignore rules from `.gitignore`, `.ignore`,
/// `.git/info/exclude` and `.rivetignore` apply from the project root down
/// whether or not the tree is a checkout; the user's global ignore file and
/// ignore files above the project root are not read, so results do not
/// depend on the machine.
fn scan_directory(
    project: &Path,
    dir: &Path,
    patterns: &[MarkerPattern],
    markers: &mut Vec<TestMarker>,
) {
    let (root, target) = walk_root_and_target(project, dir);
    let walker = build_walker(&root, target.clone());

    for entry in walker.flatten() {
        if entry.file_type().is_some_and(|t| t.is_file()) && entry.path().starts_with(&target) {
            scan_file(entry.path(), patterns, markers);
        }
    }
}

/// The walk policy, in one place so tests can pin each setting.
fn build_walker(root: &Path, target: PathBuf) -> ignore::Walk {
    ignore::WalkBuilder::new(root)
        .follow_links(false)
        .hidden(false)
        .parents(false)
        .git_global(false)
        .require_git(false)
        .add_custom_ignore_filename(RIVETIGNORE_FILE)
        .sort_by_file_path(|a, b| a.cmp(b))
        .filter_entry(move |entry| {
            if entry.depth() == 0 || !entry.file_type().is_some_and(|t| t.is_dir()) {
                return true;
            }
            let path = entry.path();
            // The scan root and the directories leading to it from the
            // project root are never name-skipped; siblings off that path
            // are not entered at all.
            if target.starts_with(path) {
                return true;
            }
            if !path.starts_with(&target) {
                return false;
            }
            // Skip hidden directories and common non-source dirs.
            let name = entry.file_name().to_string_lossy();
            // `.github` is a real source directory — workflows are where CI
            // gates live, and a CI gate IS evidence (REQ-352). Every other
            // dot-dir stays skipped; `.git` in particular is not source and
            // is enormous.
            let skip_dot = name.starts_with('.') && name != ".github";
            !(skip_dot || name == "target" || name == "node_modules")
        })
        .build()
}

/// The ids a marker names, read from where its pattern captured the first
/// one: that id, any dotted suffix (`H-13.1`), then further ids after commas
/// (`REQ-102, REQ-103`). Only artifact-id-shaped tokens continue the list, so
/// prose after a comma is not read as an id.
fn marker_ids(rest: &str) -> Vec<String> {
    static FIRST: LazyLock<Option<Regex>> =
        LazyLock::new(|| Regex::new(r"^[\w-]+(?:\.[0-9]+)*").ok());
    static NEXT: LazyLock<Option<Regex>> = LazyLock::new(|| {
        Regex::new(r"^\s*,\s*([A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*-[0-9]+(?:\.[0-9]+)*)\b").ok()
    });
    let (Some(first), Some(next)) = (FIRST.as_ref(), NEXT.as_ref()) else {
        return Vec::new();
    };
    let Some(m) = first.find(rest) else {
        return Vec::new();
    };
    let mut ids = vec![m.as_str().to_string()];
    let mut tail = &rest[m.end()..];
    while let Some(c) = next.captures(tail) {
        if let Some(id) = c.get(1) {
            ids.push(id.as_str().to_string());
        }
        tail = &tail[c.get(0).map_or(tail.len(), |w| w.end())..];
    }
    ids
}

/// The text every built-in marker pattern contains.
const MARKER_LITERAL: &str = "rivet";

/// Scan a single file for test markers.
fn scan_file(path: &Path, patterns: &[MarkerPattern], markers: &mut Vec<TestMarker>) {
    // Extension first. Only when the file has NO extension do we read it to
    // check for a shebang — that keeps the fallback from touching every
    // unrecognised binary in the tree.
    let by_ext = detect_language(path);
    if by_ext.is_none() && path.extension().is_some() {
        return;
    }

    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return,
    };

    let language = match by_ext.or_else(|| detect_language_from_shebang(&content)) {
        Some(l) => l,
        None => return,
    };

    // Select patterns that match this language.
    let applicable: Vec<&MarkerPattern> = patterns
        .iter()
        .filter(|p| p.language == language || p.language == "generic")
        .collect();

    // Literal pre-filter: every built-in marker contains `rivet`, so a line
    // without it cannot match and a file without it has no markers. Running
    // the regexes on every line of the tree made the scan take seconds,
    // which delayed dashboard startup (REQ-389). Derived from each pattern's
    // source, so a custom pattern without the literal is still applied.
    let needs_literal: Vec<bool> = applicable
        .iter()
        .map(|p| p.pattern.as_str().contains(MARKER_LITERAL))
        .collect();
    if !content.contains(MARKER_LITERAL) && needs_literal.iter().all(|n| *n) {
        return;
    }

    let lines: Vec<&str> = content.lines().collect();

    for (line_idx, line) in lines.iter().enumerate() {
        let has_literal = line.contains(MARKER_LITERAL);
        for (pattern, needs) in applicable.iter().zip(&needs_literal) {
            if *needs && !has_literal {
                continue;
            }
            if let Some(caps) = pattern.pattern.captures(line) {
                let raw_link_type = caps
                    .get(pattern.link_type_group)
                    .map(|m| m.as_str())
                    .unwrap_or("verifies");
                // A marker may name several ids (`verifies SC-15, UCA-D-3`) and
                // dotted ones (`H-13.1`); the pattern captures where the list
                // starts and `marker_ids` reads the whole list.
                let Some(first) = caps.get(pattern.id_group) else {
                    continue;
                };
                let ids = marker_ids(&line[first.start()..]);
                if ids.is_empty() {
                    continue;
                }

                let link_type = normalise_link_type(raw_link_type);

                let test_name =
                    find_enclosing_function(&lines, line_idx, language).unwrap_or_else(|| {
                        format!(
                            "{}:{}",
                            path.file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("unknown"),
                            line_idx + 1,
                        )
                    });

                for target_id in ids {
                    markers.push(TestMarker {
                        test_name: test_name.clone(),
                        file: path.to_path_buf(),
                        line: line_idx + 1,
                        link_type: link_type.clone(),
                        target_id,
                    });
                }

                // Don't double-match the same line with another pattern for the same language.
                break;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Coverage computation
// ---------------------------------------------------------------------------

/// Compute test coverage by cross-referencing markers against the store.
///
/// An artifact type is "coverable" (i.e. should be verified by tests) if the
/// schema defines a traceability rule with a `required-backlink` that contains
/// "verifies" for that type. This is derived from the schema rather than
/// hardcoded prefixes.
///
/// If `schema` is `None`, all artifacts in the store are considered coverable.
/// Markers referencing IDs that do not exist in the store land in `broken_refs`.
pub fn compute_test_coverage(
    markers: &[TestMarker],
    store: &Store,
    schema: Option<&Schema>,
) -> TestCoverage {
    // Group markers by target artifact ID.
    let mut by_id: BTreeMap<String, Vec<TestMarker>> = BTreeMap::new();
    let mut broken_refs = Vec::new();

    for marker in markers {
        if store.contains(&marker.target_id) {
            by_id
                .entry(marker.target_id.clone())
                .or_default()
                .push(marker.clone());
        } else {
            broken_refs.push(marker.clone());
        }
    }

    // Determine which artifact types are "coverable" from the schema.
    // A type is coverable if any traceability rule has a `required-backlink`
    // containing "verifies" (or similar) for that source-type.
    let coverable_types: std::collections::HashSet<&str> = match schema {
        Some(s) => s
            .traceability_rules
            .iter()
            .filter(|rule| {
                rule.required_backlink
                    .as_deref()
                    .is_some_and(|bl| bl.contains("verifies"))
            })
            .map(|rule| rule.source_type.as_str())
            .collect(),
        None => {
            // No schema: treat all artifact types as coverable.
            store.types().collect()
        }
    };

    let mut coverable_ids: Vec<String> = store
        .iter()
        .filter(|a| coverable_types.contains(a.artifact_type.as_str()))
        .map(|a| a.id.clone())
        .collect();
    coverable_ids.sort();

    let mut covered = Vec::new();
    let mut uncovered = Vec::new();

    for id in &coverable_ids {
        if let Some(markers) = by_id.remove(id) {
            covered.push((id.clone(), markers));
        } else {
            uncovered.push(id.clone());
        }
    }

    // Also include non-coverable artifacts that happen to have markers.
    for (id, markers) in by_id {
        covered.push((id, markers));
    }

    // Sort covered by ID for stable output.
    covered.sort_by(|a, b| a.0.cmp(&b.0));

    let total_markers = markers.len() - broken_refs.len();

    TestCoverage {
        covered,
        uncovered,
        total_markers,
        broken_refs,
    }
}

/// Count recorded test results as coverage (#1128).
///
/// Every `uncovered` ID whose [`evidence_for`](crate::result_trace::evidence_for)
/// is `Passing` goes to `covered_by_results`, carrying the passing hits so a
/// reviewer can tell a bench run from a source test. A failing, errored or
/// only-skipped record does NOT cover: the ID stays in `still_uncovered`, and
/// its state is recorded in `uncovered_evidence`. Marker coverage is untouched.
pub fn result_coverage(
    coverage: &TestCoverage,
    graph: &crate::links::LinkGraph,
    results: &crate::results::ResultStore,
) -> ResultCoverage {
    use crate::result_trace::{EVIDENCE_DEPTH, EvidenceState, evidence_for};
    let mut rc = ResultCoverage::default();
    for id in &coverage.uncovered {
        let ev = evidence_for(id, graph, results, EVIDENCE_DEPTH);
        match ev.state {
            EvidenceState::Passing => {
                let hits = ev.passing().cloned().collect();
                rc.covered_by_results.push((id.clone(), hits));
            }
            EvidenceState::NoResults => rc.still_uncovered.push(id.clone()),
            state => {
                rc.uncovered_evidence.insert(id.clone(), state);
                rc.still_uncovered.push(id.clone());
            }
        }
    }
    rc
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Artifact;
    use std::io::Write;

    // rivet: verifies REQ-414
    #[test]
    fn only_a_passing_recorded_result_covers_an_unmarked_requirement() {
        use crate::results::{ResultStore, RunMetadata, TestResult, TestRun, TestStatus};
        let mut store = Store::new();
        for id in ["REQ-PASS", "REQ-FAIL", "REQ-SKIP", "REQ-NONE", "REQ-MARKED"] {
            store
                .insert(Artifact {
                    id: id.into(),
                    artifact_type: "requirement".into(),
                    ..Default::default()
                })
                .unwrap();
        }
        let marker = TestMarker {
            test_name: "t".into(),
            file: PathBuf::from("t.rs"),
            line: 1,
            link_type: "verifies".into(),
            target_id: "REQ-MARKED".into(),
        };
        let cov = compute_test_coverage(&[marker], &store, None);
        let mut results = ResultStore::new();
        results.insert(TestRun {
            run: RunMetadata {
                id: "bench-7".into(),
                timestamp: "2026-10-01".into(),
                source: Some("with-device".into()),
                environment: Some("hitl".into()),
                commit: None,
            },
            results: [
                ("REQ-PASS", TestStatus::Pass),
                ("REQ-FAIL", TestStatus::Fail),
                ("REQ-SKIP", TestStatus::Skip),
                ("REQ-MARKED", TestStatus::Fail),
            ]
            .into_iter()
            .map(|(a, st)| TestResult {
                artifact: a.into(),
                status: st,
                duration: None,
                message: None,
                links: Vec::new(),
            })
            .collect(),
            source_file: None,
        });
        let graph = crate::links::LinkGraph::build(&store, &crate::schema::Schema::merge(&[]));
        let rc = result_coverage(&cov, &graph, &results);

        let by_results: Vec<_> = rc
            .covered_by_results
            .iter()
            .map(|(id, hits)| {
                (
                    id.as_str(),
                    hits[0].run_id.as_str(),
                    hits[0].environment.as_deref(),
                )
            })
            .collect();
        assert_eq!(by_results, [("REQ-PASS", "bench-7", Some("hitl"))]);
        assert_eq!(rc.still_uncovered, ["REQ-FAIL", "REQ-NONE", "REQ-SKIP"]);
        assert_eq!(
            rc.uncovered_evidence.into_iter().collect::<Vec<_>>(),
            [
                (
                    "REQ-FAIL".to_string(),
                    crate::result_trace::EvidenceState::Failing
                ),
                (
                    "REQ-SKIP".to_string(),
                    crate::result_trace::EvidenceState::NotExercised
                ),
            ]
        );
        // Marker coverage is untouched, even with a failing recorded result.
        assert_eq!(cov.covered.len(), 1);
        assert_eq!(cov.covered[0].0, "REQ-MARKED");
    }
    use tempfile::TempDir;

    /// A marker's whole id list counts: comma-separated ids, dotted STPA ids
    /// and inner doc comments (`//!`) all used to lose ids silently. Prose
    /// after a comma is not read as an id.
    // rivet: verifies REQ-389
    #[test]
    fn marker_reads_id_lists_dotted_ids_and_inner_doc_comments() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let file = tmp.path().join("t.rs");
        std::fs::write(
            &file,
            "//! rivet: verifies REQ-102, REQ-103, REQ-104\n\
             // rivet: verifies SC-15, H-13.1\n#[test]\nfn a() {}\n\
             // rivet: verifies REQ-7, and also the docs\n#[test]\nfn b() {}\n",
        )
        .unwrap();
        let found = scan_source_files(&[file], &default_patterns());
        let ids: Vec<&str> = found.iter().map(|m| m.target_id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["REQ-102", "REQ-103", "REQ-104", "SC-15", "H-13.1", "REQ-7"]
        );
        assert_eq!(marker_ids("REQ-1"), vec!["REQ-1"]);
        assert_eq!(marker_ids("REQ-1."), vec!["REQ-1"]);
    }

    /// The `rivet` literal pre-filter skips only patterns that need the
    /// literal: a custom pattern without it still matches a file that never
    /// mentions `rivet`, and the built-in patterns still match a marker line.
    // rivet: verifies REQ-389
    #[test]
    fn literal_prefilter_keeps_custom_patterns_without_the_literal() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let file = tmp.path().join("t.rs");
        std::fs::write(&file, "// covers: verifies REQ-7\nfn a() {}\n").unwrap();
        let custom = vec![MarkerPattern {
            language: "rust".into(),
            pattern: Regex::new(r"//\s*covers:\s*(verifies)\s+([\w-]+)").unwrap(),
            link_type_group: 1,
            id_group: 2,
        }];
        let found = scan_source_files(&[file.clone()], &custom);
        let ids: Vec<&str> = found.iter().map(|m| m.target_id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["REQ-7"],
            "a custom pattern must not be filtered out"
        );

        std::fs::write(&file, "// rivet: verifies REQ-8\nfn b() {}\n").unwrap();
        let found = scan_source_files(&[file], &default_patterns());
        let ids: Vec<&str> = found.iter().map(|m| m.target_id.as_str()).collect();
        assert_eq!(ids, vec!["REQ-8"]);
    }

    /// Helper to create an artifact for the store.
    fn make_artifact(id: &str) -> Artifact {
        Artifact {
            id: id.into(),
            artifact_type: "requirement".into(),
            title: id.into(),
            description: None,
            status: None,
            release: None,
            tags: vec![],
            links: vec![],
            fields: Default::default(),
            fields_per_variant: Default::default(),
            provenance: None,
            source_file: None,
        }
    }

    /// Helper to write a file in a temp directory.
    fn write_file(dir: &Path, name: &str, content: &str) -> PathBuf {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(content.as_bytes()).unwrap();
        path
    }

    // ── Test: Rust comment marker ────────────────────────────────────────

    // rivet: verifies REQ-026
    #[test]
    fn rust_comment_marker_detected() {
        let tmp = TempDir::new().unwrap();
        write_file(
            tmp.path(),
            "tests/foo.rs",
            "\
fn test_something() {
    // rivet: verifies REQ-001
    assert!(true);
}
",
        );

        let markers = scan_source_files(&[tmp.path().to_path_buf()], &default_patterns());
        assert_eq!(markers.len(), 1);
        assert_eq!(markers[0].target_id, "REQ-001");
        assert_eq!(markers[0].link_type, "verifies");
        assert_eq!(markers[0].test_name, "test_something");
        assert_eq!(markers[0].line, 2);
    }

    // ── Walk policy: symlinks and ignore rules (#1097) ───────────────────

    /// A source file whose marker names `id`. Built with `concat!` so this
    /// test module does not itself contain a scannable marker line.
    fn marked(id: &str) -> String {
        format!("{}{id}\nfn t() {{}}\n", concat!("// riv", "et: verifies "))
    }

    fn scanned_ids(root: &Path) -> Vec<String> {
        let mut ids: Vec<String> = scan_source_files(&[root.to_path_buf()], &default_patterns())
            .into_iter()
            .map(|m| m.target_id)
            .collect();
        ids.sort();
        ids
    }

    // rivet: verifies REQ-405
    #[test]
    fn walk_finds_nested_marker_and_keeps_existing_skips() {
        let tmp = TempDir::new().unwrap();
        write_file(tmp.path(), "a/b/c/deep.rs", &marked("REQ-901"));
        write_file(tmp.path(), ".github/workflows/ci.rs", &marked("REQ-902"));
        write_file(tmp.path(), ".hidden/x.rs", &marked("REQ-903"));
        write_file(tmp.path(), "target/x.rs", &marked("REQ-904"));
        write_file(tmp.path(), "node_modules/x.rs", &marked("REQ-905"));
        // The name skips apply to directories only: a dot-FILE below the
        // root is source like any other, as it was before the ignore-crate
        // walk (a mutant that filtered files by name went unnoticed).
        write_file(tmp.path(), "a/.dotfile.rs", &marked("REQ-906"));
        assert_eq!(
            scanned_ids(tmp.path()),
            vec!["REQ-901", "REQ-902", "REQ-906"]
        );
    }

    // rivet: verifies REQ-405
    #[cfg(unix)]
    #[test]
    fn walk_does_not_enter_symlinked_directories() {
        let outside = TempDir::new().unwrap();
        write_file(outside.path(), "far.rs", &marked("REQ-911"));
        let tmp = TempDir::new().unwrap();
        write_file(tmp.path(), "real.rs", &marked("REQ-912"));
        std::os::unix::fs::symlink(outside.path(), tmp.path().join("link")).unwrap();
        assert_eq!(scanned_ids(tmp.path()), vec!["REQ-912"]);
    }

    // rivet: verifies REQ-405
    #[cfg(unix)]
    #[test]
    fn walk_terminates_on_symlink_loop() {
        // Two sibling directories that link to each other. A walk that
        // follows links reaches `a/to_b/y.rs` and `b/to_a/x.rs` (the ignore
        // crate's loop check only stops a link back to an ANCESTOR), so the
        // exact set of marker paths tells a link-following walk apart.
        let tmp = TempDir::new().unwrap();
        write_file(tmp.path(), "a/x.rs", &marked("REQ-921"));
        write_file(tmp.path(), "b/y.rs", &marked("REQ-922"));
        std::os::unix::fs::symlink(tmp.path().join("b"), tmp.path().join("a/to_b")).unwrap();
        std::os::unix::fs::symlink(tmp.path().join("a"), tmp.path().join("b/to_a")).unwrap();
        // Also a link back to an ancestor, the shape that can never end.
        std::os::unix::fs::symlink(tmp.path(), tmp.path().join("a/loop")).unwrap();
        let mut files: Vec<PathBuf> =
            scan_source_files(&[tmp.path().to_path_buf()], &default_patterns())
                .into_iter()
                .map(|m| m.file.strip_prefix(tmp.path()).unwrap().to_path_buf())
                .collect();
        files.sort();
        assert_eq!(
            files,
            vec![PathBuf::from("a/x.rs"), PathBuf::from("b/y.rs")]
        );
    }

    // rivet: verifies REQ-405
    #[cfg(unix)]
    #[test]
    fn walk_accepts_a_symlinked_scan_root() {
        let real = TempDir::new().unwrap();
        write_file(real.path(), "x.rs", &marked("REQ-931"));
        let holder = TempDir::new().unwrap();
        let root = holder.path().join("root");
        std::os::unix::fs::symlink(real.path(), &root).unwrap();
        assert_eq!(scanned_ids(&root), vec!["REQ-931"]);
    }

    // rivet: verifies REQ-405
    #[test]
    fn walk_skips_paths_ignored_by_gitignore() {
        let tmp = TempDir::new().unwrap();
        write_file(tmp.path(), ".gitignore", "vendored/\n*.gen.rs\n");
        write_file(tmp.path(), "src/keep.rs", &marked("REQ-941"));
        write_file(tmp.path(), "vendored/lib.rs", &marked("REQ-942"));
        write_file(tmp.path(), "src/x.gen.rs", &marked("REQ-943"));
        assert_eq!(scanned_ids(tmp.path()), vec!["REQ-941"]);
    }

    // rivet: verifies REQ-405
    #[test]
    fn walk_honours_rivetignore() {
        let tmp = TempDir::new().unwrap();
        write_file(tmp.path(), RIVETIGNORE_FILE, "fixtures/\n");
        write_file(tmp.path(), "src/keep.rs", &marked("REQ-951"));
        write_file(tmp.path(), "fixtures/f.rs", &marked("REQ-952"));
        assert_eq!(scanned_ids(tmp.path()), vec!["REQ-951"]);
    }

    // rivet: verifies REQ-405
    #[test]
    fn walk_honours_dot_ignore() {
        let tmp = TempDir::new().unwrap();
        write_file(tmp.path(), ".ignore", "scratch/\n");
        write_file(tmp.path(), "src/keep.rs", &marked("REQ-961"));
        write_file(tmp.path(), "scratch/s.rs", &marked("REQ-962"));
        assert_eq!(scanned_ids(tmp.path()), vec!["REQ-961"]);
    }

    // rivet: verifies REQ-405
    #[test]
    fn walk_honours_info_exclude() {
        let tmp = TempDir::new().unwrap();
        write_file(tmp.path(), ".git/info/exclude", "private/\n");
        // `.git` itself stays skipped, so a marker inside it never counts.
        write_file(tmp.path(), ".git/hooks/h.rs", &marked("REQ-973"));
        write_file(tmp.path(), "src/keep.rs", &marked("REQ-971"));
        write_file(tmp.path(), "private/p.rs", &marked("REQ-972"));
        assert_eq!(scanned_ids(tmp.path()), vec!["REQ-971"]);
    }

    /// The user's global ignore file must not change what is scanned. The
    /// ignore crate reads `$XDG_CONFIG_HOME/git/ignore`; that is process
    /// state and tests share a process under `cargo test`, so the check runs
    /// in a child process of this very test binary with its own environment
    /// and nothing is set in the parent.
    // rivet: verifies REQ-405
    #[test]
    fn walk_ignores_the_global_ignore_file() {
        const CHILD: &str = "RIVET_TEST_GLOBAL_IGNORE_PROJECT";
        if let Some(project) = std::env::var_os(CHILD) {
            // Child: the global file (set up by the parent) hides `vendored/`.
            let ids = scanned_ids(Path::new(&project));
            assert_eq!(ids, vec!["REQ-981", "REQ-982"]);
            return;
        }
        let tmp = TempDir::new().unwrap();
        let project = tmp.path().join("project");
        write_file(&project, "src/keep.rs", &marked("REQ-981"));
        write_file(&project, "vendored/v.rs", &marked("REQ-982"));
        let cfg = tmp.path().join("cfg");
        write_file(&cfg, "git/ignore", "vendored/\n");
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "walk_ignores_the_global_ignore_file",
                "--test-threads=1",
                "--nocapture",
            ])
            .env(CHILD, &project)
            .env("XDG_CONFIG_HOME", &cfg)
            .env("HOME", tmp.path())
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        // Guard against a child that ran zero tests and "passed".
        assert!(stdout.contains("1 passed"), "child did not run: {stdout}");
        assert!(
            out.status.success(),
            "global ignore file leaked into the scan: {stdout}{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    // rivet: verifies REQ-405
    #[test]
    fn ignore_files_above_the_project_root_are_not_read() {
        let tmp = TempDir::new().unwrap();
        // Stray ignore files in a parent of the project (think `~/.gitignore`).
        write_file(tmp.path(), ".gitignore", "*.rs\n");
        write_file(tmp.path(), ".ignore", "*.rs\n");
        let project = tmp.path().join("proj");
        write_file(&project, "src/x.rs", &marked("REQ-991"));
        let found =
            scan_source_files_in_project(&project, &[project.join("src")], &default_patterns());
        assert_eq!(found.len(), 1, "markers hidden by a file above the project");
        let found = scan_source_files_in_project(&project, &[project.clone()], &default_patterns());
        assert_eq!(found.len(), 1);
    }

    // rivet: verifies REQ-405
    #[test]
    fn project_root_ignore_files_apply_to_a_sub_root_scan() {
        let tmp = TempDir::new().unwrap();
        let project = tmp.path().join("proj");
        write_file(&project, ".gitignore", "vendored/\n/src/gen.rs\n");
        write_file(&project, RIVETIGNORE_FILE, "fixtures/\n");
        write_file(&project, "src/keep.rs", &marked("REQ-1001"));
        write_file(&project, "src/vendored/v.rs", &marked("REQ-1002"));
        write_file(&project, "src/fixtures/f.rs", &marked("REQ-1003"));
        // Anchored to the project root: hides src/gen.rs, not src/deep/gen.rs.
        write_file(&project, "src/gen.rs", &marked("REQ-1004"));
        write_file(&project, "src/deep/gen.rs", &marked("REQ-1005"));
        // A sibling of the scan root is not part of the scan.
        write_file(&project, "other/o.rs", &marked("REQ-1006"));
        // Nor is a file in a directory the walk passes through on its way to
        // the scan root: the walker yields it, and only the scan-root check
        // keeps it out (a mutant that relaxed that check went unnoticed).
        write_file(&project, "top.rs", &marked("REQ-1007"));
        let mut ids: Vec<String> =
            scan_source_files_in_project(&project, &[project.join("src")], &default_patterns())
                .into_iter()
                .map(|m| m.target_id)
                .collect();
        ids.sort();
        assert_eq!(ids, vec!["REQ-1001", "REQ-1005"]);
    }

    // rivet: verifies REQ-405
    #[test]
    fn a_scan_root_outside_the_project_is_its_own_root() {
        let tmp = TempDir::new().unwrap();
        let project = tmp.path().join("proj");
        let elsewhere = tmp.path().join("elsewhere");
        write_file(&project, ".gitignore", "*.rs\n");
        write_file(&elsewhere, "e.rs", &marked("REQ-1011"));
        let found =
            scan_source_files_in_project(&project, &[elsewhere.clone()], &default_patterns());
        assert_eq!(found.len(), 1);
    }

    // ── Robot attribution ────────────────────────────────────────────────

    fn robot_names(content: &str) -> Vec<(String, String)> {
        let dir = TempDir::new().unwrap();
        write_file(dir.path(), "s.robot", content);
        let mut v: Vec<(String, String)> =
            scan_source_files(&[dir.path().to_path_buf()], &default_patterns())
                .into_iter()
                .map(|m| (m.target_id, m.test_name))
                .collect();
        v.sort();
        v
    }

    /// A Robot marker comment line. Built with `concat!` so this test module
    /// does not itself contain a scannable marker line.
    fn robot_marker(id: &str) -> String {
        format!("{}{id}\n", concat!("# riv", "et: verifies "))
    }

    // rivet: verifies REQ-407
    #[test]
    fn robot_marker_in_settings_is_not_attributed_to_a_setting() {
        let src = format!(
            "*** Settings ***\nLibrary    Collections\n{}Resource    x.resource\n\n\
             *** Test Cases ***\nA Case\n    Log    hi\n",
            robot_marker("REQ-1101")
        );
        let got = robot_names(&src);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, "REQ-1101");
        assert!(got[0].1.contains("s.robot:"), "{got:?}");
    }

    // rivet: verifies REQ-407
    #[test]
    fn robot_marker_in_variables_falls_back_to_file_line() {
        let src = format!(
            "*** Variables ***\n${{X}}    1\n{}${{Y}}    2\n",
            robot_marker("REQ-1102")
        );
        let got = robot_names(&src);
        assert_eq!(got.len(), 1);
        assert!(got[0].1.contains("s.robot:"), "{got:?}");
    }

    // rivet: verifies REQ-407
    #[test]
    fn robot_marker_before_settings_header_does_not_see_a_later_case() {
        // A Settings section sits between two case sections. The marker in
        // it must reach neither `First` (backward) nor `Later` (forward).
        let src = format!(
            "*** Test Cases ***\nFirst\n    Log    x\n\n\
             *** Settings ***\n{}\
             Resource    r.resource\n\n\
             *** Test Cases ***\nLater\n    Log    y\n",
            robot_marker("REQ-1103")
        );
        let got = robot_names(&src);
        assert_eq!(got.len(), 1);
        assert!(got[0].1.contains("s.robot:"), "{got:?}");
    }

    // rivet: verifies REQ-407
    #[test]
    fn robot_marker_before_a_settings_line_in_a_settings_section_is_unnamed() {
        let src = format!(
            "*** Settings ***\n{}Library    Collections\n\n\
             *** Test Cases ***\nLater\n    Log    y\n",
            robot_marker("REQ-1106")
        );
        let got = robot_names(&src);
        assert_eq!(got.len(), 1);
        assert!(got[0].1.contains("s.robot:"), "{got:?}");
    }

    // rivet: verifies REQ-407
    #[test]
    fn robot_backward_scan_stops_at_a_section_header() {
        // `First` is in an earlier section; the marker's own (empty) Keywords
        // section must not borrow it.
        let src = format!(
            "*** Test Cases ***\nFirst\n    Log    x\n\n*** Keywords ***\n{}",
            robot_marker("REQ-1107")
        );
        let got = robot_names(&src);
        assert_eq!(got.len(), 1);
        assert!(got[0].1.contains("s.robot:"), "{got:?}");
    }

    // rivet: verifies REQ-407
    #[test]
    fn robot_section_headers_are_recognised_in_every_spelling() {
        for header in [
            "*** Test Cases ***",
            "*** test cases ***",
            "*** Test Case ***",
            "*** Tasks ***",
            "*** Task ***",
            "*** Keywords ***",
            "*** Keyword ***",
            "* Test Cases",
            "** Keywords **",
        ] {
            let src = format!(
                "{header}\n{}My Name\n    Log    x\n",
                robot_marker("REQ-1104")
            );
            assert_eq!(
                robot_names(&src),
                vec![("REQ-1104".to_string(), "My Name".to_string())],
                "header {header:?}"
            );
        }
        for header in ["*** Settings ***", "*** Variables ***", "*** Comments ***"] {
            let src = format!(
                "{header}\n{}My Name\n    Log    x\n",
                robot_marker("REQ-1105")
            );
            let got = robot_names(&src);
            assert_eq!(got.len(), 1);
            assert!(got[0].1.contains("s.robot:"), "header {header:?}: {got:?}");
        }
    }

    // ── Test: Rust attribute marker ──────────────────────────────────────

    // rivet: verifies REQ-026
    #[test]
    fn rust_attribute_marker_detected() {
        let tmp = TempDir::new().unwrap();
        write_file(
            tmp.path(),
            "tests/bar.rs",
            r#"
#[rivet::verifies("REQ-002")]
fn test_bar() {
    assert!(true);
}
"#,
        );

        let markers = scan_source_files(&[tmp.path().to_path_buf()], &default_patterns());
        assert_eq!(markers.len(), 1);
        assert_eq!(markers[0].target_id, "REQ-002");
        assert_eq!(markers[0].link_type, "verifies");
    }

    // ── Test: Python comment marker ──────────────────────────────────────

    // rivet: verifies REQ-026
    #[test]
    fn python_comment_marker_detected() {
        let tmp = TempDir::new().unwrap();
        write_file(
            tmp.path(),
            "tests/test_foo.py",
            "\
def test_foo():
    # rivet: verifies REQ-003
    assert True
",
        );

        let markers = scan_source_files(&[tmp.path().to_path_buf()], &default_patterns());
        assert_eq!(markers.len(), 1);
        assert_eq!(markers[0].target_id, "REQ-003");
        assert_eq!(markers[0].link_type, "verifies");
        assert_eq!(markers[0].test_name, "test_foo");
    }

    // ── Test: Python decorator marker ────────────────────────────────────

    // rivet: verifies REQ-026
    #[test]
    fn python_decorator_marker_detected() {
        let tmp = TempDir::new().unwrap();
        write_file(
            tmp.path(),
            "tests/test_dec.py",
            r#"
@rivet_verifies("REQ-004")
def test_decorated():
    assert True
"#,
        );

        let markers = scan_source_files(&[tmp.path().to_path_buf()], &default_patterns());
        assert_eq!(markers.len(), 1);
        assert_eq!(markers[0].target_id, "REQ-004");
        assert_eq!(markers[0].link_type, "verifies");
    }

    // ── Test: Multiple markers in one file ───────────────────────────────

    // rivet: verifies REQ-026
    #[test]
    fn multiple_markers_in_one_file() {
        let tmp = TempDir::new().unwrap();
        write_file(
            tmp.path(),
            "tests/multi.rs",
            "\
fn test_a() {
    // rivet: verifies REQ-001
    assert!(true);
}

fn test_b() {
    // rivet: partially-verifies REQ-002
    assert!(true);
}

fn test_c() {
    // rivet: verifies REQ-001
    assert!(true);
}
",
        );

        let markers = scan_source_files(&[tmp.path().to_path_buf()], &default_patterns());
        assert_eq!(markers.len(), 3);
        assert_eq!(markers[0].target_id, "REQ-001");
        assert_eq!(markers[0].test_name, "test_a");
        assert_eq!(markers[1].target_id, "REQ-002");
        assert_eq!(markers[1].link_type, "partially-verifies");
        assert_eq!(markers[1].test_name, "test_b");
        assert_eq!(markers[2].target_id, "REQ-001");
        assert_eq!(markers[2].test_name, "test_c");
    }

    // ── Test: Non-matching lines are ignored ─────────────────────────────

    // rivet: verifies REQ-026
    #[test]
    fn non_matching_lines_ignored() {
        let tmp = TempDir::new().unwrap();
        write_file(
            tmp.path(),
            "src/lib.rs",
            "\
// This is a normal comment
fn main() {
    println!(\"hello\");
    // another comment, not a rivet marker
    let x = 42;
}
",
        );

        let markers = scan_source_files(&[tmp.path().to_path_buf()], &default_patterns());
        assert!(markers.is_empty());
    }

    // ── Test: Marker with non-existent artifact -> broken_refs ───────────

    // rivet: verifies REQ-026
    #[test]
    fn broken_ref_detection() {
        let tmp = TempDir::new().unwrap();
        write_file(
            tmp.path(),
            "tests/broken.rs",
            "\
fn test_broken() {
    // rivet: verifies REQ-999
    assert!(true);
}
",
        );

        let markers = scan_source_files(&[tmp.path().to_path_buf()], &default_patterns());
        assert_eq!(markers.len(), 1);

        let mut store = Store::new();
        store.insert(make_artifact("REQ-001")).unwrap();

        let coverage = compute_test_coverage(&markers, &store, None);
        assert_eq!(coverage.broken_refs.len(), 1);
        assert_eq!(coverage.broken_refs[0].target_id, "REQ-999");
        assert!(coverage.covered.is_empty());
    }

    // ── Test: compute_test_coverage partitions correctly ─────────────────

    // rivet: verifies REQ-026
    #[test]
    fn coverage_partitions_correctly() {
        let tmp = TempDir::new().unwrap();
        write_file(
            tmp.path(),
            "tests/coverage.rs",
            "\
fn test_first() {
    // rivet: verifies REQ-001
    assert!(true);
}

fn test_second() {
    // rivet: verifies REQ-001
    assert!(true);
}

fn test_third() {
    // rivet: verifies REQ-003
    assert!(true);
}
",
        );

        let markers = scan_source_files(&[tmp.path().to_path_buf()], &default_patterns());
        assert_eq!(markers.len(), 3);

        let mut store = Store::new();
        store.insert(make_artifact("REQ-001")).unwrap();
        store.insert(make_artifact("REQ-002")).unwrap();
        store.insert(make_artifact("REQ-003")).unwrap();

        let coverage = compute_test_coverage(&markers, &store, None);

        // REQ-001 has 2 markers, REQ-003 has 1
        assert_eq!(coverage.covered.len(), 2);
        let req001 = coverage.covered.iter().find(|(id, _)| id == "REQ-001");
        assert!(req001.is_some());
        assert_eq!(req001.unwrap().1.len(), 2);

        let req003 = coverage.covered.iter().find(|(id, _)| id == "REQ-003");
        assert!(req003.is_some());
        assert_eq!(req003.unwrap().1.len(), 1);

        // REQ-002 is uncovered
        assert_eq!(coverage.uncovered, vec!["REQ-002"]);

        // No broken refs
        assert!(coverage.broken_refs.is_empty());

        // Total markers = 3 (all valid)
        assert_eq!(coverage.total_markers, 3);
    }

    // ── Test: Empty directory returns empty vec ──────────────────────────

    // rivet: verifies REQ-026
    #[test]
    fn empty_directory_returns_empty() {
        let tmp = TempDir::new().unwrap();
        let markers = scan_source_files(&[tmp.path().to_path_buf()], &default_patterns());
        assert!(markers.is_empty());
    }

    // ── Test: Partially-verifies normalised from underscore ──────────────

    // rivet: verifies REQ-026
    #[test]
    fn partially_verifies_underscore_normalised() {
        let tmp = TempDir::new().unwrap();
        write_file(
            tmp.path(),
            "tests/partial.rs",
            r#"
#[rivet::partially_verifies("REQ-010")]
fn test_partial() {
    assert!(true);
}
"#,
        );

        let markers = scan_source_files(&[tmp.path().to_path_buf()], &default_patterns());
        assert_eq!(markers.len(), 1);
        assert_eq!(markers[0].link_type, "partially-verifies");
        assert_eq!(markers[0].target_id, "REQ-010");
    }

    // ── Test: Generic comment (C/Java) ───────────────────────────────────

    // rivet: verifies REQ-026
    #[test]
    fn generic_comment_c_file() {
        let tmp = TempDir::new().unwrap();
        write_file(
            tmp.path(),
            "tests/test.c",
            "\
void test_safety() {
    // rivet: verifies SYSREQ-005
    assert(1);
}
",
        );

        let markers = scan_source_files(&[tmp.path().to_path_buf()], &default_patterns());
        assert_eq!(markers.len(), 1);
        assert_eq!(markers[0].target_id, "SYSREQ-005");
        assert_eq!(markers[0].link_type, "verifies");
    }

    /// #1294: Starlark files were skipped before any pattern ran, so a Bazel
    /// test target could not carry its evidence.
    ///
    /// rivet: verifies REQ-319
    #[test]
    fn bazel_files_are_scanned_for_markers() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let names = [
            "defs.bzl",
            "BUILD.bazel",
            "MODULE.bazel",
            "BUILD",
            "WORKSPACE",
        ];
        for (i, name) in names.iter().enumerate() {
            let src = format!("# rivet: verifies REQ-{i}\nbuild_test(name = \"t\")\n");
            std::fs::write(tmp.path().join(name), src).unwrap();
        }
        std::fs::write(tmp.path().join("BUILDING"), "# rivet: verifies REQ-9\n").unwrap();
        let found = scan_source_files(&[tmp.path().to_path_buf()], &default_patterns());
        let mut ids: Vec<_> = found.iter().map(|m| m.target_id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["REQ-0", "REQ-1", "REQ-2", "REQ-3", "REQ-4"]);
    }

    /// #870 / REQ-319: `coverage --tests` read `# rivet: verifies REQ-X` from a
    /// Python file but not from a shell script — same comment convention,
    /// different extension. `detect_language` had no entry for `sh`, so the
    /// file was skipped before any pattern ran.
    ///
    /// This costs real evidence: not every falsifiable check is a unit test,
    /// and the ones that are not tend to guard the nastiest failures. The
    /// reporter's two examples are a gate refusing any workflow that writes key
    /// material to disk, and one asserting the installer warns when a different
    /// binary wins the PATH lookup — both with negative controls proving they
    /// can go red, both the sole evidence for their requirement.
    ///
    /// rivet: verifies REQ-319
    #[test]
    fn shell_scripts_are_scanned_for_markers() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let d = tmp.path();
        std::fs::write(
            d.join("a.rs"),
            "// rivet: verifies REQ-RS-001
fn x() {}
",
        )
        .unwrap();
        std::fs::write(
            d.join("b.py"),
            "# rivet: verifies REQ-PY-001
def y(): pass
",
        )
        .unwrap();
        std::fs::write(
            d.join("c.sh"),
            "#!/bin/sh
check_no_key_on_disk() {
  # rivet: verifies REQ-SH-001
  grep -q -- \"--key-out\" \"$1\"
}
",
        )
        .unwrap();
        std::fs::write(
            d.join("d.bash"),
            "# rivet: verifies REQ-BASH-001
",
        )
        .unwrap();

        let found: std::collections::BTreeMap<String, String> =
            scan_source_files(&[d.to_path_buf()], &default_patterns())
                .into_iter()
                .map(|m| (m.target_id, m.test_name))
                .collect();
        for want in ["REQ-RS-001", "REQ-PY-001", "REQ-SH-001", "REQ-BASH-001"] {
            assert!(found.contains_key(want), "{want} not found; got {found:?}");
        }
        // Finding the marker is not enough: it must be attributed to the
        // enclosing shell function. `name() {` carries none of the keywords the
        // generic C/Java/Go-style pattern looks for, so without shell's own
        // pattern this silently degrades to a bare "file:line" name.
        assert_eq!(
            found.get("REQ-SH-001").map(String::as_str),
            Some("check_no_key_on_disk"),
            "shell marker not attributed to its enclosing function; got {found:?}"
        );
    }

    /// A marker placed directly ABOVE a test must name that test, not the one
    /// before it (#892, #787).
    ///
    /// `find_enclosing_function` only ever scanned backwards, so every marker
    /// written in the conventional place — on the line above the `#[test]` it
    /// annotates — was attributed to the PRECEDING function. The requirement
    /// mapping stayed correct, so `verify` still worked; what was wrong is the
    /// evidence line, which named a different test than the one that verifies
    /// the requirement. For a reader auditing the V that is the whole value.
    ///
    /// rivet: verifies REQ-326
    #[test]
    fn marker_above_a_test_names_that_test() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let d = tmp.path();
        std::fs::write(
            d.join("t.rs"),
            "#[test]
fn first_unrelated_test() { assert!(true); }

// rivet: verifies REQ-FWD-001
#[test]
fn the_test_that_actually_verifies_it() { assert!(true); }
",
        )
        .unwrap();
        let found = scan_source_files(&[d.to_path_buf()], &default_patterns());
        let m = found
            .iter()
            .find(|m| m.target_id == "REQ-FWD-001")
            .expect("marker found");
        assert_eq!(
            m.test_name, "the_test_that_actually_verifies_it",
            "marker must name the test BELOW it, not the one above"
        );
    }

    /// Each kind of line allowed to sit between a marker and the item it
    /// annotates gets its own case. One fixture using `#[test]` left every
    /// other disjunct untestable, which the mutation gate found as five
    /// surviving `||`-to-`&&` mutants.
    ///
    /// rivet: verifies REQ-326
    #[test]
    fn every_separator_kind_is_crossed() {
        let cases: &[(&str, &str, &str)] = &[
            (
                "blank line",
                "// rivet: verifies REQ-S-001\n\n#[test]\nfn after_blank() {}\n",
                "after_blank",
            ),
            (
                "// comment",
                "// rivet: verifies REQ-S-002\n// explanatory note\n#[test]\nfn after_slash_comment() {}\n",
                "after_slash_comment",
            ),
            (
                "# attribute",
                "// rivet: verifies REQ-S-003\n#[allow(dead_code)]\n#[test]\nfn after_attribute() {}\n",
                "after_attribute",
            ),
            (
                "@ decorator",
                "// rivet: verifies REQ-S-004\n@decorator\nfn after_decorator() {}\n",
                "after_decorator",
            ),
        ];
        for (what, src, want) in cases {
            let tmp = tempfile::tempdir().expect("temp dir");
            let d = tmp.path();
            std::fs::write(d.join("t.rs"), src).unwrap();
            let found = scan_source_files(&[d.to_path_buf()], &default_patterns());
            let m = found.first().unwrap_or_else(|| panic!("{what}: no marker"));
            assert_eq!(&m.test_name.as_str(), want, "{what}: wrong attribution");
        }

        // And a line that is NOT a separator must stop the walk, so the
        // backward scan wins. Without this the cases above would pass with an
        // unbounded walk.
        let tmp = tempfile::tempdir().expect("temp dir");
        let d = tmp.path();
        std::fs::write(
            d.join("t.rs"),
            "#[test]\nfn enclosing() {\n    // rivet: verifies REQ-S-005\n    let x = 1;\n}\n#[test]\nfn later() {}\n",
        )
        .unwrap();
        let found = scan_source_files(&[d.to_path_buf()], &default_patterns());
        assert_eq!(
            found.first().map(|m| m.test_name.as_str()),
            Some("enclosing"),
            "real code must stop the forward walk"
        );
    }

    /// A marker INSIDE a function body still names its enclosing function.
    ///
    /// This is what stops the fix from being "just look forward": scanning
    /// forward unconditionally would attribute a marker inside `foo` to
    /// whatever `fn` comes next. The forward walk may only cross attributes,
    /// comments and blank lines.
    ///
    /// rivet: verifies REQ-326
    #[test]
    fn marker_inside_a_body_still_names_its_enclosing_fn() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let d = tmp.path();
        std::fs::write(
            d.join("t.rs"),
            "#[test]
fn the_enclosing_test() {
    // rivet: verifies REQ-IN-001
    assert!(true);
}

#[test]
fn a_later_test() { assert!(true); }
",
        )
        .unwrap();
        let found = scan_source_files(&[d.to_path_buf()], &default_patterns());
        let m = found
            .iter()
            .find(|m| m.target_id == "REQ-IN-001")
            .expect("marker found");
        assert_eq!(
            m.test_name, "the_enclosing_test",
            "a marker inside a body must not be attributed to the NEXT fn"
        );
    }

    /// A shell gate often has no extension at all — `tools/no-key-on-disk`
    /// rather than `.sh`. Fall back to the shebang so those are not silently
    /// skipped, and only for extensionless files so a tree full of images does
    /// not get read looking for one.
    ///
    /// rivet: verifies REQ-319
    #[test]
    fn extensionless_scripts_are_detected_by_shebang() {
        let tmp = tempfile::tempdir().expect("temp dir");
        let d = tmp.path();
        std::fs::write(
            d.join("no-key-on-disk"),
            "#!/usr/bin/env bash
# rivet: verifies REQ-GATE-001
",
        )
        .unwrap();
        // Every accepted spelling gets its own file: one `bash` fixture leaves
        // the zsh/ksh and word-boundary `sh` branches unexercised.
        std::fs::write(
            d.join("posix-gate"),
            "#!/bin/sh
# rivet: verifies REQ-GATE-SH-001
",
        )
        .unwrap();
        std::fs::write(
            d.join("zsh-gate"),
            "#!/bin/zsh
# rivet: verifies REQ-GATE-ZSH-001
",
        )
        .unwrap();
        // No shebang, no extension: must NOT be treated as a script.
        std::fs::write(
            d.join("NOTES"),
            "# rivet: verifies REQ-NOTES-001
",
        )
        .unwrap();
        // A shebang we do not claim: `#` is not a comment in JS at all, so a
        // marker here is not a marker. This is what makes the `sh` test a word
        // match rather than "some token is not sh".
        std::fs::write(
            d.join("js-tool"),
            "#!/usr/bin/env node
# rivet: verifies REQ-NODE-001
",
        )
        .unwrap();

        let found: std::collections::BTreeSet<String> =
            scan_source_files(&[d.to_path_buf()], &default_patterns())
                .into_iter()
                .map(|m| m.target_id)
                .collect();
        for want in ["REQ-GATE-001", "REQ-GATE-SH-001", "REQ-GATE-ZSH-001"] {
            assert!(
                found.contains(want),
                "shebang script missed {want}; got {found:?}"
            );
        }
        assert!(
            !found.contains("REQ-NOTES-001"),
            "a plain text file must not be scanned as a script; got {found:?}"
        );
        assert!(
            !found.contains("REQ-NODE-001"),
            "a non-shell shebang must not be scanned as shell; got {found:?}"
        );
    }
    /// Robot Framework suites use `#` comments; `.robot` and `.resource`
    /// were skipped before any pattern ran (#1105). Test cases are
    /// non-indented lines, so the marker names the case, not a function.
    // rivet: verifies REQ-407
    #[test]
    fn markers_are_found_in_robot_framework_files() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(
            dir.path().join("suite.robot"),
            "*** Settings ***\nLibrary    Collections\n\n*** Test Cases ***\n\
             # rivet: verifies REQ-901\nLogin Works\n    Log    hi\n\n\
             Logout Works\n    # rivet: partially-verifies REQ-902, REQ-903\n    Log    bye\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("common.resource"),
            "*** Keywords ***\n# rivet: verifies REQ-904\nOpen App\n    Log    x\n",
        )
        .unwrap();

        let markers = scan_source_files(&[dir.path().to_path_buf()], &default_patterns());
        let got: std::collections::BTreeSet<(String, String, String)> = markers
            .iter()
            .map(|m| {
                (
                    m.target_id.clone(),
                    m.test_name.clone(),
                    m.link_type.clone(),
                )
            })
            .collect();
        let want: std::collections::BTreeSet<(String, String, String)> = [
            ("REQ-901", "Login Works", "verifies"),
            ("REQ-902", "Logout Works", "partially-verifies"),
            ("REQ-903", "Logout Works", "partially-verifies"),
            ("REQ-904", "Open App", "verifies"),
        ]
        .iter()
        .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
        .collect();
        assert_eq!(got, want);
    }

    /// A CI gate is evidence, and CI gates live in YAML and TOML.
    ///
    /// `detect_language` had no entry for them, so `scan_file` returned before
    /// any pattern ran — exactly the shape #870/REQ-319 fixed for shell, whose
    /// own comment records that a shell gate "could never be evidence for a
    /// requirement". REQ-343 (the liveness probe's runs-on) and REQ-347 (the
    /// cargo-deny advisories check) are both CI-config changes with no test to
    /// carry a marker, so neither could reach `verified` without this.
    // rivet: verifies REQ-352
    #[test]
    fn markers_are_found_in_yaml_and_toml_config() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(
            dir.path().join("ci.yml"),
            "jobs:\n  deny:\n    name: Cargo Deny\n    steps:\n      \
             # rivet: verifies REQ-347\n      - run: cargo deny check advisories\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("deny.toml"),
            "[advisories]\n# rivet: verifies REQ-347\nignore = []\n",
        )
        .unwrap();

        let markers = scan_source_files(&[dir.path().to_path_buf()], &default_patterns());
        let found: Vec<&str> = markers.iter().map(|m| m.target_id.as_str()).collect();
        assert_eq!(
            markers.len(),
            2,
            "both the YAML and the TOML marker must be found; got {found:?}"
        );
        assert!(
            markers.iter().all(|m| m.target_id == "REQ-347"),
            "target id must parse from config comments; got {found:?}"
        );
        assert!(
            markers.iter().all(|m| m.link_type == "verifies"),
            "link type must parse; got {:?}",
            markers.iter().map(|m| &m.link_type).collect::<Vec<_>>()
        );
    }

    /// Config files have no enclosing function, so the marker falls back to
    /// `file:line`. That fallback is deliberate: a YAML document has many
    /// `name:` keys and guessing which one encloses a marker is how REQ-326's
    /// misattribution bug happened. An unambiguous `ci.yml:5` beats a plausible
    /// wrong job name.
    // rivet: verifies REQ-352
    #[test]
    fn config_markers_fall_back_to_file_and_line_not_a_guessed_name() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(
            dir.path().join("wf.yaml"),
            "jobs:\n  a:\n    steps:\n      - run: |\n          function helper() {\n\
             \x20           echo hi\n          }\n          helper\n      \
             # rivet: verifies REQ-352\n      - run: cargo test\n",
        )
        .unwrap();
        let markers = scan_source_files(&[dir.path().to_path_buf()], &default_patterns());
        assert_eq!(markers.len(), 1, "one marker expected");
        // Without the config early-return the catch-all regex matches
        // `function helper(` four lines above and attributes the marker to a
        // shell helper that has nothing to do with it.
        assert_ne!(
            markers[0].test_name, "helper",
            "marker must NOT be attributed to a shell function inside a run: block"
        );
        assert_eq!(
            markers[0].test_name, "wf.yaml:9",
            "must be file:line, not a guessed enclosing name"
        );
    }

    /// `.github/` is a real source directory, and skipping every dot-dir hid it.
    ///
    /// Config-language support alone was not enough: `scan_directory` skips any
    /// name starting with `.`, so a marker in `.github/workflows/ci.yml` was
    /// never reached. Found by placing real markers and watching
    /// `coverage --tests` still report "No test markers found".
    // rivet: verifies REQ-352
    #[test]
    fn markers_are_found_under_dot_github() {
        let dir = tempfile::tempdir().expect("temp dir");
        let wf = dir.path().join(".github").join("workflows");
        std::fs::create_dir_all(&wf).unwrap();
        std::fs::write(
            wf.join("ci.yml"),
            "jobs:\n  gate:\n    # rivet: verifies REQ-352\n    runs-on: ubuntu-latest\n",
        )
        .unwrap();
        // `.git` must STAY skipped — it is not source and is enormous.
        let git = dir.path().join(".git");
        std::fs::create_dir_all(&git).unwrap();
        std::fs::write(git.join("config.yml"), "# rivet: verifies REQ-999\n").unwrap();

        let markers = scan_source_files(&[dir.path().to_path_buf()], &default_patterns());
        let ids: Vec<&str> = markers.iter().map(|m| m.target_id.as_str()).collect();
        assert!(
            ids.contains(&"REQ-352"),
            "a marker under .github/workflows must be found; got {ids:?}"
        );
        assert!(
            !ids.contains(&"REQ-999"),
            ".git must remain skipped — it is not source; got {ids:?}"
        );
    }
    /// `target/` and `node_modules/` must stay skipped.
    ///
    /// REQ-352 turned the dot-dir skip into `skip_dot || name == "target" ||
    /// name == "node_modules"`, and the PR-diff mutation gate showed a mutant
    /// surviving at that `||`: the `.github` and `.git` tests cover the dot
    /// branch, and nothing exercised the other two. Scanning `target/` would
    /// walk build artefacts and could surface markers from vendored source.
    // rivet: verifies REQ-352
    #[test]
    fn build_and_dependency_dirs_stay_skipped() {
        let dir = tempfile::tempdir().expect("temp dir");
        for skipped in ["target", "node_modules"] {
            let d = dir.path().join(skipped);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(
                d.join("x.rs"),
                "// rivet: verifies REQ-SKIPPED\nfn f() {}\n",
            )
            .unwrap();
        }
        // A real source file, so the scan is demonstrably working — without
        // this the assertions below would pass on a scanner that found nothing.
        std::fs::write(
            dir.path().join("real.rs"),
            "// rivet: verifies REQ-REAL\nfn f() {}\n",
        )
        .unwrap();

        let markers = scan_source_files(&[dir.path().to_path_buf()], &default_patterns());
        let ids: Vec<&str> = markers.iter().map(|m| m.target_id.as_str()).collect();
        assert!(
            ids.contains(&"REQ-REAL"),
            "the scan must find the real source file, or this test proves nothing; got {ids:?}"
        );
        assert!(
            !ids.contains(&"REQ-SKIPPED"),
            "target/ and node_modules/ must stay skipped; got {ids:?}"
        );
    }

    /// #992: Lean proof files are evidence, and the scanner previously had no
    /// `.lean` entry — so a `-- rivet: verifies VER-036` at the top of an
    /// `AxiomCheck.lean` was silently skipped and the axiom-cleanliness gate
    /// could never be evidence for a verification artifact. Identical shape to
    /// the shell gap (REQ-319) and the yaml/toml gap (REQ-352): the pattern
    /// itself was never the obstacle; `detect_language` returned `None` and
    /// `scan_file` bailed before any pattern ran. Both Lean comment forms are
    /// exercised (line `--` and single-line block `/- -/`) so the mutation
    /// gate can distinguish the two `MarkerPattern` entries.
    #[test]
    fn lean_proof_files_are_scanned_for_markers() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(
            dir.path().join("AxiomCheck.lean"),
            "-- rivet: verifies VER-036\nimport Lean\nopen Lean\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("Block.lean"),
            "/- rivet: verifies VER-BLOCK -/\ntheorem trivial_true : True := ⟨⟩\n",
        )
        .unwrap();

        let markers = scan_source_files(&[dir.path().to_path_buf()], &default_patterns());
        let ids: Vec<&str> = markers.iter().map(|m| m.target_id.as_str()).collect();
        assert!(
            ids.contains(&"VER-036"),
            "Lean line-comment marker must be found; got {ids:?}"
        );
        assert!(
            ids.contains(&"VER-BLOCK"),
            "Lean single-line block-comment marker must be found; got {ids:?}"
        );
        assert!(
            markers.iter().all(|m| m.link_type == "verifies"),
            "link type must parse from Lean comments; got {:?}",
            markers.iter().map(|m| &m.link_type).collect::<Vec<_>>()
        );
    }

    /// #992 (Rocq/Coq half): `.v` files use `(* ... *)`, which no existing
    /// language pattern matches — "generic" is `//` and "config" is `#`. Own
    /// language rather than an alias.
    #[test]
    fn rocq_proof_files_are_scanned_for_markers() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(
            dir.path().join("Soundness.v"),
            "(* rivet: verifies VER-ROCQ-001 *)\nTheorem trivial : True. Proof. exact I. Qed.\n",
        )
        .unwrap();

        let markers = scan_source_files(&[dir.path().to_path_buf()], &default_patterns());
        assert_eq!(
            markers.len(),
            1,
            "one Rocq marker expected; got {}",
            markers.len()
        );
        assert_eq!(markers[0].target_id, "VER-ROCQ-001");
        assert_eq!(markers[0].link_type, "verifies");
    }

    /// Proof-language markers must fall back to `file:line`, not to a guessed
    /// theorem or definition name. The catch-all enclosing-function regex
    /// `(?:pub\s+)?(?:fn|func|function|def|void|int|bool|auto)\s+(\w+)\s*\(`
    /// happens to match `def foo (` — a legitimate Lean shape — and attributing
    /// a marker to that def is exactly the misattribution shape REQ-326
    /// documents. An unambiguous `AxiomCheck.lean:2` beats a plausible wrong
    /// name.
    ///
    /// The Lean fixture places `def my_theorem_name (h : True) : True := h` on
    /// the line ABOVE the marker so the backward scan in
    /// `find_enclosing_function` would reach it if the `language == "lean" ||
    /// language == "rocq"` guard were removed. The parenthesised parameter
    /// list is load-bearing: without `(`, the catch-all cannot match and the
    /// guard is untested. An earlier draft of this test used
    /// `def my_theorem_name : True := ⟨⟩` (no parens), which trips the same
    /// vacuous-negative-control shape REQ-352 warns about — the PR-diff
    /// mutation gate reported a surviving `|| -> &&` at 279:51.
    ///
    /// Rocq is a positive control rather than a mutation-gate killer: its
    /// keywords (`Definition`, `Theorem`, `Lemma`, `Fixpoint`) share no prefix
    /// with the catch-all's alternation (`fn|func|function|def|void|int|bool|
    /// auto`), so removing the `"rocq"` guard does not change attribution for
    /// natural Rocq syntax. The Lean half is what kills the mutant.
    #[test]
    fn proof_markers_fall_back_to_file_and_line() {
        let dir = tempfile::tempdir().expect("temp dir");
        std::fs::write(
            dir.path().join("AxiomCheck.lean"),
            "def my_theorem_name (h : True) : True := h\n\
             -- rivet: verifies VER-ATTR-001\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("Soundness.v"),
            "Definition my_defn (n : nat) : nat := n.\n\
             (* rivet: verifies VER-ATTR-002 *)\n",
        )
        .unwrap();

        let markers = scan_source_files(&[dir.path().to_path_buf()], &default_patterns());
        assert_eq!(
            markers.len(),
            2,
            "one marker per proof file expected; got {markers:?}"
        );
        for m in &markers {
            assert!(
                m.test_name.contains(':'),
                "proof marker must be file:line, not a guessed name; got {}",
                m.test_name
            );
        }
        // Load-bearing: the Lean marker sits below a `def my_theorem_name (`,
        // which the generic catch-all regex would capture if the guard were
        // removed. Asserting the name is NOT `my_theorem_name` is what kills
        // the `|| -> &&` mutant at line 279 — without this specific
        // negative-control assertion, removing the `"lean"`/`"rocq"` guard
        // changed nothing and the test stayed green on a scanner that had
        // silently regressed.
        let lean = markers
            .iter()
            .find(|m| m.target_id == "VER-ATTR-001")
            .expect("VER-ATTR-001 must be found");
        assert_ne!(
            lean.test_name, "my_theorem_name",
            "the lean guard must be effective — a `def foo (` above the marker \
             must NOT be latched onto by the catch-all; got test_name={}",
            lean.test_name
        );
    }
}
