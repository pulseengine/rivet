//! Commands beside the plain edits change what they were asked to, and nothing
//! else in the files.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn rivet(dir: &Path, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_rivet"));
    c.arg("-p").arg(dir).args(args).output().unwrap()
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = rivet(dir, args);
    assert!(out.status.success(), "{args:?}: {}", said(&out));
    said(&out)
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A project whose artifacts are in `folder`.
fn project(folder: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let config = format!(
        "project:\n  name: p\n  schemas: [common, dev]\nsources:\n  - path: {folder}\n    format: generic-yaml\n"
    );
    write(&tmp.path().join("rivet.yaml"), &config);
    tmp
}

fn entry(id: &str, more: &str) -> String {
    format!("  - id: {id}\n    type: requirement\n    title: t\n    status: draft\n{more}")
}

fn source(file: &str) -> String {
    format!(
        "    fields:\n      cited-source:\n        uri: ./{file}\n        kind: file\n        sha256: {}\n        last-checked: 2026-12-20T00:00:00Z\n",
        "0".repeat(64)
    )
}

// rivet: verifies REQ-447
#[test]
fn a_new_hash_goes_to_the_artifact_that_was_named() {
    let tmp = project("artifacts");
    let dir = tmp.path();
    write(&dir.join("one.txt"), "one\n");
    let file = dir.join("artifacts/a.yaml");
    // The longer id comes first, and its source is missing.
    let ten = entry("REQ-10", &source("gone.txt"));
    let two = entry("REQ-2", "");
    let flow = "    fields:\n      cited-source: {uri: ./one.txt, kind: file}  # note\n";
    let deep = "    fields:\n      cited-source:\n          uri: ./one.txt\n          kind: file\n";
    for one in [&source("one.txt"), flow, deep] {
        write(
            &file,
            &format!("artifacts:\n{ten}{}{two}", entry("REQ-1", one)),
        );
        rivet(dir, &["check", "sources", "--update", "--apply"]);
        let text = read(&file);
        assert!(text.starts_with(&format!("artifacts:\n{ten}")), "{text}");
        assert!(text.ends_with(&two), "{text}");
        assert!(
            !text.contains("note") || text.contains("}  # note\n"),
            "{text}"
        );
        // sha256 of "one\n"
        let hash = "2c8b08da5ce60398e1f19af0e5dccc744df274b826abe585eaba68c525434806";
        assert_eq!(text.matches(hash).count(), 1, "{text}");
        assert!(ok(dir, &["list"]).contains("3 artifacts"));
    }
}

// rivet: verifies REQ-004
#[test]
fn setting_a_field_in_braces_leaves_the_others_as_written() {
    let tmp = project("artifacts");
    let dir = tmp.path();
    let file = dir.join("artifacts/a.yaml");
    let fields = "    fields: {baseline: 1.10, upstream-ref: 0x10, d: 010}  # why\n";
    write(&file, &format!("artifacts:\n{}", entry("REQ-1", fields)));
    ok(dir, &["modify", "REQ-1", "--set-field", "priority=must"]);
    ok(dir, &["modify", "REQ-1", "--set-field", "baseline=a, b"]);
    let want =
        "    fields: {baseline: \"a, b\", upstream-ref: 0x10, d: 010, priority: must}  # why\n";
    assert_eq!(read(&file), format!("artifacts:\n{}", entry("REQ-1", want)));
}

// rivet: verifies REQ-004
#[test]
fn a_text_at_the_end_of_the_file_gets_no_line_break() {
    let tmp = project("artifacts");
    let dir = tmp.path();
    let file = dir.join("artifacts/a.yaml");
    let last = entry("REQ-2", "    description: |\n      last line");
    write(&file, &format!("artifacts:\n{}{last}", entry("REQ-1", "")));
    ok(dir, &["modify", "REQ-1", "--set-status", "approved"]);
    ok(dir, &["stamp", "REQ-1", "--created-by", "human"]);
    ok(dir, &["link", "REQ-1", "REQ-2", "--type", "derives-from"]);
    assert!(read(&file).ends_with(&last), "{}", read(&file));
    // Here a line has to go below the text.
    let before = read(&file);
    assert!(
        !rivet(dir, &["stamp", "REQ-2", "--created-by", "human"])
            .status
            .success()
    );
    assert_eq!(read(&file), before);
}

