//! A list that rivet does not load is reported, and `validate` reads a list in
//! brackets as the other commands do.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::{Command, Output};

fn rivet(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rivet"))
        .arg("-p")
        .arg(dir)
        .args(args)
        .output()
        .unwrap()
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn project(dir: &Path, format: &str, text: &str) {
    std::fs::create_dir_all(dir.join("s")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        format!("project:\n  name: p\n  schemas: [common, dev, stpa]\nsources:\n  - path: s\n    format: {format}\n"),
    )
    .unwrap();
    std::fs::write(dir.join("s/f.yaml"), text).unwrap();
}

const LOSS: &str = "losses:\n  - id: L-1\n    title: One\n";

// rivet: verifies REQ-442
#[test]
fn a_list_with_an_unknown_name_fails_validate() {
    let known = "write each on a line of its own that starts with `- id:`";
    let unknown = "Put them under `artifacts:`, each with a `type:`";
    for (text, names, how) in [
        (
            "security-losses:\n  - id: SL-1\n    title: Two\n  - id: SL-2\n    title: Three\n",
            "f.yaml:4: `security-losses:` has 2 entries that rivet does not load (SL-1, SL-2): ",
            unknown,
        ),
        // In groups, as the sections of a schema may be.
        (
            "x-actions:\n  first:\n    - id: X-1\n",
            "f.yaml:4: `x-actions:` has 1 entry that rivet does not load (X-1): ",
            unknown,
        ),
        // The name is known, the notation is not read.
        (
            "hazards: [{id: H-1, title: Two, losses: [L-1]}]\n",
            "f.yaml:4: `hazards:` has 1 entry that rivet does not load (H-1): ",
            known,
        ),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        project(tmp.path(), "stpa-yaml", &format!("{LOSS}{text}"));
        for args in [&["validate"][..], &["validate", "--direct"]] {
            let out = rivet(tmp.path(), args);
            assert_eq!(out.status.code(), Some(1), "{args:?}: {}", said(&out));
            assert!(said(&out).contains(names), "{args:?}: {}", said(&out));
            assert!(said(&out).contains(how), "{args:?}: {}", said(&out));
        }
        // The other commands go on, and say it too.
        let out = rivet(tmp.path(), &["list"]);
        assert!(out.status.success(), "{}", said(&out));
        assert!(String::from_utf8_lossy(&out.stdout).contains("L-1"));
        assert!(String::from_utf8_lossy(&out.stderr).contains(names));
    }
}

// rivet: verifies REQ-442
#[test]
fn what_is_loaded_or_has_no_ids_is_not_reported() {
    let tmp = tempfile::tempdir().unwrap();
    let text = format!(
        "{LOSS}name: x\nauthors: [a, b]\nchanges:\n  - date: today\n    text: new\nsources:\n  a: [b]\n\
         hazards:\n  - id: H-1\n    title: Two\n    losses: [L-1]\n\
         core-ucas:\n  controller: C-1\n  providing:\n    - id: UCA-1\n      title: Three\n\
         artifacts:\n  - id: L-2\n    type: loss\n    title: Four\n"
    );
    project(tmp.path(), "stpa-yaml", &text);
    let out = rivet(tmp.path(), &["validate"]);
    assert!(!said(&out).contains("does not load"), "{}", said(&out));
    let out = rivet(tmp.path(), &["list"]);
    assert!(!said(&out).contains("warning"), "{}", said(&out));
    for id in ["L-1", "L-2", "H-1", "UCA-1"] {
        assert!(said(&out).contains(id), "{id}: {}", said(&out));
    }
}

// rivet: verifies REQ-442
#[test]
fn validate_reads_artifacts_in_brackets() {
    let list =
        "[{id: REQ-1, type: requirement, title: t, links: [{type: traces-to, target: NOPE-1}]}]";
    for text in [
        format!("artifacts: {list}\n"),
        format!("artifacts:\n  {list}\n"),
        format!("{{artifacts: {list}}}\n"),
    ] {
        for format in ["generic-yaml", "stpa-yaml"] {
            let tmp = tempfile::tempdir().unwrap();
            project(tmp.path(), format, &text);
            for args in [&["validate"][..], &["validate", "--direct"]] {
                let out = rivet(tmp.path(), args);
                let s = said(&out);
                assert_eq!(out.status.code(), Some(1), "{format} {args:?} {text}: {s}");
                assert!(s.contains("NOPE-1"), "{format} {args:?} {text}: {s}");
            }
            let out = rivet(tmp.path(), &["list"]);
            assert!(
                said(&out).contains("REQ-1"),
                "{format} {text}: {}",
                said(&out)
            );
        }
    }
}
