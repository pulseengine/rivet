// SAFETY-REVIEW (SCRC Phase 1, DD-058): Integration test code; see
// ordeal_certificate.rs for the rationale of the blanket allow.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr
)]

//! End-to-end `rivet experiment freeze` + `rivet validate` over a git
//! project (#1385, REQ-430): a card frozen and tagged validates clean with a
//! verdict from its tag; an edited frozen card and a verdict from another
//! commit both fail validate.

// rivet: verifies REQ-430

use std::path::Path;
use std::process::{Command, Output};

fn rivet_bin() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_BIN_EXE_rivet"))
}

const CARDS: &str = r#"artifacts:
  - id: REQ-1
    type: requirement
    title: validate stays under one second
    status: draft
  - id: EXP-1
    type: experiment-card
    title: Does the cache help
    description: Measures validate time with and without the cache.
    status: draft
    fields:
      question: Does caching cut validate time?
      prediction: The cached arm is at least 20% faster on every seed.
      arms:
        - {id: base, description: no cache, config: base.toml}
        - {id: cache, description: cache on, config: cache.toml}
      seeds: [1, 2]
      metric: wall-ms
      acceptance-rule: cache arm at least 20% faster on all seeds
      kill-rule: stop if either arm crashes twice
      judge: {path: judge.sh}
    links:
      - type: informs
        target: REQ-1
"#;

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        o.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn commit(dir: &Path, msg: &str) -> String {
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", msg]);
    git(dir, &["rev-parse", "HEAD"])
}

fn rivet(dir: &Path, args: &[&str]) -> Output {
    Command::new(rivet_bin())
        .arg("--project")
        .arg(dir)
        .args(args)
        .output()
        .unwrap()
}

fn sha256(bytes: &[u8]) -> String {
    rivet_core::cited_source::sha256_hex(bytes)
}

/// A git project with the card committed, frozen through the CLI, committed
/// and tagged `exp-1`. Returns (dir, tag commit).
fn frozen_project() -> (tempfile::TempDir, String) {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    std::fs::write(
        d.join("rivet.yaml"),
        "project:\n  name: exp-test\n  version: \"0.1.0\"\n  \
         schemas: [common, dev, experiment]\nsources:\n  - path: artifacts\n    \
         format: generic-yaml\n",
    )
    .unwrap();
    std::fs::create_dir_all(d.join("artifacts")).unwrap();
    std::fs::write(d.join("artifacts/cards.yaml"), CARDS).unwrap();
    std::fs::write(d.join("judge.sh"), "#!/bin/sh\necho keep\n").unwrap();
    git(d, &["init", "-q"]);
    for (k, v) in [
        ("user.email", "t@t"),
        ("user.name", "t"),
        ("commit.gpgsign", "false"),
        ("tag.gpgsign", "false"),
    ] {
        git(d, &["config", k, v]);
    }
    commit(d, "init");

    let out = rivet(
        d,
        &[
            "experiment",
            "freeze",
            "EXP-1",
            "--tag",
            "exp-1",
            "--format",
            "json",
        ],
    );
    assert!(
        out.status.success(),
        "freeze: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["tag"], "exp-1");
    assert_eq!(v["judge_sha256"], sha256(b"#!/bin/sh\necho keep\n"));

    // A second freeze is refused: a frozen card is never re-frozen.
    let again = rivet(d, &["experiment", "freeze", "EXP-1", "--tag", "exp-2"]);
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("already frozen"));

    let c = commit(d, "freeze EXP-1");
    git(d, &["tag", "exp-1"]);
    (tmp, c)
}

