# Experiment cards: pre-registered, frozen at a tag, judged by a script

The `experiment` schema (#1385) gives experiments one shape. Add it to
`rivet.yaml`:

```yaml
project:
  schemas: [common, dev, experiment]
```

rivet stores and checks experiment cards. It does not run experiments, seeds
or the judging script.

## The card

An `experiment-card` is written before the experiment runs:

```yaml
- id: EXP-1
  type: experiment-card
  title: Does the cache help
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
    held-out: {path: data/held-out.csv, sha256: "<sha256>", open-after: after-verdict}
    judge: {path: tools/judge.sh}
  links:
    - type: informs
      target: REQ-1
```

`rivet validate` reports an `experiment-card` error when the question,
prediction, kill rule, acceptance rule or metric is missing or empty, when
fewer than two arms are listed, when no integer seed is listed, or when the
judge path is missing.

## Freezing

```sh
rivet experiment freeze EXP-1 --tag exp-1
git commit -S -m "experiment: freeze EXP-1" -- artifacts/experiments.yaml
git tag -s exp-1 -m "experiment EXP-1"
```

`freeze` refuses a card that is incomplete, already frozen, frozen at an
existing tag before (even if its `frozen` block was since removed), or whose
tag already exists. It sets `status: approved` and writes

```yaml
frozen: {tag: "exp-1", card-sha256: "<sha256>", judge-sha256: "<sha256>"}
```

`card-sha256` covers the whole card except the `frozen` field and
`provenance`; status and links are covered. Field values are hashed in a
typed encoding, so `null`, `~`, `.inf`, `-.inf`, `.nan`, `1`, `1.0` and
`'1'` all hash differently, and a key of any type is hashed as written. `judge-sha256` is the judging
script's bytes with line endings read as LF, so a checkout with
`core.autocrlf` matches. A card or verdict id may not contain `:`, which
marks an external artifact.

From then on `rivet validate` reports `experiment-frozen` errors when:

- the tag is not a tag: only a ref stored exactly as `refs/tags/<tag>`
  counts, so a branch of that name, a ref spelled `refs/tags/<tag>`, a tag
  differing only in case, or a symbolic ref does not;
- the card in the working tree, or the card as committed at the tag, does
  not match `card-sha256` (the card was edited after freezing);
- the `frozen` block differs from the one at the tag, or holds a key other
  than `tag`, `card-sha256` and `judge-sha256`;
- the card was already frozen in any parent of the tag commit (a merge's
  side parent included, in whatever file of the sources it sat there; a
  parent whose files under the sources do not parse is an error, since a
  freeze there could not be seen), so the tag is not on the freeze commit (it was
  moved one commit later, or the card re-frozen in the next commit);
- a freeze that any tag records is no longer in place: at every tag, rivet
  lists the whole tree once and parses the files the loader would load from
  the project's card sources there (generic-yaml and stpa-yaml, the loaders
  that read an `artifacts:` list; today's, and those of every
  `rivet.yaml` at the project's current path or with the project's name,
  read as the loader reads it and named in any case, so moving the sources
  or the whole project does not hide a freeze; a linked `rivet.yaml` is
  read through its link, an absolute source path or link target is read
  under the repository (outside it, it is an error), a tag whose tree
  holds no `rivet.yaml` at all is read whole, symbolic links under the sources
  are followed to their targets, `..` in a source path is resolved, a
  numeric path is read as its text, and paths are compared ignoring case,
  as a case-insensitive filesystem loads them, and a non-ASCII name in
  either Unicode normalization). Each card there whose `frozen` block names that
  tag must still exist, still be an `experiment-card`, and still carry
  exactly that `frozen` block. So a removed `frozen` block, a second freeze
  under a new tag, a changed type, a changed id and a removed card all fail.
  A `frozen` block that names the tag but is malformed (an extra key, a
  missing digest) still counts as a freeze there.
  Each file's `artifacts:` list is read, whatever other sections an
  stpa-yaml file holds beside it; YAML without that list (`bindings.yaml`,
  `feature-model.yaml`, a near-miss `requirements:` key) is skipped, as the
  loader skips it, and so is a file with neither the text `frozen` nor a backslash,
  which cannot hold a `frozen` key; a malformed artifact file at a tag, or a
  repository git cannot read, is an error, since a freeze could not be
  checked, and `freeze` refuses until it is resolved. A frozen card in a
  shallow clone is an error too, since the history stops before the
  commits its tag is checked against: a CI checkout of a project with
  frozen cards needs the full history (for actions/checkout,
  `fetch-depth: 0`). Git runs without
  replace objects or grafts, so neither `git replace` nor
  `.git/info/grafts` changes what a tag shows or where it sits. This
  scan runs only when the project uses experiments (`rivet.yaml` names the
  `experiment` schema, the loaded schema declares either experiment type,
  or one of the project's own artifacts has one; an external's cards do
  not count) and validates the whole project (not a variant view, nor a `--baseline` that
  selects part of it; an unknown baseline name selects the whole project,
  so the scan runs); each
  tagged commit costs one tree listing, and each distinct file version is
  parsed once;