// rivet: verifies REQ-447
#[test]
fn shard_and_consolidate_move_the_lines() {
    let tmp = project("artifacts");
    let dir = tmp.path();
    let file = dir.join("artifacts/a.yaml");
    let one = entry(
        "REQ-1",
        "    release: v1.0\n    fields:\n      baseline: 1.10   # not 1.1\n",
    );
    let two = entry(
        "REQ-2",
        "    release: v1.0\n    description: |\n      # no comment\n\n      - id: REQ-3\n",
    );
    let text = format!("artifacts:\n  # reviewed by QA\n{one}\n  # the second\n{two}");
    write(&file, &text);
    write(&dir.join("artifacts/a.yaml.bak"), "my notes\n");
    ok(dir, &["shard", "artifacts/a.yaml"]);
    let part = |id: &str| read(&dir.join(format!("artifacts/a/{id}.yaml")));
    assert_eq!(
        part("REQ-1"),
        format!("artifacts:\n  # reviewed by QA\n{one}")
    );
    assert_eq!(part("REQ-2"), format!("artifacts:\n  # the second\n{two}"));
    assert_eq!(read(&dir.join("artifacts/a.yaml.bak")), "my notes\n");
    assert!(!dir.join("artifacts/a.yaml").exists());
    assert!(!dir.join("artifacts/a.yaml.bak2").exists());

    ok(dir, &["consolidate", "artifacts/a", "--release", "v1.0"]);
    let pack = read(&dir.join("artifacts/a/v1.0.yaml"));
    for lines in [&one, &two, "  # reviewed by QA\n", "  # the second\n"] {
        assert!(pack.contains(lines), "{pack}");
    }
    assert_eq!(
        std::fs::read_dir(dir.join("artifacts/a")).unwrap().count(),
        1
    );

    // What fits in no new file stays in the old one, and the command says so.
    let shared = "artifacts:\n  - &x\n    id: REQ-7\n    type: requirement\n    title: &t seven\n  - id: REQ-8\n    type: requirement\n    title: *t\n";
    for text in [
        &format!("# licence\nartifacts:\n{}", entry("REQ-9", "")),
        shared,
    ] {
        let tmp = project("artifacts");
        let dir = tmp.path();
        write(&dir.join("artifacts/b.yaml"), text);
        let said = ok(dir, &["shard", "artifacts/b.yaml"]);
        assert!(said.contains("original kept"), "{said}");
        assert_eq!(&read(&dir.join("artifacts/b.yaml.bak")), text);
        if text == shared {
            assert!(read(&dir.join("artifacts/b/REQ-8.yaml")).contains("title: seven"));
        }
    }
}

/// `source` in `folder` and a migration to aspice of it.
fn migrated(folder: &str, text: &str) -> (tempfile::TempDir, Output) {
    let tmp = project(folder);
    write(&tmp.path().join(folder).join("r.yaml"), text);
    let out = rivet(tmp.path(), &["schema", "migrate", "aspice", "--apply"]);
    (tmp, out)
}

// rivet: verifies REQ-447
#[test]
fn aborting_a_migration_brings_every_file_back_and_deletes_none() {
    for folder in ["artifacts", "specs/req"] {
        let text = format!("artifacts:\n  # kept for audit\n{}", entry("REQ-1", ""));
        let (tmp, out) = migrated(folder, &text);
        let dir = tmp.path();
        assert!(out.status.success(), "{}", said(&out));
        let file = dir.join(folder).join("r.yaml");
        assert!(read(&file).contains("type: sw-req"));
        // Work since then: a file of its own, and a line in the migrated one.
        write(&dir.join(folder).join("mine.yaml"), "artifacts: []\n");
        write(&file, &format!("{}# my line\n", read(&file)));
        ok(dir, &["schema", "migrate", "aspice", "--abort"]);
        assert_eq!(read(&file), text, "{folder}");
        assert_eq!(read(&dir.join(folder).join("mine.yaml")), "artifacts: []\n");
        let kept = std::fs::read_dir(dir.join(".rivet/aborted")).unwrap();
        let kept = kept.map(|e| e.unwrap().path()).next().unwrap();
        assert!(read(&kept.join(folder).join("r.yaml")).ends_with("# my line\n"));
    }
}

// rivet: verifies REQ-447
#[test]
fn skipping_a_conflict_keeps_how_an_earlier_one_was_resolved() {
    let field = "    fields:\n      req-type: odd\n";
    let text = format!(
        "artifacts:\n{}{}",
        entry("REQ-1", field),
        entry("REQ-2", field)
    );
    let (tmp, out) = migrated("artifacts", &text);
    let dir = tmp.path();
    assert!(!out.status.success(), "{}", said(&out));
    let file = dir.join("artifacts/r.yaml");
    // Resolve the first conflict by hand.
    let marked = read(&file);
    let (head, rest) = marked.split_once("req-type: <<<<<<<").unwrap();
    let (_, tail) = rest.split_once(">>>>>>>\n").unwrap();
    write(&file, &format!("{head}req-type: safety\n{tail}"));
    rivet(dir, &["schema", "migrate", "aspice", "--continue"]);
    assert!(read(&file).contains("<<<<<<<"), "{}", read(&file));
    ok(dir, &["schema", "migrate", "aspice", "--skip"]);
    let text = read(&file);
    assert!(
        text.contains("req-type: safety") && text.contains("req-type: odd"),
        "{text}"
    );
    assert_eq!(text.matches("type: sw-req").count(), 1, "{text}");
    assert!(!text.contains("<<<<<<<"), "{text}");
}

// rivet: verifies REQ-004
#[test]
fn an_mcp_field_without_a_value_is_an_error() {
    let tmp = project("artifacts");
    let dir = tmp.path();
    let text = format!("artifacts:\n{}", entry("REQ-1", ""));
    write(&dir.join("artifacts/a.yaml"), &text);
    let mut mcp = Command::new(env!("CARGO_BIN_EXE_rivet"))
        .args(["mcp"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = mcp.stdin.take().unwrap();
    for line in [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"rivet_modify","arguments":{"id":"REQ-1","set_fields":["priority must"]}}}"#,
    ] {
        writeln!(stdin, "{line}").unwrap();
    }
    let mut answers = std::io::BufReader::new(mcp.stdout.take().unwrap());
    let mut line = String::new();
    while !line.contains("\"id\":2") {
        line.clear();
        assert!(std::io::BufRead::read_line(&mut answers, &mut line).unwrap() > 0);
    }
    drop(stdin);
    mcp.wait().unwrap();
    assert!(line.contains("not `key=value`"), "{line}");
    assert_eq!(read(&dir.join("artifacts/a.yaml")), text);
}