fn write_verdict(d: &Path, run_commit: &str) {
    std::fs::write(d.join("out.txt"), "keep\n").unwrap();
    std::fs::write(d.join("run-1.json"), "{}\n").unwrap();
    let s = format!(
        "artifacts:\n  - id: VERD-1\n    type: experiment-verdict\n    title: cache verdict\n    fields:\n      verdict: keep\n      run-commit: \"{run_commit}\"\n      judge-output: {{path: out.txt, sha256: \"{}\"}}\n      evidence:\n        - {{path: run-1.json, sha256: \"{}\"}}\n    links:\n      - type: judges\n        target: EXP-1\n",
        sha256(b"keep\n"),
        sha256(b"{}\n"),
    );
    std::fs::write(d.join("artifacts/verdicts.yaml"), s).unwrap();
}

fn experiment_errors(d: &Path) -> (bool, Vec<String>) {
    let out = rivet(d, &["validate", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stdout)));
    let errs = v["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| {
            d["severity"] == "error" && d["rule"].as_str().unwrap_or("").starts_with("experiment-")
        })
        .map(|d| d["message"].as_str().unwrap().to_string())
        .collect();
    (out.status.success(), errs)
}

#[test]
fn a_frozen_tagged_card_with_a_verdict_from_its_tag_passes_validate() {
    let (tmp, tagged) = frozen_project();
    write_verdict(tmp.path(), &tagged);
    let (ok, errs) = experiment_errors(tmp.path());
    assert!(errs.is_empty(), "{errs:?}");
    assert!(ok, "validate should pass");
}

#[test]
fn an_edited_frozen_card_fails_validate() {
    let (tmp, _) = frozen_project();
    let p = tmp.path().join("artifacts/cards.yaml");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(
        &p,
        s.replace("at least 20% faster on every seed", "at least 10% faster"),
    )
    .unwrap();
    let (ok, errs) = experiment_errors(tmp.path());
    assert!(!ok, "validate must fail");
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert!(
        errs[0].contains("frozen card was changed after `rivet experiment freeze`"),
        "{errs:?}"
    );
}

#[test]
fn a_verdict_whose_run_commit_differs_from_the_tag_fails_validate() {
    let (tmp, tagged) = frozen_project();
    std::fs::write(tmp.path().join("later.txt"), "x\n").unwrap();
    let later = commit(tmp.path(), "later");
    write_verdict(tmp.path(), &later);
    let (ok, errs) = experiment_errors(tmp.path());
    assert!(!ok, "validate must fail");
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert!(
        errs[0].contains(&format!(
            "run-commit {later} is not the commit of EXP-1's frozen tag `exp-1` ({tagged})"
        )),
        "{errs:?}"
    );
}

/// Validate drops diagnostics keyed to a `prefix:ID` id as an external
/// artifact's. A local card whose id has `:` is not external: its errors
/// are kept, and the `:` itself is an error (eleventh review of REQ-430).
#[test]
fn a_local_card_id_with_a_colon_still_fails_validate() {
    let (tmp, _) = frozen_project();
    let p = tmp.path().join("artifacts/cards.yaml");
    let s = std::fs::read_to_string(&p).unwrap();
    std::fs::write(
        &p,
        s.replace("id: EXP-1", "id: EXP:1")
            .replace("at least 20% faster on every seed", "at least 10% faster"),
    )
    .unwrap();
    let (ok, errs) = experiment_errors(tmp.path());
    assert!(!ok, "validate must fail");
    assert!(
        errs.iter().any(|e| e
            == "EXP:1: an experiment card or verdict id cannot contain `:`, which marks an external artifact"),
        "{errs:?}"
    );
    assert!(
        errs.iter().any(
            |e| e.starts_with("EXP:1: frozen card was changed after `rivet experiment freeze`")
        ),
        "{errs:?}"
    );
}

