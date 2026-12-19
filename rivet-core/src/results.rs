//! Test run results model and loader.
//!
//! Results are stored as YAML files, each representing a single test run
//! with per-artifact pass/fail/skip results.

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

use serde::{Deserialize, Serialize};

/// Outcome of a single test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TestStatus {
    Pass,
    Fail,
    Skip,
    Error,
    Blocked,
}

impl TestStatus {
    pub fn is_pass(&self) -> bool {
        matches!(self, Self::Pass)
    }
    pub fn is_fail(&self) -> bool {
        matches!(self, Self::Fail | Self::Error)
    }
}

/// The result a run records for an artifact. A run can record one artifact
/// more than once (two JUnit testcases of one class); a failure among them
/// outweighs a pass, so the first failing entry is the run's result, and
/// otherwise its first entry.
fn result_in<'a>(run: &'a TestRun, artifact_id: &str) -> Option<&'a TestResult> {
    let mine = || run.results.iter().filter(|r| r.artifact == artifact_id);
    mine()
        .find(|r| r.status.is_fail())
        .or_else(|| mine().next())
}

impl std::fmt::Display for TestStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pass => write!(f, "pass"),
            Self::Fail => write!(f, "fail"),
            Self::Skip => write!(f, "skip"),
            Self::Error => write!(f, "error"),
            Self::Blocked => write!(f, "blocked"),
        }
    }
}

/// A link from a test result to where the work/tracking lives — a PR, a CI
/// artifact, or a remote issue (REQ-248, #548). Lets a failing (or any) result
/// point at the tracking tool instead of being a dead end.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ResultLink {
    /// The link target (a PR / issue / artifact URL).
    pub url: String,
    /// Optional human label (e.g. "issue #42", "flaky-tracker"). Falls back to
    /// the URL when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// A single test result for one artifact in a run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestResult {
    /// The artifact ID this result is for (e.g., "UVER-1").
    pub artifact: String,
    pub status: TestStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Links to external tracking (PR artifacts, remote issues) — REQ-248.
    /// Parsed from the result file; empty for results that declare none, so
    /// existing result files round-trip unchanged.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<ResultLink>,
}

/// Metadata for a test run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunMetadata {
    pub id: String,
    pub timestamp: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
}

/// YAML file structure for a test run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestRunFile {
    pub run: RunMetadata,
    pub results: Vec<TestResult>,
}

/// A loaded test run.
#[derive(Debug, Clone)]
pub struct TestRun {
    pub run: RunMetadata,
    pub results: Vec<TestResult>,
    pub source_file: Option<PathBuf>,
}

/// Aggregate statistics for a result set.
#[derive(Debug, Clone, Default)]
pub struct ResultSummary {
    pub total_runs: usize,
    pub total_results: usize,
    pub pass_count: usize,
    pub fail_count: usize,
    pub skip_count: usize,
    pub error_count: usize,
    pub blocked_count: usize,
}

impl ResultSummary {
    pub fn pass_rate(&self) -> f64 {
        if self.total_results == 0 {
            return 0.0;
        }
        (self.pass_count as f64 / self.total_results as f64) * 100.0
    }
}