// rivet: verifies REQ-444
#[test]
#[cfg(unix)]
fn sync_is_not_led_astray_by_the_environment() {
    use std::os::unix::fs::PermissionsExt as _;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let git = |at: &Path, args: &[&str]| {
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.invalid"];
        let out = Command::new("git")
            .current_dir(at)
            .args(who)
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}: {}", said(&out));
    };
    let up = dir.join("up");
    let project = dir.join("project");
    write(&up.join("a.txt"), "one\n");
    write(&project.join("mine.txt"), "mine\n");
    for repo in [&up, &project] {
        git(repo, &["init", "-q", "-b", "main"]);
        git(repo, &["add", "."]);
        git(repo, &["commit", "-q", "-m", "c"]);
    }
    let config = format!(
        "project:\n  name: p\n  schemas: [common, dev]\nsources: []\nexternals:\n  up:\n    prefix: up\n    git: {}\n    ref: main\n",
        up.display()
    );
    write(&project.join("rivet.yaml"), &config);
    let ran = dir.join("ran");
    let program = dir.join("program");
    write(&program, &format!("#!/bin/sh\ntouch '{}'\n", ran.display()));
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let own = project.join(".git");
    let index = std::fs::read(own.join("index")).unwrap();
    for text in ["one\n", "two\n"] {
        if text == "two\n" {
            write(&up.join("a.txt"), text);
            git(&up, &["commit", "-qam", "two"]);
        }
        let out = Command::new(env!("CARGO_BIN_EXE_rivet"))
            .arg("-p")
            .arg(&project)
            .arg("sync")
            .env("GIT_DIR", &own)
            .env("GIT_COMMON_DIR", &own)
            .env("GIT_WORK_TREE", &project)
            .env("GIT_INDEX_FILE", own.join("index"))
            .env("GIT_CONFIG", own.join("config"))
            .env("GIT_SHALLOW_FILE", dir.join("none"))
            .env("GIT_EXTERNAL_DIFF", &program)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", said(&out));
        assert_eq!(read(&project.join(".rivet/repos/up/a.txt")), text);
        assert!(!ran.exists());
    }
    assert_eq!(std::fs::read(own.join("index")).unwrap(), index);
}

// rivet: verifies REQ-443
#[test]
fn a_migration_keeps_comments_and_the_way_a_value_is_written() {
    let text = format!(
        "# licence\nartifacts:\n  # reviewed by QA\n{}\n  # the second\n{}",
        entry(
            "REQ-1",
            "    fields:\n      baseline: 1.10   # not 1.1\n      priority: must\n    links:\n      - type: satisfies  # agreed\n        target: REQ-2\n"
        ),
        entry("REQ-2", "    fields: {mask: 0x1F, priority: must}\n")
    );
    let (tmp, out) = migrated("artifacts", &text);
    assert!(out.status.success(), "{}", said(&out));
    let new = read(&tmp.path().join("artifacts/r.yaml"));
    for kept in [
        "# licence\nartifacts:\n  # reviewed by QA\n",
        "baseline: 1.10   # not 1.1\n",
        "- type: derives-from  # agreed\n",
        "\n  # the second\n",
        "mask: 0x1F\n",
    ] {
        assert!(new.contains(kept), "{kept}\n{new}");
    }
    assert_eq!(new.matches("type: sw-req").count(), 2, "{new}");
}

// rivet: verifies REQ-443
#[test]
fn a_migration_that_cannot_do_one_file_changes_none() {
    let good = format!("artifacts:\n{}", entry("REQ-1", ""));
    for (bad, id) in [
        (
            entry("REQ-2", "    fields: {x: 1,\n      y: 2}\n"),
            "REQ-2 (line 2): its `fields: {…}` is on several lines",
        ),
        (
            "  - id: REQ-3\n    type:\n      requirement\n    title: t\n".to_string(),
            "REQ-3",
        ),
        // A conflict has to be written into the file later on.
        (
            entry("REQ-4", "    fields: {req-type: odd,\n      y: 2}\n"),
            "REQ-4",
        ),
    ] {
        let bad = format!("artifacts:\n{bad}");
        let tmp = project("artifacts");
        let dir = tmp.path();
        write(&dir.join("artifacts/a.yaml"), &good);
        write(&dir.join("artifacts/b.yaml"), &bad);
        let out = rivet(dir, &["schema", "migrate", "aspice", "--apply"]);
        assert!(!out.status.success(), "{}", said(&out));
        assert!(said(&out).contains(id), "{}", said(&out));
        assert!(said(&out).contains("nothing was changed"), "{}", said(&out));
        assert_eq!(read(&dir.join("artifacts/a.yaml")), good);
        assert_eq!(read(&dir.join("artifacts/b.yaml")), bad);
    }
}