/// With an external `lab` declared, a LOCAL verdict whose id starts with
/// `lab:` is still checked (it is loaded from this project's sources), and
/// a verdict judging the external's card is an error: that card is not
/// frozen in this repository (twelfth review of REQ-430).
#[test]
fn a_local_verdict_with_an_external_prefix_or_target_still_fails_validate() {
    let (tmp, tagged) = frozen_project();
    let d = tmp.path();
    std::fs::create_dir_all(d.join("ext-lab/artifacts")).unwrap();
    std::fs::write(
        d.join("ext-lab/rivet.yaml"),
        "project:\n  name: lab\n  schemas: [common, dev, experiment]\nsources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        d.join("ext-lab/artifacts/cards.yaml"),
        CARDS.replace("target: REQ-1", "target: REQ-1\n"),
    )
    .unwrap();
    let cfg = std::fs::read_to_string(d.join("rivet.yaml")).unwrap();
    std::fs::write(
        d.join("rivet.yaml"),
        format!("{cfg}externals:\n  lab:\n    path: ext-lab\n    prefix: lab\n"),
    )
    .unwrap();
    // Control: with the external declared, a correct verdict still passes.
    write_verdict(d, &tagged);
    let (ok, errs) = experiment_errors(d);
    assert!(ok && errs.is_empty(), "{errs:?}");

    let verdicts = d.join("artifacts/verdicts.yaml");
    let good = std::fs::read_to_string(&verdicts).unwrap();
    std::fs::write(
        &verdicts,
        good.replace("id: VERD-1", "id: lab:V-1")
            .replace(&tagged, "0000000000000000000000000000000000000000"),
    )
    .unwrap();
    let (ok, errs) = experiment_errors(d);
    assert!(!ok, "validate must fail");
    assert!(
        errs.iter()
            .any(|e| e.starts_with("lab:V-1: an experiment card or verdict id cannot contain `:`")),
        "{errs:?}"
    );
    assert!(
        errs.iter().any(|e| e.starts_with("lab:V-1: run-commit")),
        "{errs:?}"
    );

    std::fs::write(
        &verdicts,
        good.replace("target: EXP-1", "target: lab:EXP-1"),
    )
    .unwrap();
    let (ok, errs) = experiment_errors(d);
    assert!(!ok, "validate must fail");
    assert!(
        errs.iter().any(
            |e| e.contains("judges lab:EXP-1, which is not an experiment card of this project")
        ),
        "{errs:?}"
    );
}

/// The recorded-freeze scan runs on a whole-project validate, so an
/// unfrozen card fails it. A baseline view that holds part of the project
/// skips the scan (it would read a card outside the view as removed); a
/// baseline name that selects the whole project (unknown, so the full
/// store) does not (twenty-second review of REQ-430).
#[test]
fn the_recorded_freeze_scan_runs_on_the_whole_project_only() {
    let (tmp, _) = frozen_project();
    let d = tmp.path();
    let cfg = std::fs::read_to_string(d.join("rivet.yaml")).unwrap();
    std::fs::write(
        d.join("rivet.yaml"),
        format!("{cfg}baselines:\n  - name: v1\n"),
    )
    .unwrap();
    std::fs::write(d.join("artifacts/cards.yaml"), CARDS).unwrap();
    commit(d, "back to the draft");
    let unfrozen = "EXP-1 was frozen at tag `exp-1`, and the card no longer carries that freeze; \
                    a frozen card is never edited or re-frozen: write a new card that supersedes it";
    let (ok, errs) = experiment_errors(d);
    assert!(!ok, "validate must fail");
    assert_eq!(errs, vec![unfrozen.to_string()]);
    let recorded = |baseline: &str| {
        let out = rivet(d, &["validate", "--baseline", baseline, "--format", "json"]);
        let v: serde_json::Value = serde_json::from_slice(&out.stdout)
            .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stdout)));
        v["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| {
                d["message"]
                    .as_str()
                    .unwrap_or("")
                    .contains("was frozen at tag")
            })
            .count()
    };
    // v1 holds none of these artifacts: a partial view, the scan skipped.
    assert_eq!(recorded("v1"), 0);
    // An unknown baseline selects the whole project: the scan runs.
    assert_eq!(recorded("x"), 1);
}

