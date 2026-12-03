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
`provenance`; status and links are covered. `judge-sha256` is the judging
script's bytes.

From then on `rivet validate` reports `experiment-frozen` errors when:

- the tag is not a tag: only the exact ref `refs/tags/<tag>` counts, so a
  branch of that name, or a branch or tag spelled `refs/tags/<tag>`, does
  not;
- the card in the working tree, or the card as committed at the tag, does
  not match `card-sha256` (the card was edited after freezing);
- the `frozen` block differs from the one at the tag;
- the card was already frozen in any parent of the tag commit (a merge's
  side parent included), so the tag is not
  on the freeze commit (it was moved one commit later, or the card
  re-frozen in the next commit);
- any tag records an earlier freeze of the card (the card as committed at
  that tag carries a `frozen` block naming it) that the card no longer
  carries: its `frozen` block was removed, or it was frozen again under a
  new tag. This check runs for unfrozen cards too;
- the judge script at the tag or in the working tree does not match
  `judge-sha256`;
- a `held-out` file does not match its `sha256`.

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

`rivet validate` reports `experiment-verdict` errors when the card it judges
is not frozen, when `run-commit` is not the full sha of a commit (`HEAD`, a tag name
or a short sha would name another commit once history moves, and an
annotated tag's object sha is not a commit), when it is not
the commit of the card's tag (only runs from the tag count), and when the judge output or an evidence file is
missing or does not match its sha256.

## What this does not check

- rivet cannot prove that the `verdict` field was copied from the judge
  output rather than typed. A project that needs that re-runs the judge in
  its own CI and compares.
- The arms' config files are not hashed by the card; they are fixed by the
  tag, since runs must come from the tag's commit.
- Who read a held-out file, and when, is not visible to rivet; only the
  file's integrity is checked.
- An earlier freeze is found through the tags that exist in the local
  clone, at the card's current file path and id. A deleted tag, a tag
  re-pointed with `git tag -f`, or a card moved to another file or given
  another id hides it. Push signed tags, so that a deleted or moved tag is
  visible
  on the remote.
- The checks run in `rivet validate` on the command line. They need git and
  the tag in the local clone; a missing tag is an error, not a skip.