- a card sets `judge` or `held-out` under `fields-per-variant` (both are
  checked from the default fields only);
- the judge script at the tag or in the working tree does not match
  `judge-sha256` (a linked judge is read through its link in both);
- an experiment card is loaded from a source that is not generic-yaml or
  stpa-yaml (reqif, aadl, needs-json, wasm; a reqif artifact, which has
  no source file, is this project's even when its id has a declared
  external prefix), where freezes are not scanned
  (an `experiment-card` error); `freeze` refuses such a card;
- a `held-out` file does not match its `sha256` (either the file's own or
  that of its text with CRLF read as LF, as a `core.autocrlf` checkout
  writes it; the same holds for a verdict's files);
- `project.name` is empty (a project is found at earlier tags by its
  path or its name, so a project with no name that moves would lose its
  freezes); `freeze` refuses it too;
- a card has more than one entry in its file (overlapping sources would
  load one of them without a duplicate-id error), or more than one entry
  in the project as loaded at its tag;
- a tag holds a copy of a card whose `frozen` block names another tag,
  and that copy is not the freeze that tag records (the block differs, or
  the card no longer matches the recorded digest), or names a tag that
  records no such freeze (only an `experiment-card` entry records a
  freeze or counts as a copy: another artifact with a `frozen` field is
  neither);
- a tag whose commit comes after a freeze's tag holds that card in any
  other form than the freeze (block removed or renamed, card edited, or a
  second entry for it, in the same file or in another file of its card
  sources), or its card sources do not hold the card at all (removed,
  moved to another kind of source, or no card source file left);
  a tag whose history holds a commit whose copy of a file that held the
  freeze at its tag holds the card with the recorded frozen block (the
  freeze reached it by a squash or a rebase) also comes after it, unless
  the freeze's tag descends from it, and is checked the same way, wherever
  the card sits at that tag; a tag from before the freeze may hold the draft, and a tag git cannot
  place before or after it (one naming a tree) is reported when it holds
  the card in any other form than the freeze;
- a frozen card is not found at its tag through the `rivet.yaml` committed
  there alone (the freeze commit left out the config change that names the
  card's source), since such a freeze is lost once the sources move;
  `freeze` refuses a card without a description or an `informs` link (it
  sets the card approved, and adding either later would edit it), a tag
  name that clashes with an existing tag's path (`exp/1` beside `exp`),
  and refuses
  while `rivet.yaml` or the judge is not committed as it is (the judge at HEAD, read through links, must match the digest it
  writes);
- `rivet.yaml` (or the file it links to) is not committed while the
  repository has tags: older tags are read through the config committed
  with them; at a tag, a `rivet.yaml` link that cannot be followed within
  the repository is an error too (link it by a relative path).

A freeze that is not committed yet only warns that its tag does not exist,
so the pre-commit hook lets the freeze commit through; once the freeze is
committed, a missing tag is an error. A freeze either card loader reads at
a tag is recorded. At its tag the project is loaded the way `rivet validate` loads it: the
tag's tree is written to a temporary directory from git's raw blobs (no
filter such as LFS runs, nothing is fetched, the repository is not
touched; an absolute source path or link target under the repository is
read in that copy, and a link out of it is not followed), and its
`rivet.yaml`, schemas (git runs with `GIT_NO_LAZY_FETCH`, so a partial
clone fetches nothing and a missing object is an error; schemas come from
the schemas directory this run uses, so
`--schemas` applies; a schema the project has since removed is read from
the copy committed with the tag) and every source are read by rivet's own loaders.
The copy, one per tagged commit with frozen cards, is readable by its
owner only and removed when validate finishes; a validate that is killed
leaves it behind in the temp directory. The card must be there exactly once, in every source
format, and match its digest and frozen block. A tag whose `rivet.yaml`
does not load, or holds none where the project is, is an error. Only
a tag of that name blocks `freeze`; a branch of that name does not, and a
name git itself refuses (`x.lock`, `a//b`) is refused.

A frozen card is never edited or re-frozen. A follow-up, for example adding
a seed after an inconclusive verdict, is a new card with a `supersedes` link
to the old one. `supersedes` must name a frozen card.

## The verdict

```yaml
- id: VERD-1
  type: experiment-verdict
  title: cache verdict
  fields:
    verdict: keep            # keep | tie | inconclusive | invalid
    run-commit: "<full commit sha the runs were made from>"
    judge-output: {path: runs/exp-1/judge.out, sha256: "<sha256>"}
    evidence:
      - {path: runs/exp-1/base-1.json, sha256: "<sha256>"}
      - {path: runs/exp-1/cache-1.json, sha256: "<sha256>"}
  links:
    - type: judges
      target: EXP-1
```

A verdict's `verdict`, `run-commit`, `judge-output` and `evidence` do not
vary by variant (`fields-per-variant` may not set them).
`rivet validate` reports `experiment-verdict` errors when it judges no card
or more than one, when the card it judges is not frozen, when `run-commit` is not the full sha of a commit (`HEAD`, a
tag name or a short sha would name another commit once history moves, and an
annotated tag's object sha is not a commit), when it is not the commit of
the card's tag (only runs from the tag count), and when the judge output or
an evidence file is missing or does not match its sha256. These checks do
not rest on the schema: a project schema on disk that makes `judges` or
`judge-output` optional, or that drops the `experiment-card` type, does not
let a verdict without them, or one judging something other than a card of
this project, pass.

## What this does not check

- rivet cannot prove that the `verdict` field was copied from the judge
  output rather than typed. A project that needs that re-runs the judge in
  its own CI and compares.
- The arms' config files are not hashed by the card; they are fixed by the
  tag, since runs must come from the tag's commit.
- Who read a held-out file, and when, is not visible to rivet; only the
  file's integrity is checked.
- Removing the `experiment` schema from the project removes the card types
  and these checks with them, and `rivet validate --structural` hides them,
  as it hides every rule that is not structural.
- A card of a declared external (`prefix:ID`, loaded from that project) is
  its own project's to check; a verdict judging it, or a card superseding
  it, is an error here, since it is not frozen in this repository.
- rivet reads the tag refs of the local clone, so a clone without the tags
  has nothing recorded to check. Deleting a tag,
  re-pointing it with `git tag -f`, or rewriting tag refs by hand hides the
  freeze it recorded.
- A project is found at a tag by its path or its `project.name`: once it
  has both been renamed and moved (in one change or several), its earlier
  freezes are hidden. Push signed tags, so that the remote keeps the record.
- An artifact file under the sources that did not parse at an old tag
  stays an error once the experiment schema is loaded, even if it was
  fixed later, since a freeze in it could not be checked: adopting
  experiments in a repository with such a tag needs that file fixed at a
  new tag and the old tag removed from the local clone.
- A project that takes over another project's former path reads that
  project's freezes at its old tags, as its own.
- Project names are unique within a repository: two projects with the
  same `project.name` read each other's freezes, since a project is found
  at a tag by its path or its name.
- git must be able to read the repository: where it refuses one (a CI
  container that does not list it in `safe.directory`), validate fails
  rather than skip the checks.
- The digests cover the card as rivet loads it. Text no loader reads,
  such as a duplicate key that a later one overrides, or a top-level key
  that `fields:` overrides, can still change on a frozen card. A judge
  script should read the card through rivet (`rivet get <id> --format
  json`), not by parsing the YAML itself.
- A card written with `provenance.created-by: ai-assisted` warns after it
  is frozen until it is marked reviewed; `rivet stamp <id> --reviewed-by
  <who>` does that without touching the digest, which leaves provenance out.
- A project-local schema that moves `experiment-card` into a custom YAML
  section is not supported: cards live in an `artifacts:` list, and
  `freeze` refuses a card anywhere else.
- A freeze is a record once it is tagged. A frozen block that was
  committed but never tagged can be withdrawn and the card frozen again;
  tag the freeze commit right away, as `freeze` prints.
- A frozen card stays in the file it was frozen in: at the tag it is read
  from its current path, so moving it to another file fails validate.
- The checks run in `rivet validate` on the command line. They need git and
  the tag in the local clone; a missing tag is an error, not a skip.