/// A card or verdict loaded from a reqif source carries no source file.
/// It is this project's (not an external's, even with a declared prefix),
/// so it is checked: a reqif source is not a card source, and an id with
/// `:` is an error (seventeenth review of REQ-430).
#[test]
fn a_card_from_a_reqif_source_is_checked_as_this_projects() {
    let (tmp, _) = frozen_project();
    let d = tmp.path();
    // A reqif file holding a card `ext:EXP-9`, made by rivet's own export.
    let src = d.join("gen");
    std::fs::create_dir_all(src.join("artifacts")).unwrap();
    std::fs::write(
        src.join("rivet.yaml"),
        "project:\n  name: gen\n  schemas: [common, dev, experiment]\nsources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(
        src.join("artifacts/cards.yaml"),
        CARDS.replace("id: EXP-1", "id: ext:EXP-9"),
    )
    .unwrap();
    let reqif = d.join("local.reqif");
    let out = rivet(
        &src,
        &[
            "export",
            "--format",
            "reqif",
            "--output",
            reqif.to_str().unwrap(),
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    std::fs::remove_dir_all(&src).unwrap();
    // An external with that prefix, and the reqif file as a source.
    std::fs::create_dir_all(d.join("ext-lab/artifacts")).unwrap();
    std::fs::write(
        d.join("ext-lab/rivet.yaml"),
        "project:\n  name: lab\n  schemas: [common, dev]\nsources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::write(d.join("ext-lab/artifacts/reqs.yaml"), "artifacts: []\n").unwrap();
    let cfg = std::fs::read_to_string(d.join("rivet.yaml")).unwrap();
    std::fs::write(
        d.join("rivet.yaml"),
        format!(
            "{cfg}  - path: local.reqif\n    format: reqif\nexternals:\n  ext:\n    path: ext-lab\n    prefix: ext\n"
        ),
    )
    .unwrap();
    commit(d, "a reqif source");
    let (ok, errs) = experiment_errors(d);
    assert!(!ok, "validate must fail");
    assert!(
        errs.iter().any(
            |e| e.starts_with("ext:EXP-9: an experiment card or verdict id cannot contain `:`")
        ),
        "{errs:?}"
    );
    assert!(
        errs.iter().any(|e| e.contains(
            "experiment card in `a source with no file`, which is not in a generic-yaml or stpa-yaml source"
        )),
        "{errs:?}"
    );
}

/// The steps freeze prints work for a new card file and a path with a
/// space: `git add` first, the path quoted.
#[test]
fn freeze_prints_steps_that_commit_a_new_card_file() {
    let (tmp, _) = frozen_project();
    let d = tmp.path();
    let dir = d.join("artifacts/new dir");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("exp.yaml"),
        CARDS
            .replace("id: EXP-1", "id: EXP-2")
            .replace("  - id: REQ-1\n    type: requirement\n    title: validate stays under one second\n    status: draft\n", ""),
    )
    .unwrap();
    let out = rivet(d, &["experiment", "freeze", "EXP-2", "--tag", "exp-2"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let file = dir.join("exp.yaml").display().to_string();
    assert!(
        stdout.contains(&format!("  git add -- '{file}'")),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!(
            "  git commit -S -m \"experiment: freeze EXP-2\" -- '{file}'"
        )),
        "{stdout}"
    );
    // The printed add and commit (unsigned here) do commit the new file.
    git(d, &["add", "--", &file]);
    git(d, &["commit", "-qm", "freeze EXP-2", "--", &file]);
    assert_eq!(git(d, &["status", "--porcelain", "--", &file]), "");
}

/// A schema that lives only in the `--schemas` directory: the card freezes
/// and validates clean at its tag, because the tag's project is loaded with
/// the schemas this run uses (twenty-fifth review of REQ-430).
#[test]
fn a_tag_loads_with_the_schemas_flag() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    let schemas = tempfile::tempdir().unwrap();
    std::fs::write(
        schemas.path().join("team.yaml"),
        include_str!("../../schemas/experiment.yaml").replacen(
            "  name: experiment",
            "  name: team",
            1,
        ),
    )
    .unwrap();
    std::fs::write(
        d.join("rivet.yaml"),
        "project:\n  name: exp-test\n  schemas: [common, dev, team]\nsources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    std::fs::create_dir_all(d.join("artifacts")).unwrap();
    std::fs::write(d.join("artifacts/cards.yaml"), CARDS).unwrap();
    std::fs::write(d.join("judge.sh"), "#!/bin/sh\necho keep\n").unwrap();
    git(d, &["init", "-q"]);
    for (k, v) in [
        ("user.email", "t@t"),
        ("user.name", "t"),
        ("commit.gpgsign", "false"),
        ("tag.gpgsign", "false"),
    ] {
        git(d, &["config", k, v]);
    }
    commit(d, "init");
    let flag = schemas.path().to_str().unwrap();
    let out = rivet(
        d,
        &[
            "--schemas",
            flag,
            "experiment",
            "freeze",
            "EXP-1",
            "--tag",
            "exp-1",
        ],
    );
    assert!(
        out.status.success(),
        "freeze: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    commit(d, "freeze EXP-1");
    git(d, &["tag", "exp-1"]);
    let out = rivet(d, &["--schemas", flag, "validate", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stdout)));
    let errs: Vec<String> = v["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| {
            d["severity"] == "error" && d["rule"].as_str().unwrap_or("").starts_with("experiment-")
        })
        .map(|d| d["message"].as_str().unwrap().to_string())
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
}

/// A verdict is checked under `--baseline` too, against the whole
/// project: its card may sit outside the baseline (twenty-sixth review of
/// REQ-430).
#[test]
fn a_verdict_is_checked_under_a_baseline() {
    let (tmp, _) = frozen_project();
    let d = tmp.path();
    let cfg = std::fs::read_to_string(d.join("rivet.yaml")).unwrap();
    std::fs::write(
        d.join("rivet.yaml"),
        format!("{cfg}baselines:\n  - name: b1\n"),
    )
    .unwrap();
    write_verdict(d, "0000000000000000000000000000000000000000");
    let v = std::fs::read_to_string(d.join("artifacts/verdicts.yaml")).unwrap();
    std::fs::write(
        d.join("artifacts/verdicts.yaml"),
        v.replace(
            "    fields:\n      verdict: keep",
            "    fields:\n      baseline: b1\n      verdict: keep",
        ),
    )
    .unwrap();
    commit(d, "a verdict in baseline b1");
    let out = rivet(d, &["validate", "--baseline", "b1", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stdout)));
    let errs: Vec<String> = v["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["severity"] == "error" && d["rule"] == "experiment-verdict")
        .map(|d| d["message"].as_str().unwrap().to_string())
        .collect();
    assert!(
        !out.status.success(),
        "validate --baseline b1 must fail: {errs:?}"
    );
    assert!(
        errs.iter()
            .any(|e| e.contains("names no commit in this repository")),
        "{errs:?}"
    );
}

/// A schema on disk that drops the card type still leaves verdicts checked
/// against the whole project: a verdict judging a requirement, with a
/// run-commit that names no commit, fails (twenty-ninth review of REQ-430).
#[test]
fn a_verdict_is_checked_when_the_schema_has_no_card_type() {
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    std::fs::write(
        d.join("rivet.yaml"),
        "project:\n  name: exp-test\n  version: \"0.1.0\"\n  \
         schemas: [common, dev, experiment]\nsources:\n  - path: artifacts\n    \
         format: generic-yaml\n",
    )
    .unwrap();
    std::fs::create_dir_all(d.join("schemas")).unwrap();
    std::fs::write(
        d.join("schemas/experiment.yaml"),
        "schema:\n  name: experiment\n  version: \"0.1.0\"\n  extends: [common]\n\
         artifact-types:\n  - name: experiment-verdict\n    description: a verdict\n    \
         link-fields:\n      - name: judges\n        link-type: judges\n        \
         target-types: [requirement]\n\
         link-types:\n  - name: judges\n    inverse: judged-by\n    description: judges\n",
    )
    .unwrap();
    std::fs::create_dir_all(d.join("artifacts")).unwrap();
    std::fs::write(
        d.join("artifacts/reqs.yaml"),
        "artifacts:\n  - id: REQ-1\n    type: requirement\n    title: r\n    status: draft\n",
    )
    .unwrap();
    git(d, &["init", "-q"]);
    for (k, v) in [
        ("user.email", "t@t"),
        ("user.name", "t"),
        ("commit.gpgsign", "false"),
    ] {
        git(d, &["config", k, v]);
    }
    write_verdict(d, "0000000000000000000000000000000000000000");
    let v = std::fs::read_to_string(d.join("artifacts/verdicts.yaml")).unwrap();
    std::fs::write(
        d.join("artifacts/verdicts.yaml"),
        v.replace("target: EXP-1", "target: REQ-1"),
    )
    .unwrap();
    commit(d, "a verdict judging a requirement");
    let out = rivet(d, &["validate", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stdout)));
    let errs: Vec<String> = v["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["severity"] == "error" && d["rule"] == "experiment-verdict")
        .map(|d| d["message"].as_str().unwrap().to_string())
        .collect();
    assert!(!out.status.success(), "validate must fail: {errs:?}");
    assert_eq!(errs.len(), 1, "{errs:?}");
    assert!(
        errs[0].starts_with("judges REQ-1, which is not an experiment card of this project"),
        "{errs:?}"
    );

    // With no experiment type in the schema at all, a verdict in the store
    // is still checked against the whole project.
    std::fs::write(
        d.join("schemas/experiment.yaml"),
        "schema:\n  name: experiment\n  version: \"0.1.0\"\n  extends: [common]\n\
         artifact-types: []\n",
    )
    .unwrap();
    commit(d, "no experiment types");
    let out = rivet(d, &["validate", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stdout)));
    let errs: Vec<String> = v["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["severity"] == "error" && d["rule"] == "experiment-verdict")
        .map(|d| d["message"].as_str().unwrap().to_string())
        .collect();
    assert!(
        errs.iter().any(|e| e
            .starts_with("judges REQ-1, which is not an experiment card of this project")),
        "{errs:?}"
    );
}

fn validate_json(d: &Path) -> (bool, Vec<String>) {
    let out = rivet(d, &["validate", "--format", "json"]);
    let v: serde_json::Value = serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stdout)));
    let errs = v["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["severity"] == "error")
        .map(|d| d["message"].as_str().unwrap().to_string())
        .collect();
    (out.status.success(), errs)
}

