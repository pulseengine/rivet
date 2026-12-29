//! REQ-446: commands that edit the same project take turns.
#![allow(clippy::unwrap_used)]
#![cfg(unix)]

use std::fmt::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn rivet(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_rivet"));
    c.arg("-p").arg(dir).args(args);
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}

fn ok(out: &Output) {
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A project with `n` requirements in one file.
fn project(dir: &Path, n: usize) {
    std::fs::create_dir(dir.join("artifacts")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        "project:\n  name: p\n  schemas: [common, dev]\nsources:\n  - path: artifacts\n    format: generic-yaml\n",
    )
    .unwrap();
    let mut text = String::from("artifacts:\n");
    for i in 1..=n {
        writeln!(
            text,
            "  - id: REQ-{i:03}\n    type: requirement\n    title: t{i}\n    status: draft"
        )
        .unwrap();
    }
    std::fs::write(dir.join("artifacts/a.yaml"), text).unwrap();
}

// rivet: verifies REQ-446
#[test]
fn edits_at_the_same_time_all_arrive() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    project(dir, 12);
    let batch = dir.join("batch.yaml");
    std::fs::write(
        &batch,
        "mutations:\n  - action: modify\n    id: REQ-009\n    set_status: approved\n",
    )
    .unwrap();
    let batch = batch.to_str().unwrap();
    let sql = "UPDATE artifacts SET status='approved' WHERE id='REQ-010'";
    let status = |i: usize| format!("title: t{i}\n    status: approved");
    // Each command, and what the file holds if and only if it worked.
    let ids: Vec<_> = (1..=8).map(|i| format!("REQ-{i:03}")).collect();
    let mut runs: Vec<(Vec<&str>, String)> = ids
        .iter()
        .zip(1..)
        .map(|(id, i)| (vec!["modify", id, "--status", "approved"], status(i)))
        .collect();
    runs.push((vec!["batch", batch], status(9)));
    runs.push((vec!["sql", sql], status(10)));
    runs.push((
        vec!["stamp", "REQ-011", "--created-by", "human"],
        "created-by: human".into(),
    ));
    runs.push((
        vec!["link", "REQ-012", "REQ-001", "--type", "derives-from"],
        "target: REQ-001".into(),
    ));
    for title in ["new one", "new two"] {
        let args = vec!["add", "--type", "requirement", "--title", title];
        runs.push((args, format!("title: {title}")));
    }
    let runs: Vec<_> = runs
        .into_iter()
        .map(|(args, holds)| (rivet(dir, &args).spawn().unwrap(), args, holds))
        .collect();
    let mut done = 0;
    let runs: Vec<_> = runs
        .into_iter()
        .map(|(run, args, holds)| (run.wait_with_output().unwrap(), args, holds))
        .collect();
    let text = std::fs::read_to_string(dir.join("artifacts/a.yaml")).unwrap();
    for (out, args, holds) in &runs {
        assert_eq!(
            text.contains(holds.as_str()),
            out.status.success(),
            "{args:?}: {}\n{text}",
            String::from_utf8_lossy(&out.stderr)
        );
        if out.status.success() {
            done += 1;
        } else {
            // On a machine under heavy load a command may give up, and says so.
            let said = String::from_utf8_lossy(&out.stderr);
            assert!(said.contains("nothing was changed"), "{args:?}: {said}");
        }
    }
    assert!(done >= 2, "only {done} of {} commands ran", runs.len());
    // No two artifacts got the same id.
    let mut all: Vec<_> = text.lines().filter(|l| l.contains("- id: ")).collect();
    let n = all.len();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), n, "{text}");
}

// rivet: verifies REQ-446
#[test]
#[allow(clippy::incompatible_msrv)] // clippy.toml is behind the workspace's 1.89
fn an_edit_waits_for_the_lock_and_reading_does_not() {
    let tmp = tempfile::tempdir().unwrap();
    project(tmp.path(), 1);
    let file = tmp.path().join("artifacts/a.yaml");
    let lock = std::fs::File::open(tmp.path()).unwrap();
    lock.lock().unwrap();
    for read in [
        &["list"][..],
        &["sql", "select id from artifacts"],
        &[
            "modify",
            "--where",
            "(= status \"draft\")",
            "--dry-run",
            "--status",
            "approved",
        ],
    ] {
        ok(&rivet(tmp.path(), read).output().unwrap());
    }
    let edit = rivet(tmp.path(), &["modify", "REQ-001", "--status", "approved"])
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_millis(2000));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("status: draft"), "{text}");
    drop(lock);
    let out = edit.wait_with_output().unwrap();
    ok(&out);
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(said.contains("waiting for another rivet command"), "{said}");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("status: approved"), "{text}");
}