/// The instant an RFC 3339 run timestamp names, as epoch seconds and
/// nanoseconds: `YYYY-MM-DDTHH:MM:SS`, optional fractional seconds, then
/// `Z` or a `+HH:MM` / `-HH:MM` offset. No zone at all (JUnit's form)
/// and a bare date (`YYYY-MM-DD`, midnight) read as UTC; a space may stand
/// for the `T`. `None` when it does not parse.
///
/// Runs are ordered by this, not by their text: `14:00:00+05:00` is
/// 09:00Z, earlier than `11:00:00Z` though it sorts after it as text, so
/// a text order let an older pass hide a newer failure.
pub(crate) fn run_instant(ts: &str) -> Option<(i64, u32)> {
    let ts = ts.trim();
    // RFC 3339 allows a space between date and time.
    let spaced;
    let ts = if ts.as_bytes().get(10) == Some(&b' ') {
        spaced = format!("{}T{}", &ts[..10], &ts[11..]);
        spaced.as_str()
    } else {
        ts
    };
    if !ts.contains('T') {
        let secs = crate::cited_source::parse_iso8601_utc(&format!("{ts}T00:00:00Z"))?;
        return Some((secs, 0));
    }
    let (body, offset) = match ts.strip_suffix(['Z', 'z']) {
        Some(body) => (body, 0),
        None => {
            let zone = ts
                .len()
                .checked_sub(6)
                .and_then(|k| Some((ts.get(..k)?, ts.get(k..)?)))
                .filter(|(_, off)| off.starts_with(['+', '-']));
            match zone {
                // No zone designator: JUnit's `timestamp` attribute has
                // none, and the importer passes it through. Read as UTC,
                // so a zone-less run is never ranked below every dated one.
                None => (ts, 0),
                Some((body, off)) => {
                    let sign = if off.starts_with('+') { 1 } else { -1 };
                    let (h, m) = off[1..].split_once(':')?;
                    if h.len() != 2
                        || m.len() != 2
                        || !h.bytes().chain(m.bytes()).all(|c| c.is_ascii_digit())
                    {
                        return None;
                    }
                    let (h, m): (i64, i64) = (h.parse().ok()?, m.parse().ok()?);
                    if h > 23 || m > 59 {
                        return None;
                    }
                    (body, sign * (h * 3600 + m * 60))
                }
            }
        }
    };
    let (whole, frac) = match body.split_once('.') {
        Some((whole, frac)) => {
            if frac.is_empty() || !frac.bytes().all(|c| c.is_ascii_digit()) {
                return None;
            }
            (whole, frac)
        }
        None => (body, ""),
    };
    let nanos = frac
        .bytes()
        .chain(std::iter::repeat(b'0'))
        .take(9)
        .fold(0u32, |n, c| n * 10 + u32::from(c - b'0'));
    let secs = crate::cited_source::parse_iso8601_utc(&format!("{whole}Z"))?;
    Some((secs - offset, nanos))
}

/// Order two run timestamps newest first: by the instant each names, a
/// timestamp that does not parse counting as older than any that does,
/// and the text breaking ties.
pub(crate) fn newest_first(a: &str, b: &str) -> std::cmp::Ordering {
    (run_instant(b), b).cmp(&(run_instant(a), a))
}

/// In-memory collection of test runs.
#[derive(Debug, Default)]
pub struct ResultStore {
    runs: Vec<TestRun>,
}

impl ResultStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, run: TestRun) {
        self.runs.push(run);
        // Keep sorted newest first, by the instant each timestamp names.
        self.runs
            .sort_by(|a, b| newest_first(&a.run.timestamp, &b.run.timestamp));
    }

    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    pub fn len(&self) -> usize {
        self.runs.len()
    }

    /// All runs, sorted newest first.
    pub fn runs(&self) -> &[TestRun] {
        &self.runs
    }

    /// Get a specific run by ID.
    pub fn get_run(&self, run_id: &str) -> Option<&TestRun> {
        self.runs.iter().find(|r| r.run.id == run_id)
    }

    /// Latest result for a given artifact ID across all runs.
    /// Returns the run metadata and the test result.
    pub fn latest_for(&self, artifact_id: &str) -> Option<(&RunMetadata, &TestResult)> {
        // runs are sorted newest first, so first match is latest
        for run in &self.runs {
            if let Some(result) = result_in(run, artifact_id) {
                return Some((&run.run, result));
            }
        }
        None
    }

    /// The latest result for an artifact in each environment it ran in,
    /// newest first. A run with no `environment` counts as one more
    /// environment, so results files that never name one read as before.
    ///
    /// [`latest_for`](Self::latest_for) keeps one result across every run, so
    /// a pass on `macos-arm64` at 11:00 replaced a failure on `rpi5` at 10:00
    /// and the failure vanished from the evidence (#1241).
    pub fn latest_per_environment(&self, artifact_id: &str) -> Vec<(&RunMetadata, &TestResult)> {
        let mut seen: Vec<Option<&str>> = Vec::new();
        let mut out = Vec::new();
        for (meta, result) in self.history_for(artifact_id) {
            let env = meta.environment.as_deref();
            if !seen.contains(&env) {
                seen.push(env);
                out.push((meta, result));
            }
        }
        out
    }

    /// One status for an artifact across environments: the newest failing
    /// latest-per-environment result if there is one, else the newest result.
    /// A view that shows a single status per artifact must not show a pass
    /// that only one environment earned (#1241).
    pub fn status_across_environments(&self, artifact_id: &str) -> Option<TestStatus> {
        let latest = self.latest_per_environment(artifact_id);
        latest
            .iter()
            .find(|(_, r)| r.status.is_fail())
            .or_else(|| latest.first())
            .map(|(_, r)| r.status.clone())
    }

    /// All results for a specific artifact across all runs (newest first).
    pub fn history_for(&self, artifact_id: &str) -> Vec<(&RunMetadata, &TestResult)> {
        self.runs
            .iter()
            .filter_map(|run| result_in(run, artifact_id).map(|result| (&run.run, result)))
            .collect()
    }

    /// Aggregate summary across all runs.
    pub fn summary(&self) -> ResultSummary {
        let mut s = ResultSummary {
            total_runs: self.runs.len(),
            ..Default::default()
        };
        // Count from the latest run only for overall stats
        if let Some(latest) = self.runs.first() {
            for r in &latest.results {
                s.total_results += 1;
                match r.status {
                    TestStatus::Pass => s.pass_count += 1,
                    TestStatus::Fail => s.fail_count += 1,
                    TestStatus::Skip => s.skip_count += 1,
                    TestStatus::Error => s.error_count += 1,
                    TestStatus::Blocked => s.blocked_count += 1,
                }
            }
        }
        s
    }
}