/// A project that does not use experiments is not scanned for freezes
/// because an external it reads has an experiment card (thirtieth review of
/// REQ-430): its uncommitted rivet.yaml is no error.
#[test]
fn an_externals_card_does_not_opt_a_project_into_experiments() {
    let (sup, _) = frozen_project();
    let tmp = tempfile::tempdir().unwrap();
    let d = tmp.path();
    std::fs::create_dir_all(d.join("artifacts")).unwrap();
    std::fs::write(
        d.join("artifacts/reqs.yaml"),
        "artifacts:\n  - id: REQ-9\n    type: requirement\n    title: r\n    status: draft\n",
    )
    .unwrap();
    git(d, &["init", "-q"]);
    for (k, v) in [
        ("user.email", "t@t"),
        ("user.name", "t"),
        ("commit.gpgsign", "false"),
        ("tag.gpgsign", "false"),
    ] {
        git(d, &["config", k, v]);
    }
    commit(d, "existing history");
    git(d, &["tag", "v0.1"]);
    // Adopting rivet: rivet.yaml is not committed yet.
    std::fs::write(
        d.join("rivet.yaml"),
        format!(
            "project:\n  name: consumer\n  version: \"0.1.0\"\n  schemas: [common, dev]\n\
             sources:\n  - path: artifacts\n    format: generic-yaml\n\
             externals:\n  lab:\n    path: {}\n    prefix: lab\n",
            sup.path().display()
        ),
    )
    .unwrap();
    let list = rivet(d, &["list", "--format", "json"]);
    assert!(
        String::from_utf8_lossy(&list.stdout).contains("lab:EXP-1"),
        "the external's card must be in the store for this test to mean anything"
    );
    let (ok, errs) = validate_json(d);
    assert!(ok, "validate must pass: {errs:?}");
}