// rivet: verifies REQ-443
#[test]
fn a_file_that_cannot_be_migrated_stays_as_it_was() {
    let recipe = "migration:\n  name: dev-to-aspice\n  source: { preset: dev }\n  \
                  target: { preset: aspice }\n  type-rewrites:\n    - from: requirement\n      \
                  to: sw-req\n      field-map:\n        prio: priority\n";
    for (text, said_so) in [
        (
            "# head\nartifacts: [{id: REQ-1, type: requirement, title: t}]\n",
            "(line 2): write the key at the left margin and each artifact on lines of its own",
        ),
        (
            "{\"artifacts\": [{\"id\": \"REQ-1\", \"type\": \"requirement\", \"title\": \"t\"}]}",
            "(line 1): write the key at the left margin and each artifact on lines of its own",
        ),
        (
            "  artifacts:\n    - id: REQ-1\n      type: requirement\n      title: t\n",
            "(line 1): write the key at the left margin and each artifact on lines of its own",
        ),
        (
            "artifacts:\n  - id: REQ-1\n    type:\n      requirement\n    title: t\n",
            "REQ-1 (line 2): the text at `type` would not stay as it is. Write each value",
        ),
        (
            "artifacts:\n  - id: REQ-1\n    type: &t requirement\n    title: t\n  - id: REQ-2\n    type: *t\n    title: t\r\n",
            "without anchors",
        ),
        (
            "artifacts:\n  # one\n  - id: REQ-1\n    type: requirement\n    title: t\n    fields:\n      prio: must\n      priority: could\n",
            "REQ-1 (line 3): it has `prio` and `priority`, and both would be `priority`. Keep one",
        ),
    ] {
        let tmp = project("artifacts");
        let dir = tmp.path();
        write(&dir.join("schemas/migrations/dev-to-aspice.yaml"), recipe);
        write(&dir.join("artifacts/r.yaml"), text);
        let out = rivet(dir, &["schema", "migrate", "aspice", "--apply"]);
        assert!(!out.status.success(), "{text}: {}", said(&out));
        assert!(said(&out).contains(said_so), "{text}: {}", said(&out));
        assert!(
            said(&out).contains("r.yaml, nothing was changed"),
            "{}",
            said(&out)
        );
        assert_eq!(read(&dir.join("artifacts/r.yaml")), text);
    }
}

// rivet: verifies REQ-447
#[cfg(unix)]
#[test]
fn aborting_writes_only_into_the_project() {
    let text = format!("artifacts:\n{}", entry("REQ-1", ""));
    let outside = tempfile::tempdir().unwrap();
    write(&outside.path().join("r.yaml"), "theirs\n");
    let link = |from: &Path, to: &Path| std::os::unix::fs::symlink(from, to).unwrap();
    let find = |dir: &Path| {
        let all = std::fs::read_dir(dir.join(".rivet/migrations")).unwrap();
        all.map(|e| e.unwrap().path())
            .next()
            .unwrap()
            .join("snapshot")
    };
    for case in [
        "folder",
        "git",
        "link in the copy",
        "link to git",
        "migrations",
    ] {
        let (tmp, out) = migrated("artifacts", &text);
        let dir = tmp.path();
        assert!(out.status.success(), "{}", said(&out));
        let snapshot = find(dir);
        match case {
            "folder" => {
                std::fs::rename(dir.join("artifacts"), dir.join("away")).unwrap();
                link(outside.path(), &dir.join("artifacts"));
            }
            "git" => write(&snapshot.join(".GIT/hooks/post-commit"), "x\n"),
            // The link stays in the project, and leads into the folder of git.
            "link to git" => {
                write(&dir.join(".git/hooks/readme"), "x\n");
                link(Path::new("../.git/hooks"), &dir.join("artifacts/more"));
                write(&snapshot.join("artifacts/more/post-commit"), "x\n");
            }
            "migrations" => {
                let real = outside.path().join("migrations");
                std::fs::rename(dir.join(".rivet/migrations"), &real).unwrap();
                link(&real, &dir.join(".rivet/migrations"));
            }
            _ => link(outside.path(), &snapshot.join("more")),
        }
        let out = rivet(dir, &["schema", "migrate", "aspice", "--abort"]);
        assert!(!out.status.success(), "{case}: {}", said(&out));
        assert!(said(&out).contains("Nothing was changed"), "{}", said(&out));
        assert_eq!(read(&outside.path().join("r.yaml")), "theirs\n");
        assert!(!dir.join(".git/hooks/post-commit").exists(), "{case}");
        assert!(snapshot.exists(), "{case}");
    }
    // A copy that is there before anything was applied is not rivet's.
    let tmp = project("artifacts");
    let dir = tmp.path();
    write(&dir.join("artifacts/r.yaml"), &text);
    ok(dir, &["schema", "migrate", "aspice"]);
    write(&find(dir).join("rivet.yaml"), "x\n");
    let out = rivet(dir, &["schema", "migrate", "aspice", "--apply"]);
    assert!(!out.status.success(), "{}", said(&out));
    assert_eq!(read(&dir.join("artifacts/r.yaml")), text);
}