/// Load all test run YAML files from a directory.
pub fn load_results(dir: &Path) -> Result<Vec<TestRun>, crate::error::Error> {
    let mut runs = Vec::new();

    if !dir.exists() {
        return Ok(runs);
    }

    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| crate::error::Error::Results(format!("{}: {e}", dir.display())))?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let p = e.path();
            matches!(p.extension().and_then(|x| x.to_str()), Some("yaml" | "yml"))
        })
        .collect();
    entries.sort_by_key(|e| e.path());

    for entry in entries {
        let path = entry.path();
        let content = std::fs::read_to_string(&path)
            .map_err(|e| crate::error::Error::Results(format!("{}: {e}", path.display())))?;
        let file: TestRunFile = rivet_yaml::from_str(&content)
            .map_err(|e| crate::error::Error::Results(format!("{}: {e}", path.display())))?;
        runs.push(TestRun {
            run: file.run,
            results: file.results,
            source_file: Some(path),
        });
    }

    Ok(runs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_run(id: &str, timestamp: &str, results: Vec<TestResult>) -> TestRun {
        TestRun {
            run: RunMetadata {
                id: id.to_string(),
                timestamp: timestamp.to_string(),
                source: None,
                environment: None,
                commit: None,
            },
            results,
            source_file: None,
        }
    }

    fn make_result(artifact: &str, status: TestStatus) -> TestResult {
        TestResult {
            artifact: artifact.to_string(),
            status,
            duration: None,
            message: None,
            links: Vec::new(),
        }
    }

    /// v0.44.0 review: a pass at 14:00+05:00 (09:00Z) and a later failure
    /// at 11:00Z. Ordered as text the pass sorted newest and hid the
    /// failure, so the release gate read cuttable.
    // rivet: verifies REQ-009
    // rivet: verifies REQ-435
    #[test]
    fn latest_result_is_the_newest_instant_not_the_largest_text() {
        let pass = || {
            make_run(
                "p",
                "2026-12-01T14:00:00+05:00",
                vec![make_result("REQ-1", TestStatus::Pass)],
            )
        };
        let fail = || {
            make_run(
                "f",
                "2026-12-01T11:00:00Z",
                vec![make_result("REQ-1", TestStatus::Fail)],
            )
        };
        for runs in [[pass(), fail()], [fail(), pass()]] {
            let mut store = ResultStore::new();
            for r in runs {
                store.insert(r);
            }
            assert_eq!(
                store.latest_for("REQ-1").unwrap().1.status,
                TestStatus::Fail
            );
            assert_eq!(store.runs()[0].run.id, "f");
        }
        // The reverse arrangement: an old failure with an offset, a newer pass.
        let mut store = ResultStore::new();
        store.insert(make_run(
            "f",
            "2026-12-01T14:00:00+05:00",
            vec![make_result("REQ-1", TestStatus::Fail)],
        ));
        store.insert(make_run(
            "p",
            "2026-12-01T11:00:00Z",
            vec![make_result("REQ-1", TestStatus::Pass)],
        ));
        assert_eq!(
            store.latest_for("REQ-1").unwrap().1.status,
            TestStatus::Pass
        );
    }

    /// A JUnit run carries a zone-less timestamp. A newer zone-less
    /// failure must not rank below an older pass that names its zone.
    // rivet: verifies REQ-009
    #[test]
    fn a_newer_zone_less_failure_is_latest() {
        let mut store = ResultStore::new();
        store.insert(make_run(
            "old",
            "2026-12-01T09:00:00Z",
            vec![make_result("REQ-1", TestStatus::Pass)],
        ));
        store.insert(make_run(
            "new",
            "2026-12-01T10:00:00",
            vec![make_result("REQ-1", TestStatus::Fail)],
        ));
        assert_eq!(
            store.latest_for("REQ-1").unwrap().1.status,
            TestStatus::Fail
        );
    }

    // rivet: verifies REQ-009
    #[test]
    fn run_instant_reads_offsets_fractions_and_dates() {
        let z = run_instant("2026-12-01T09:00:00Z").unwrap();
        assert_eq!(run_instant("2026-12-01T14:00:00+05:00"), Some(z));
        assert_eq!(run_instant("2026-12-01T04:00:00-05:00"), Some(z));
        assert_eq!(run_instant(" 2026-12-01T09:00:00z "), Some(z));
        assert_eq!(run_instant("2026-12-02T08:59:00+23:59"), Some(z));
        assert_eq!(
            run_instant("2026-12-01T09:00:00.5Z"),
            Some((z.0, 500_000_000))
        );
        assert_eq!(
            run_instant("2026-12-01T09:00:00.123456789123Z"),
            Some((z.0, 123_456_789))
        );
        assert_eq!(run_instant("2026-12-01"), Some((z.0 - 9 * 3600, 0)));
        // No zone (JUnit's `timestamp`) reads as UTC; a space may stand for T.
        assert_eq!(run_instant("2026-12-01T09:00:00"), Some(z));
        assert_eq!(run_instant("2026-12-01 09:00:00Z"), Some(z));
        assert_eq!(
            run_instant("2026-12-01T09:00:00.25"),
            Some((z.0, 250_000_000))
        );
        for bad in [
            "2026-12-01T09:00:00+5:00",
            "2026-12-01T09:00:00+05:0x",
            "2026-12-01T09:00:00+05:60",
            "2026-12-01T09:00:00+24:00",
            "2026-12-01T09:00:00*05:00",
            "2026-12-01T09:00:00.Z",
            "2026-12-01T09:00:00.5aZ",
            "2026-13-01T09:00:00Z",
            "yesterday",
        ] {
            assert_eq!(run_instant(bad), None, "{bad}");
        }
    }

    // rivet: verifies REQ-009
    #[test]
    fn newest_first_puts_unparseable_last_and_breaks_ties_by_text() {
        use std::cmp::Ordering::{Greater, Less};
        // Newest first: a newer instant sorts before an older one.
        assert_eq!(
            newest_first("2026-12-01T11:00:00Z", "2026-12-01T14:00:00+05:00"),
            Less
        );
        assert_eq!(
            newest_first("2026-12-01T00:00:00Z", "2026-12-01T00:00:00.5Z"),
            Greater
        );
        // Anything that parses is newer than anything that does not.
        assert_eq!(newest_first("1970-01-01T00:00:00Z", "zzz"), Less);
        // Equal instants (or none) fall back to the text, newest first.
        assert_eq!(newest_first("b", "a"), Less);
        assert_eq!(
            newest_first("2026-12-01T09:00:00Z", "2026-12-01T14:00:00+05:00"),
            Greater
        );
    }

    // REQ-248 (#548): a test result carries links to external tracking (PR
    // artifacts, remote issues), parsed from the result file. An absent `links`
    // key round-trips as empty, and a present one deserializes with labels.
    // rivet: verifies REQ-248
    #[test]
    fn result_links_round_trip_from_result_file() {
        let json = r#"{
            "run": { "id": "r1", "timestamp": "2026-07-08T00:00:00Z" },
            "results": [
                { "artifact": "REQ-1", "status": "fail",
                  "links": [
                    { "url": "https://github.com/o/r/issues/42", "label": "issue #42" },
                    { "url": "https://github.com/o/r/pull/7" }
                  ] },
                { "artifact": "REQ-2", "status": "pass" }
            ]
        }"#;
        let file: TestRunFile = serde_json::from_str(json).expect("parse result file");
        // First result: two links, second with a URL-only (label absent).
        assert_eq!(file.results[0].links.len(), 2);
        assert_eq!(file.results[0].links[0].label.as_deref(), Some("issue #42"));
        assert_eq!(file.results[0].links[1].label, None);
        assert_eq!(
            file.results[0].links[1].url,
            "https://github.com/o/r/pull/7"
        );
        // Second result: no `links` key → empty, and it does not serialize back.
        assert!(file.results[1].links.is_empty());
        let reserialized = serde_json::to_string(&file.results[1]).unwrap();
        assert!(
            !reserialized.contains("links"),
            "empty links must be skipped on serialize: {reserialized}"
        );
    }

    // rivet: verifies REQ-009
    #[test]
    fn test_status_display() {
        assert_eq!(TestStatus::Pass.to_string(), "pass");
        assert_eq!(TestStatus::Fail.to_string(), "fail");
        assert_eq!(TestStatus::Skip.to_string(), "skip");
        assert_eq!(TestStatus::Error.to_string(), "error");
        assert_eq!(TestStatus::Blocked.to_string(), "blocked");
    }

    // rivet: verifies REQ-009
    #[test]
    fn test_status_is_pass_fail() {
        assert!(TestStatus::Pass.is_pass());
        assert!(!TestStatus::Fail.is_pass());
        assert!(!TestStatus::Skip.is_pass());
        assert!(!TestStatus::Error.is_pass());
        assert!(!TestStatus::Blocked.is_pass());

        assert!(TestStatus::Fail.is_fail());
        assert!(TestStatus::Error.is_fail());
        assert!(!TestStatus::Pass.is_fail());
        assert!(!TestStatus::Skip.is_fail());
        assert!(!TestStatus::Blocked.is_fail());
    }

    // rivet: verifies REQ-009
    #[test]
    fn test_result_store_insert_and_sort() {
        let mut store = ResultStore::new();
        assert!(store.is_empty());

        let run_old = make_run(
            "run-1",
            "2026-03-01T00:00:00Z",
            vec![make_result("A-1", TestStatus::Pass)],
        );
        let run_new = make_run(
            "run-2",
            "2026-03-05T00:00:00Z",
            vec![make_result("A-1", TestStatus::Fail)],
        );

        // Insert older first, then newer
        store.insert(run_old);
        store.insert(run_new);

        assert_eq!(store.len(), 2);
        // Newest first
        assert_eq!(store.runs()[0].run.id, "run-2");
        assert_eq!(store.runs()[1].run.id, "run-1");
    }

    // rivet: verifies REQ-009
    fn env_run(id: &str, ts: &str, env: Option<&str>, status: TestStatus) -> TestRun {
        TestRun {
            run: RunMetadata {
                id: id.into(),
                timestamp: ts.into(),
                source: None,
                environment: env.map(String::from),
                commit: None,
            },
            results: vec![TestResult {
                artifact: "A-1".into(),
                status,
                duration: None,
                message: None,
                links: Vec::new(),
            }],
            source_file: None,
        }
    }

    // rivet: verifies REQ-417
    #[test]
    fn latest_results_are_kept_per_environment() {
        let mut store = ResultStore::new();
        store.insert(env_run(
            "r1",
            "2026-01-01T00:00:00Z",
            Some("rpi5"),
            TestStatus::Fail,
        ));
        store.insert(env_run(
            "r2",
            "2026-01-02T00:00:00Z",
            None,
            TestStatus::Skip,
        ));
        store.insert(env_run(
            "r3",
            "2026-01-03T00:00:00Z",
            Some("mac"),
            TestStatus::Pass,
        ));
        store.insert(env_run(
            "r4",
            "2026-01-04T00:00:00Z",
            Some("mac"),
            TestStatus::Pass,
        ));
        let ids: Vec<&str> = store
            .latest_per_environment("A-1")
            .iter()
            .map(|(m, _)| m.id.as_str())
            .collect();
        // newest first; one per environment; no environment is one more
        assert_eq!(ids, vec!["r4", "r2", "r1"]);
        assert!(store.latest_per_environment("B-1").is_empty());

        // A failing environment wins over a newer pass elsewhere.
        assert_eq!(
            store.status_across_environments("A-1"),
            Some(TestStatus::Fail)
        );
        // Without a failure, the newest result is the status.
        let mut ok = ResultStore::new();
        ok.insert(env_run(
            "p1",
            "2026-01-01T00:00:00Z",
            Some("rpi5"),
            TestStatus::Skip,
        ));
        ok.insert(env_run(
            "p2",
            "2026-01-02T00:00:00Z",
            Some("mac"),
            TestStatus::Pass,
        ));
        assert_eq!(ok.status_across_environments("A-1"), Some(TestStatus::Pass));
        assert_eq!(ok.status_across_environments("B-1"), None);
        // An error counts as a failure.
        ok.insert(env_run(
            "p0",
            "2025-12-31T00:00:00Z",
            Some("hw"),
            TestStatus::Error,
        ));
        assert_eq!(
            ok.status_across_environments("A-1"),
            Some(TestStatus::Error)
        );
    }

    #[test]
    fn test_latest_for() {
        let mut store = ResultStore::new();

        store.insert(make_run(
            "run-1",
            "2026-03-01T00:00:00Z",
            vec![make_result("A-1", TestStatus::Fail)],
        ));
        store.insert(make_run(
            "run-2",
            "2026-03-05T00:00:00Z",
            vec![make_result("A-1", TestStatus::Pass)],
        ));

        let (meta, result) = store.latest_for("A-1").unwrap();
        assert_eq!(meta.id, "run-2");
        assert_eq!(result.status, TestStatus::Pass);

        assert!(store.latest_for("NONEXISTENT").is_none());
    }

    // rivet: verifies REQ-009
    #[test]
    fn test_history_for() {
        let mut store = ResultStore::new();

        store.insert(make_run(
            "run-1",
            "2026-03-01T00:00:00Z",
            vec![make_result("A-1", TestStatus::Fail)],
        ));
        store.insert(make_run(
            "run-2",
            "2026-03-05T00:00:00Z",
            vec![make_result("A-1", TestStatus::Pass)],
        ));
        store.insert(make_run(
            "run-3",
            "2026-03-03T00:00:00Z",
            vec![make_result("B-1", TestStatus::Skip)],
        ));

        let history = store.history_for("A-1");
        assert_eq!(history.len(), 2);
        // Newest first
        assert_eq!(history[0].0.id, "run-2");
        assert_eq!(history[0].1.status, TestStatus::Pass);
        assert_eq!(history[1].0.id, "run-1");
        assert_eq!(history[1].1.status, TestStatus::Fail);

        // B-1 only appears in run-3
        let history_b = store.history_for("B-1");
        assert_eq!(history_b.len(), 1);
        assert_eq!(history_b[0].0.id, "run-3");
    }

    // rivet: verifies REQ-413
    #[test]
    fn a_failure_after_a_pass_in_one_run_is_the_runs_result() {
        let mut store = ResultStore::new();
        store.insert(make_run(
            "run-1",
            "2026-03-01T00:00:00Z",
            vec![
                make_result("A-1", TestStatus::Pass),
                make_result("A-1", TestStatus::Error),
                make_result("A-1", TestStatus::Fail),
                make_result("B-1", TestStatus::Skip),
                make_result("B-1", TestStatus::Pass),
            ],
        ));
        assert_eq!(store.latest_for("A-1").unwrap().1.status, TestStatus::Error);
        let history = store.history_for("A-1");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].1.status, TestStatus::Error);
        // No failure: the run's first entry stands.
        assert_eq!(store.latest_for("B-1").unwrap().1.status, TestStatus::Skip);
        assert_eq!(store.history_for("B-1")[0].1.status, TestStatus::Skip);
        assert!(store.latest_for("C-1").is_none());
        assert!(store.history_for("C-1").is_empty());
    }

    // rivet: verifies REQ-009
    #[test]
    fn test_summary() {
        let mut store = ResultStore::new();

        store.insert(make_run(
            "run-1",
            "2026-03-01T00:00:00Z",
            vec![
                make_result("A-1", TestStatus::Pass),
                make_result("A-2", TestStatus::Fail),
            ],
        ));
        store.insert(make_run(
            "run-2",
            "2026-03-05T00:00:00Z",
            vec![
                make_result("A-1", TestStatus::Pass),
                make_result("A-2", TestStatus::Pass),
                make_result("A-3", TestStatus::Skip),
                make_result("A-4", TestStatus::Error),
                make_result("A-5", TestStatus::Blocked),
            ],
        ));

        let summary = store.summary();
        assert_eq!(summary.total_runs, 2);
        // Stats come from the latest run only (run-2)
        assert_eq!(summary.total_results, 5);
        assert_eq!(summary.pass_count, 2);
        assert_eq!(summary.fail_count, 0);
        assert_eq!(summary.skip_count, 1);
        assert_eq!(summary.error_count, 1);
        assert_eq!(summary.blocked_count, 1);
        // pass_rate = 2/5 = 40%
        assert!((summary.pass_rate() - 40.0).abs() < f64::EPSILON);
    }

    // rivet: verifies REQ-009
    #[test]
    fn test_load_results_empty_dir() {
        let dir = std::env::temp_dir().join("rivet_test_empty_results");
        let _ = std::fs::create_dir_all(&dir);
        // Remove any leftover yaml files
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let _ = std::fs::remove_file(entry.path());
            }
        }

        let runs = load_results(&dir).unwrap();
        assert!(runs.is_empty());

        let _ = std::fs::remove_dir(&dir);
    }

    // rivet: verifies REQ-009
    #[test]
    fn test_load_results_nonexistent_dir() {
        let dir = std::env::temp_dir().join("rivet_test_nonexistent_results_dir");
        let _ = std::fs::remove_dir_all(&dir); // ensure it doesn't exist
        let runs = load_results(&dir).unwrap();
        assert!(runs.is_empty());
    }

    // rivet: verifies REQ-009
    #[test]
    fn test_roundtrip_yaml() {
        let run_file = TestRunFile {
            run: RunMetadata {
                id: "run-roundtrip".to_string(),
                timestamp: "2026-03-08T12:00:00Z".to_string(),
                source: Some("CI".to_string()),
                environment: Some("HIL bench".to_string()),
                commit: Some("abc123".to_string()),
            },
            results: vec![
                TestResult {
                    artifact: "UVER-1".to_string(),
                    status: TestStatus::Pass,
                    duration: Some("1.5s".to_string()),
                    message: None,
                    links: Vec::new(),
                },
                TestResult {
                    artifact: "UVER-2".to_string(),
                    status: TestStatus::Fail,
                    duration: None,
                    message: Some("Threshold exceeded".to_string()),
                    links: Vec::new(),
                },
                TestResult {
                    artifact: "UVER-3".to_string(),
                    status: TestStatus::Skip,
                    duration: None,
                    message: None,
                    links: Vec::new(),
                },
                TestResult {
                    artifact: "UVER-4".to_string(),
                    status: TestStatus::Error,
                    duration: None,
                    message: Some("Runtime panic".to_string()),
                    links: Vec::new(),
                },
                TestResult {
                    artifact: "UVER-5".to_string(),
                    status: TestStatus::Blocked,
                    duration: None,
                    message: Some("Dependency unavailable".to_string()),
                    links: Vec::new(),
                },
            ],
        };

        let yaml = rivet_yaml::to_string(&run_file).unwrap();
        let deserialized: TestRunFile = rivet_yaml::from_str(&yaml).unwrap();

        assert_eq!(deserialized.run.id, run_file.run.id);
        assert_eq!(deserialized.run.timestamp, run_file.run.timestamp);
        assert_eq!(deserialized.run.source, run_file.run.source);
        assert_eq!(deserialized.run.environment, run_file.run.environment);
        assert_eq!(deserialized.run.commit, run_file.run.commit);
        assert_eq!(deserialized.results.len(), run_file.results.len());

        for (orig, deser) in run_file.results.iter().zip(deserialized.results.iter()) {
            assert_eq!(orig.artifact, deser.artifact);
            assert_eq!(orig.status, deser.status);
            assert_eq!(orig.duration, deser.duration);
            assert_eq!(orig.message, deser.message);
        }
    }
}
