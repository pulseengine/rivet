//! A YAML alias is resolved or refused, never read as empty.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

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

fn project(dir: &Path, schemas: &str, format: &str, text: &str) {
    std::fs::create_dir_all(dir.join("s")).unwrap();
    std::fs::write(
        dir.join("rivet.yaml"),
        format!("project:\n  name: p\n  schemas: [{schemas}]\nsources:\n  - path: s\n    format: {format}\n"),
    )
    .unwrap();
    std::fs::write(dir.join("s/f.yaml"), text).unwrap();
}

// rivet: verifies REQ-007
#[test]
fn validate_reads_the_value_behind_an_alias() {
    let tmp = tempfile::tempdir().unwrap();
    // With the status read as empty, validate did not see that it is unknown.
    let text = "artifacts:\n  - id: REQ-1\n    type: requirement\n    title: One\n    status: &s nonsense\n    provenance: &p\n      created-by: human\n  - id: REQ-2\n    type: requirement\n    title: Two\n    status: *s\n    provenance: *p\n";
    project(tmp.path(), "common, dev", "generic-yaml", text);
    let both = |out: &Output| {
        let s = said(out);
        assert!(!s.contains("alias"), "{s}");
        s.lines()
            .filter(|l| l.contains("ERROR") && l.contains("nonsense"))
            .map(|l| l.split(']').next().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let default = both(&rivet(tmp.path(), &["validate"]));
    assert_eq!(default.len(), 2, "{default:?}");
    assert_eq!(default, both(&rivet(tmp.path(), &["validate", "--direct"])));
}

// rivet: verifies REQ-007
#[test]
fn an_alias_in_a_section_file_is_an_error_with_its_line() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let text = "losses:\n  - id: L-1\n    title: &t One\n  - id: L-2\n    title: *t\n";
    project(dir, "common, stpa", "stpa-yaml", text);
    for args in [
        &["list"][..],
        &["validate"],
        &["validate", "--direct"],
        &["stamp", "L-1", "--created-by", "human"],
    ] {
        let out = rivet(dir, args);
        assert!(!out.status.success(), "{args:?}: {}", said(&out));
        assert!(
            said(&out).contains("f.yaml:5: the YAML alias `*t`"),
            "{args:?}: {}",
            said(&out)
        );
    }
    assert_eq!(std::fs::read_to_string(dir.join("s/f.yaml")).unwrap(), text);

    // A star in a text is not an alias.
    let text = "losses:\n  - id: L-1\n    title: One\n    description: |\n      a: [*a, *b]\n  - id: L-2\n    title: \"*t\"\n";
    project(dir, "common, stpa", "stpa-yaml", text);
    let out = rivet(dir, &["list"]);
    assert!(out.status.success(), "{}", said(&out));
}

// rivet: verifies REQ-007
#[test]
fn edits_keep_what_aliases_stand_for() {
    use std::fmt::Write as _;

    // 21 entries share the first one's provenance, as in a real project. The
    // entry with the anchor and one with an alias are each edited.
    let mut text = String::from("artifacts:\n");
    for i in 1..=22 {
        writeln!(text, "- id: REQ-{i:03}\n  type: requirement\n  title: t{i}\n  status: draft\n  tags:\n  - a\n  - b").unwrap();
        text += if i == 1 {
            "  provenance: &id001\n    created-by: ai-assisted\n    model: m1\n    timestamp: 2026-10-28 08:49:12+00:00\n"
        } else {
            "  provenance: *id001\n"
        };
    }
    let read = |text: &str| {
        let v: serde_json::Value = rivet_yaml::from_str(text).unwrap();
        v["artifacts"].as_array().unwrap().clone()
    };
    for id in ["REQ-001", "REQ-009"] {
        for (args, key) in [
            (&["modify", id, "--status", "approved"][..], "status"),
            (&["modify", id, "--set-title", "new"], "title"),
            (&["modify", id, "--remove-tag", "b"], "tags"),
            (&["link", id, "REQ-002", "--type", "derives-from"], "links"),
            (&["stamp", id, "--reviewed-by", "bob"], "provenance"),
            (&["remove", id, "--force"], ""),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            project(tmp.path(), "common, dev", "generic-yaml", &text);
            let out = rivet(tmp.path(), args);
            let after = std::fs::read_to_string(tmp.path().join("s/f.yaml")).unwrap();
            if !out.status.success() {
                assert_eq!(after, text, "{args:?} failed and changed the file");
                assert!(!said(&out).trim().is_empty(), "{args:?} failed silently");
                // Only these touch what the aliases stand for.
                assert!(
                    args[0] == "stamp" || (id == "REQ-001" && args[0] == "remove"),
                    "{args:?}: {}",
                    said(&out)
                );
                continue;
            }
            let (old, new) = (read(&text), read(&after));
            assert_eq!(
                old.len() - usize::from(key.is_empty()),
                new.len(),
                "{args:?}"
            );
            for entry in &old {
                match new.iter().find(|n| n["id"] == entry["id"]) {
                    None => assert!(key.is_empty() && entry["id"] == id, "{args:?}"),
                    Some(n) if entry["id"] != id => assert_eq!(n, entry, "{args:?}"),
                    Some(n) => {
                        let (mut n, mut o) = (n.clone(), entry.clone());
                        assert_ne!(n, o, "{args:?} changed nothing");
                        n.as_object_mut().unwrap().remove(key);
                        o.as_object_mut().unwrap().remove(key);
                        assert_eq!(n, o, "{args:?}");
                    }
                }
            }
        }
    }
}