// rivet: verifies REQ-447
#[test]
fn a_plan_and_an_id_name_only_files_of_the_project() {
    // `--edit`, `--continue` and `--skip` take the file from the plan.
    let text = format!(
        "artifacts:\n{}",
        entry("REQ-1", "    fields:\n      req-type: odd\n")
    );
    let outside = tempfile::tempdir().unwrap();
    let theirs = outside.path().join("r.yaml");
    for flag in ["--edit", "--continue", "--skip"] {
        let (tmp, _) = migrated("artifacts", &text);
        let dir = tmp.path();
        assert!(read(&dir.join("artifacts/r.yaml")).contains("<<<<<<<"));
        write(&theirs, &text);
        let all = std::fs::read_dir(dir.join(".rivet/migrations")).unwrap();
        let plan = all
            .map(|e| e.unwrap().path().join("plan.yaml"))
            .next()
            .unwrap();
        let old = read(&plan);
        let lines = old
            .lines()
            .map(|line| match line.split_once("source_file:") {
                Some((indent, _)) => format!("{indent}source_file: {}\n", theirs.display()),
                None => format!("{line}\n"),
            });
        let new: String = lines.collect();
        assert_ne!(old, new);
        write(&plan, &new);
        let mut args = vec!["schema", "migrate", "aspice", flag];
        args.extend((flag == "--edit").then_some("REQ-1"));
        let out = rivet(dir, &args);
        assert!(!out.status.success(), "{flag}: {}", said(&out));
        assert!(
            said(&out).contains("outside of the project"),
            "{}",
            said(&out)
        );
        assert_eq!(read(&theirs), text, "{flag}");
    }

    for id in ["../../r", "/tmp/r", ".."] {
        let tmp = project("artifacts");
        let dir = tmp.path();
        let text = format!("artifacts:\n{}", entry(id, ""));
        write(&dir.join("artifacts/all.yaml"), &text);
        let out = rivet(dir, &["shard", "artifacts/all.yaml"]);
        assert!(!out.status.success(), "{id}: {}", said(&out));
        assert!(said(&out).contains("cannot be the name"), "{}", said(&out));
        assert_eq!(read(&dir.join("artifacts/all.yaml")), text);
        assert!(!dir.join("artifacts/all").exists() && !dir.join("r.yaml").exists());
    }
}

// rivet: verifies REQ-447
#[test]
fn an_id_or_a_link_does_not_lead_a_write_out_of_its_folder() {
    let export = |id: &str, format: &str| {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("a/b/p");
        let config = "project:\n  name: p\n  schemas: [common, dev, supply-chain]\nsources:\n  \
                      - path: artifacts\n    format: generic-yaml\n";
        write(&dir.join("rivet.yaml"), config);
        let fields = "    fields:\n      acceptance-criteria: [it works]\n";
        let id = id.replace("ROOT", tmp.path().to_str().unwrap());
        let text = format!("artifacts:\n{}", entry(&id, fields));
        write(&dir.join("artifacts/r.yaml"), &text);
        write(&tmp.path().join("out/keep"), "");
        let to = dir.join("to");
        let to = to.to_str().unwrap();
        let out = rivet(&dir, &["export", "--format", format, "--output", to]);
        let all = std::fs::read_dir(tmp.path().join("out")).unwrap().count();
        (out.status.success(), said(&out), all)
    };
    let cases = [
        ("html", "../../../../../out/x"),
        ("gherkin", "../../../../out/x"),
        // Dots become dashes in these names.
        ("zola", "ROOT/out/x"),
    ];
    for (format, id) in cases {
        let (good, said, files) = export(id, format);
        assert_eq!(files, 1, "{format} wrote outside: {said}");
        assert!(
            !good && said.contains("cannot be the name"),
            "{format}: {said}"
        );
        let (good, said, _) = export("REQ-1", format);
        assert!(good, "{format}: {said}");
    }

    // The name of the supplier is part of a path as well.
    let anchor = |id: &str, org: &str| {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        let config = "project:\n  name: p\n  schemas: [common, supply-chain]\nsources:\n  \
                      - path: artifacts\n    format: generic-yaml\n";
        write(&dir.join("rivet.yaml"), config);
        write(&dir.join("payload.txt"), "x\n");
        let text = format!(
            "artifacts:\n  - id: {id}\n    type: external-anchor\n    title: t\n    fields:\n      \
             source-of-truth: {{ org: '{org}', contract: '..' }}\n      \
             cited-source: {{ uri: ./payload.txt, kind: file }}\n"
        );
        write(&dir.join("artifacts/r.yaml"), &text);
        let out = rivet(&dir, &["supplier", "pull", id]);
        let outside = dir.join("ANCHOR-1.txt").exists() || tmp.path().join("x.txt").exists();
        (out.status.success(), said(&out), outside)
    };
    for (id, org) in [("ANCHOR-1", ".."), ("../../../../x", "acme")] {
        let (good, said, outside) = anchor(id, org);
        assert!(!good && !outside, "{id}: {said}");
        assert!(said.contains("Nothing was"), "{id}: {said}");
    }

    // The files that rivet keeps for itself are not written over a link.
    #[cfg(unix)]
    for (name, args) in [
        (
            ".rivet/convergence.json",
            &["validate", "--track-convergence"][..],
        ),
        (".rivet/agent-context.md", &["context"][..]),
    ] {
        let tmp = project("artifacts");
        let dir = tmp.path();
        write(
            &dir.join("artifacts/r.yaml"),
            &format!("artifacts:\n{}", entry("REQ-1", "")),
        );
        let outside = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.join(".rivet")).unwrap();
        std::os::unix::fs::symlink(outside.path().join("new"), dir.join(name)).unwrap();
        let out = rivet(dir, args);
        assert!(
            !outside.path().join("new").exists(),
            "{name}: {}",
            said(&out)
        );
        assert!(
            said(&out).contains("outside of the project"),
            "{}",
            said(&out)
        );
    }
}