/// rivet.yaml naming the experiment schema keeps the freeze scan on even
/// when a schema on disk declares no experiment type (thirtieth review of
/// REQ-430): a frozen card retyped and edited fails.
#[test]
fn naming_the_experiment_schema_keeps_the_scan_on() {
    let (tmp, _) = frozen_project();
    let d = tmp.path();
    std::fs::create_dir_all(d.join("schemas")).unwrap();
    std::fs::write(
        d.join("schemas/experiment.yaml"),
        "schema:\n  name: experiment\n  version: \"0.1.0\"\n  extends: [common]\nartifact-types: []\n",
    )
    .unwrap();
    let cards = std::fs::read_to_string(d.join("artifacts/cards.yaml")).unwrap();
    let start = cards.find("  - id: EXP-1").unwrap();
    let retyped = format!(
        "{}  - id: EXP-1\n    type: requirement\n    title: Does the cache help\n    status: draft\n",
        &cards[..start]
    );
    std::fs::write(d.join("artifacts/cards.yaml"), retyped).unwrap();
    commit(d, "retype the frozen card");
    let (ok, errs) = validate_json(d);
    assert!(!ok, "validate must fail: {errs:?}");
    assert!(
        errs.iter().any(|e| e
            .contains("was frozen at tag `exp-1` as an experiment-card and is now a requirement")),
        "{errs:?}"
    );
}