// rivet: verifies REQ-447
#[test]
fn a_file_outside_of_the_project_is_read_but_not_changed() {
    let commands: &[&[&str]] = &[
        &["modify", "REQ-1", "--set-title", "new"],
        &[
            "link",
            "REQ-1",
            "--type",
            "derives-from",
            "--target",
            "REQ-2",
        ],
        &[
            "unlink",
            "REQ-2",
            "--type",
            "derives-from",
            "--target",
            "REQ-1",
        ],
        &["remove", "REQ-1", "--force"],
        &["stamp", "REQ-1", "--created-by", "human"],
        &["add", "--type", "requirement", "--title", "other"],
        &[
            "sql",
            "UPDATE artifacts SET status = 'approved' WHERE id = 'REQ-1'",
        ],
        &["check", "sources", "--update", "--apply"],
        &["batch", "batch.yaml"],
        &["schema", "migrate", "aspice", "--apply"],
    ];
    let link = "    links:\n      - type: derives-from\n        target: REQ-1\n";
    let text = format!(
        "artifacts:\n{}{}",
        entry("REQ-1", &source("f.txt")),
        entry("REQ-2", link)
    );
    for inside in [true, false] {
        for args in commands {
            let tmp = tempfile::tempdir().unwrap();
            let dir = tmp.path().join("p");
            let (folder, file) = match inside {
                true => ("artifacts", dir.join("artifacts/r.yaml")),
                false => ("../theirs", tmp.path().join("theirs/r.yaml")),
            };
            let config = read(&project(folder).path().join("rivet.yaml"));
            write(&dir.join("rivet.yaml"), &config);
            write(&dir.join("f.txt"), "x\n");
            let batch = "mutations:\n  - action: modify\n    id: REQ-1\n    set_title: new\n";
            write(&dir.join("batch.yaml"), batch);
            write(&file, &text);
            assert!(rivet(&dir, &["list"]).status.success());
            let args: Vec<String> = args
                .iter()
                .map(|arg| match *arg {
                    "batch.yaml" => dir.join(arg).to_str().unwrap().to_string(),
                    arg => arg.to_string(),
                })
                .collect();
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let out = rivet(&dir, &args);
            // Inside, the same command does its work.
            assert_eq!(read(&file) != text, inside, "{args:?}: {}", said(&out));
            // `check sources` reports the drift that it has just put right.
            let good = inside && args[0] != "check";
            assert_eq!(out.status.success(), good, "{args:?}: {}", said(&out));
            if !inside {
                assert!(
                    said(&out).contains("outside of the project"),
                    "{}",
                    said(&out)
                );
            }
        }
    }
}

// rivet: verifies REQ-447
#[cfg(unix)]
#[test]
fn an_edit_does_not_write_over_a_link_with_a_temporary_name() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    for args in [
        &["modify", "REQ-1", "--set-title", "new"][..],
        &["release", "move", "REQ-1", "v1"],
        &["batch", "b.yaml"],
    ] {
        let tmp = project("artifacts");
        let dir = tmp.path();
        let file = dir.join("artifacts/r.yaml");
        write(&file, &format!("artifacts:\n{}", entry("REQ-1", "")));
        let batch = "mutations:\n  - action: modify\n    id: REQ-1\n    set_title: new\n";
        write(&dir.join("b.yaml"), batch);
        std::fs::set_permissions(&file, PermissionsExt::from_mode(0o755)).unwrap();
        let outside = tempfile::tempdir().unwrap();
        let theirs = outside.path().join("theirs");
        write(&theirs, "marker\n");
        for name in ["r.yaml.rivet-tmp", "r.rivet-tmp", ".rivet-tmp"] {
            symlink(&theirs, dir.join("artifacts").join(name)).unwrap();
        }
        let mut c = Command::new(env!("CARGO_BIN_EXE_rivet"));
        let out = c.current_dir(dir).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", said(&out));
        assert_eq!(read(&theirs), "marker\n", "{args:?}");
        let text = read(&file);
        assert!(
            text.contains("title: new") || text.contains("release: v1"),
            "{text}"
        );
        let mode = file.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0, "{mode:o}");

        // A folder that takes no new file: an error, and the file as it was.
        let folder = dir.join("artifacts");
        std::fs::set_permissions(&folder, PermissionsExt::from_mode(0o555)).unwrap();
        let args: Vec<&str> = args
            .iter()
            .map(|a| if *a == "v1" { "v2" } else { *a })
            .collect();
        let args = args.iter().map(|a| if *a == "new" { "newer" } else { *a });
        write(&dir.join("b.yaml"), &batch.replace("new", "newer"));
        let mut c = Command::new(env!("CARGO_BIN_EXE_rivet"));
        let out = c.current_dir(dir).args(args).output().unwrap();
        std::fs::set_permissions(&folder, PermissionsExt::from_mode(0o755)).unwrap();
        assert!(!out.status.success(), "{}", said(&out));
        assert_eq!(read(&file), text);
    }
}

// rivet: verifies REQ-447
#[cfg(unix)]
#[test]
fn a_hook_is_put_aside_without_following_a_link() {
    let tmp = project("artifacts");
    let dir = tmp.path();
    write(&dir.join("artifacts/r.yaml"), "artifacts:\n");
    let git = Command::new("git")
        .args(["init", "-q"])
        .current_dir(dir)
        .status();
    assert!(git.unwrap().success());
    let outside = tempfile::tempdir().unwrap();
    let nothing = outside.path().join("nothing");
    write(&dir.join(".git/hooks/pre-commit"), "#!/bin/sh\n# mine\n");
    let prev = dir.join(".git/hooks/pre-commit.prev");
    std::os::unix::fs::symlink(&nothing, &prev).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_rivet"));
    let out = c
        .current_dir(dir)
        .args(["init", "--hooks"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", said(&out));
    assert!(!nothing.exists());
    assert_eq!(read(&prev), "#!/bin/sh\n# mine\n");
}

// rivet: verifies REQ-447
#[cfg(unix)]
#[test]
fn an_export_looks_only_at_the_paths_that_it_writes() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let tmp = project("artifacts");
    let dir = tmp.path();
    let artifacts = format!("artifacts:\n{}", entry("REQ-1", ""));
    write(&dir.join("artifacts/r.yaml"), &artifacts);
    let up = tempfile::tempdir().unwrap();
    std::fs::copy(dir.join("rivet.yaml"), up.path().join("rivet.yaml")).unwrap();
    write(&up.path().join("artifacts/r.yaml"), &artifacts);
    let config = read(&dir.join("rivet.yaml"));
    let path = up.path().display();
    let config = format!("{config}externals:\n  up:\n    path: {path}\n    prefix: up\n");
    write(&dir.join("rivet.yaml"), &config);
    ok(dir, &["sync", "--local"]);
    assert!(dir.join(".rivet/repos/up").is_symlink());
    // A link that no page is written to, and a folder that nobody may read.
    symlink("../../elsewhere", dir.join("artifacts/note.md")).unwrap();
    let locked = dir.join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::set_permissions(&locked, PermissionsExt::from_mode(0o000)).unwrap();
    let export = |format: &str| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_rivet"));
        let c = c.current_dir(dir).args(["export", "--format", format]);
        c.args(["--output", "."]).output().unwrap()
    };
    let outs = ["html", "zola", "gherkin"].map(export);
    std::fs::set_permissions(&locked, PermissionsExt::from_mode(0o755)).unwrap();
    for out in outs {
        assert!(out.status.success(), "{}", said(&out));
    }
    assert!(dir.join("index.html").is_file());
}

// rivet: verifies REQ-443
#[test]
fn an_item_taken_out_of_a_list_stays_with_the_list() {
    let recipe = |policy: &str| {
        format!(
            "migration:\n  name: dev-to-aspice\n  source: {{ preset: dev }}\n  target: {{ preset: aspice }}\n  \
             type-rewrites:\n    - from: requirement\n      to: sw-req\n  policies:\n    unmapped-fields: {policy}\n"
        )
    };
    let fields = "    fields:\n      priority: must\n      verification-criteria:\n      - bench test\n      # - road test\n";
    for policy in ["keep-as-orphan", "drop"] {
        let tmp = project("artifacts");
        let dir = tmp.path();
        write(
            &dir.join("schemas/migrations/dev-to-aspice.yaml"),
            &recipe(policy),
        );
        let text = format!(
            "artifacts:\n{}      category: functional\n",
            entry("REQ-1", fields)
        );
        write(&dir.join("artifacts/r.yaml"), &text);
        ok(dir, &["schema", "migrate", "aspice", "--apply"]);
        let now = read(&dir.join("artifacts/r.yaml"));
        assert!(now.contains(fields), "{policy}: {now}");
        assert_eq!(now.contains("category"), policy != "drop", "{now}");
    }
}

// rivet: verifies REQ-447
#[cfg(unix)]
#[test]
fn an_export_does_not_follow_a_link_that_came_with_the_project() {
    for (format, link) in [
        ("html", "dist"),
        ("html", "dist/_assets"),
        ("html", "dist/index.html"),
        ("gherkin", "features"),
        ("zola", "content/rivet"),
        ("zola", "data/rivet/stats.json"),
        ("zola", "templates/taxonomy_list.html"),
    ] {
        let tmp = project("artifacts");
        let dir = tmp.path();
        let fields = "    fields:\n      acceptance-criteria: [it works]\n";
        write(
            &dir.join("artifacts/r.yaml"),
            &format!("artifacts:\n{}", entry("REQ-1", fields)),
        );
        let outside = tempfile::tempdir().unwrap();
        let theirs = outside.path().join("to");
        if !link.ends_with("json") && !link.ends_with("html") {
            std::fs::create_dir(&theirs).unwrap();
        }
        std::fs::create_dir_all(dir.join(link).parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&theirs, dir.join(link)).unwrap();
        let mut c = Command::new(env!("CARGO_BIN_EXE_rivet"));
        let out = c
            .current_dir(dir)
            .args(["export", "--format", format])
            .output()
            .unwrap();
        assert!(!out.status.success(), "{link}: {}", said(&out));
        let empty = || std::fs::read_dir(&theirs).unwrap().next().is_none();
        assert!(!theirs.exists() || (theirs.is_dir() && empty()), "{link}");
    }
}