/// Removing every experiment card after a freeze does not turn the scan
/// off, whether the project names the experiment schema or declares the
/// experiment types under another schema name: the tag's recorded freeze
/// reports the removed card.
#[test]
fn removing_every_card_after_a_freeze_fails_validate() {
    for renamed in [false, true] {
        let (tmp, _) = frozen_project();
        let d = tmp.path();
        if renamed {
            std::fs::create_dir_all(d.join("schemas")).unwrap();
            std::fs::write(
                d.join("schemas/lab-exp.yaml"),
                include_str!("../../schemas/experiment.yaml").replacen(
                    "  name: experiment\n",
                    "  name: lab-exp\n",
                    1,
                ),
            )
            .unwrap();
            let cfg = std::fs::read_to_string(d.join("rivet.yaml")).unwrap();
            std::fs::write(
                d.join("rivet.yaml"),
                cfg.replace("[common, dev, experiment]", "[common, dev, lab-exp]"),
            )
            .unwrap();
        }
        let cards = std::fs::read_to_string(d.join("artifacts/cards.yaml")).unwrap();
        let start = cards.find("  - id: EXP-1").unwrap();
        std::fs::write(d.join("artifacts/cards.yaml"), &cards[..start]).unwrap();
        commit(d, "remove the card");
        let (ok, errs) = validate_json(d);
        assert!(!ok, "renamed={renamed}: validate must fail: {errs:?}");
        assert!(
            errs.iter().any(|e| e
                .starts_with("EXP-1 was frozen at tag `exp-1` and is no longer in the project")),
            "renamed={renamed}: {errs:?}"
        );
    }
}