// rivet: verifies REQ-442
#[test]
fn a_conflict_does_not_take_a_comment_below_its_value() {
    let apply = |value: &str| {
        let tmp = project("artifacts");
        let file = tmp.path().join("artifacts/a.yaml");
        let fields = format!("    fields:\n      req-type: {value}\n      priority: must\n");
        let text = format!(
            "artifacts:\n{}{}",
            entry("REQ-0", ""),
            entry("REQ-1", &fields)
        );
        write(&file, &text);
        let out = rivet(tmp.path(), &["schema", "migrate", "aspice", "--apply"]);
        (text, read(&file), said(&out))
    };
    for value in [
        "odd  # agreed with Bob,\n                     # see minutes",
        "odd\n        # see minutes",
        "|\n        odd # one",
    ] {
        let (before, after, said) = apply(value);
        assert_eq!(after, before, "{value}: {said}");
        for part in [
            "a.yaml line 6",
            "nothing was changed",
            "`req-type` goes on below",
        ] {
            assert!(said.contains(part), "{value}: no {part}: {said}");
        }
    }
    // A comment on the line of the value stays in the markers.
    for value in ["odd  # agreed", "odd\n        and more"] {
        let (_, after, said) = apply(value);
        assert!(after.contains("<<<<<<<"), "{value}: {said}");
        assert_eq!(after.contains("# agreed"), value.contains('#'), "{after}");
    }
}

/// The lines of the markers replaced by `safety`.
fn solved(text: &str) -> String {
    let (before, rest) = text.split_once("<<<<<<<").unwrap();
    let (_, after) = rest.split_once(">>>>>>>").unwrap();
    format!("{before}safety\n{}", after.split_once('\n').unwrap().1)
}

// rivet: verifies REQ-442
#[test]
fn a_conflict_that_cannot_be_opened_names_the_way_out() {
    let odd = "    fields:\n      req-type: odd\n";
    let new = |id: &str, value: &str| {
        let fields = format!("    fields:\n{value}");
        entry(id, &fields).replace("type: requirement", "type: sw-req")
    };
    for (step, id) in [
        ("--continue", "REQ-2"),
        ("--skip", "REQ-2"),
        ("--skip", "S$(x)"),
    ] {
        let tmp = project("artifacts");
        let dir = tmp.path();
        let file = dir.join("artifacts/a.yaml");
        let text = format!("artifacts:\n{}{}", entry("REQ-1", odd), entry(id, odd));
        write(&file, &text);
        let migrate = |step: &str| {
            let out = rivet(dir, &["schema", "migrate", "aspice", step]);
            (out.status.success(), said(&out))
        };
        assert!(migrate("--apply").1.contains("CONFLICT"));

        // While the first is solved, the second gets a comment below its value.
        let mut text = read(&file);
        if step == "--continue" {
            text = solved(&text);
        }
        let at = text.rfind("req-type: odd\n").unwrap() + "req-type: odd\n".len();
        text.insert_str(at, "        # ask Bob\n");
        write(&file, &text);
        let (good, message) = migrate(step);
        assert!(
            !good && message.contains("goes on below its line"),
            "{message}"
        );
        assert!(message.contains("aspice --abort`"), "{message}");
        assert_eq!(read(&file).matches("# ask Bob").count(), 1, "{message}");

        // The command as it stands in the message.
        let (_, command) = message.split_once("then run `rivet ").unwrap();
        let command = command.split_once('`').unwrap().0;
        if id != "REQ-2" {
            assert_eq!(command, "schema migrate aspice --edit <ID>", "{message}");
            continue;
        }
        assert_eq!(command, "schema migrate aspice --edit REQ-2", "{message}");
        let text = read(&file).replace("        # ask Bob\n", "");
        let value = "      req-type: odd\n";
        let (before, after) = text.rsplit_once(value).unwrap();
        write(&file, &format!("{before}      # ask Bob\n{value}{after}"));
        ok(dir, &command.split(' ').collect::<Vec<_>>());
        write(&file, &solved(&read(&file)));
        let (good, said) = migrate("--continue");
        assert!(good && said.contains("COMPLETE"), "{said}");
        let (good, said) = migrate("--finish");
        assert!(good, "{said}");

        let first = match step {
            "--continue" => new("REQ-1", "      req-type: safety\n"),
            _ => entry("REQ-1", odd),
        };
        let second = new("REQ-2", "      # ask Bob\n      req-type: safety\n");
        assert_eq!(
            read(&file),
            format!("artifacts:\n{first}{second}"),
            "{step}"
        );
    }
}

// rivet: verifies REQ-442
#[test]
fn init_leaves_files_that_are_there() {
    let files = ["artifacts/requirements.yaml", "docs/getting-started.md"];
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("p");
    for file in files {
        write(&dir.join(file), "# mine\n");
    }
    let out = rivet(&dir, &["init", "--dir", dir.to_str().unwrap()]);
    let text = said(&out);
    assert!(out.status.success(), "{text}");
    assert!(dir.join("rivet.yaml").exists());
    let last = text.lines().find(|line| line.starts_with("Not written"));
    for file in files {
        assert_eq!(read(&dir.join(file)), "# mine\n", "{file}: {text}");
        let kept = |line: &str| line.starts_with("  kept") && line.contains(file);
        assert!(text.lines().any(kept), "{file}: {text}");
        assert!(last.is_some_and(|line| line.contains(file)), "{text}");
    }

    // In an empty folder both are written, and nothing is said.
    let dir = tmp.path().join("new");
    std::fs::create_dir(&dir).unwrap();
    let text = said(&rivet(&dir, &["init", "--dir", dir.to_str().unwrap()]));
    assert!(files.iter().all(|file| dir.join(file).exists()), "{text}");
    assert!(
        !text.contains("kept") && !text.contains("Not written"),
        "{text}"
    );
}
