window.BENCHMARK_DATA = {
  "lastUpdate": 1796244319200,
  "repoUrl": "https://github.com/pulseengine/rivet",
  "entries": {
    "Rivet Criterion Benchmarks": [
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "63549b5335397209854c8411c2facc33aa93293d",
          "message": "feat(schema): allowed-values-severity, list values checked item by item; 0.43.0 (REQ-418) (#1286)\n\n* feat(schema): allowed-values-severity, and list values checked item by item\n\nA project schema can add `serves` to `feature` with the North Star\nobjective ids it accepts, but a value outside `allowed-values` was only a\nwarning, and a list such as `serves: [O1, O9]` was never compared at all.\n\nA field may now set `allowed-values-severity: error` (or info/warning;\nabsent stays warning). A sequence value is checked item by item in the\ndefault view and in variant overlays, through one helper that both checks\nshare. Messages for scalar values are unchanged.\n\nImplements: REQ-418\nVerifies: REQ-418\nRefs: FEAT-005\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* build: rivet 0.43.0; FieldDef is non_exhaustive\n\ncargo-semver-checks failed #1286 on constructible_struct_adds_field:\nthe new public FieldDef.allowed_values_severity breaks exhaustive struct\nliterals outside rivet-core. The owner chose (relayed by pulseengine.eu,\nanswering notice 20261118T140646-29fe14) to take the break as 0.43.0 and\nto mark FieldDef #[non_exhaustive] so later field keys are not breaks.\n\nVersion moves in Cargo.toml, both lockfiles and vscode-rivet; the\nCHANGELOG cut and the tag stay with release prep.\n\nImplements: REQ-418\nRefs: FEAT-005\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-18T20:55:08Z",
          "tree_id": "96c1cd7bd5b0c3cc047a318ff46b97ca35358835",
          "url": "https://github.com/pulseengine/rivet/commit/63549b5335397209854c8411c2facc33aa93293d"
        },
        "date": 1795058247361,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 87126,
            "range": "± 2083",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 928978,
            "range": "± 21617",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 19338607,
            "range": "± 1792132",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 2292,
            "range": "± 33",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 25152,
            "range": "± 701",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 431637,
            "range": "± 9378",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 95,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 95,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 97,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2594749,
            "range": "± 44812",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 175307,
            "range": "± 3926",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1973876,
            "range": "± 38218",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 39263687,
            "range": "± 3625127",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 792442,
            "range": "± 10828",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 20317576,
            "range": "± 427072",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1426730298,
            "range": "± 26278721",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 4532,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 65340,
            "range": "± 964",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 942466,
            "range": "± 28784",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 62751,
            "range": "± 812",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 719651,
            "range": "± 5098",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 9658975,
            "range": "± 852412",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 1276,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 15577,
            "range": "± 445",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 383063,
            "range": "± 3195",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 29763,
            "range": "± 1062",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 182560,
            "range": "± 1009",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1660146,
            "range": "± 51416",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "94ad77d67a62778880be6aa290b64d9b000dda19",
          "message": "fix: blank lines between YAML block entries (#1289); refuse colliding environment names (#1290)\n\nYAML (#1289): a line holding only spaces between block entries failed\nwith `expected mapping key, found Some(Newline)` when its spaces reached\nthe entries' indentation, and a shallower one broke the next key's\nindentation. eat_trivia treated line-leading whitespace as indentation\neven when nothing followed it; a whitespace-only line is now blank. A\nblock scalar refuses a tab where its indentation goes (yaml-test-suite\nY79Y/000), which the old failure had covered by accident. The suite now\nmatches H2RW, DK95/04 and DK95/05: matched 159 -> 162, invalid rejected\n69 and invalid accepted 25 unchanged.\n\nimport-results (REQ-417): the environment goes into the results file\nname, and characters other than letters, digits, `-` and `_` were\nreplaced by `-`, so `hil bench` and `hil-bench` wrote the same file and\nthe second import overwrote the first. set_environment now refuses such\nnames and leaves the runs untouched. Found by the independent review of\nREQ-417 before verification.\n\nImplements: REQ-346, REQ-417\nVerifies: REQ-346, REQ-417\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-19T08:00:52Z",
          "tree_id": "b257549702f99556b9ed1c4afea3f4b1e1ae16c0",
          "url": "https://github.com/pulseengine/rivet/commit/94ad77d67a62778880be6aa290b64d9b000dda19"
        },
        "date": 1795086215147,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 68273,
            "range": "± 437",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 726946,
            "range": "± 5638",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 15499784,
            "range": "± 1493266",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1479,
            "range": "± 32",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 17965,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 276142,
            "range": "± 1197",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 75,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 75,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2022476,
            "range": "± 16327",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 130698,
            "range": "± 2993",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1502879,
            "range": "± 10487",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 28768583,
            "range": "± 3474843",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 588980,
            "range": "± 5514",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 14046293,
            "range": "± 244163",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 995422586,
            "range": "± 13349925",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3380,
            "range": "± 68",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 35349,
            "range": "± 462",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 638114,
            "range": "± 3484",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 45532,
            "range": "± 1827",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 520114,
            "range": "± 15186",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 7827361,
            "range": "± 870064",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 858,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11512,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 197442,
            "range": "± 2512",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 20510,
            "range": "± 276",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 120985,
            "range": "± 3984",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1111332,
            "range": "± 28116",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "593c0d325c66c2ffa622722bcacf6dda2ac02e6f",
          "message": "build(deps): quick-xml 0.42; keep the whole JUnit failure body (#1291)\n\nReplaces Dependabot's #1269 (root) and #1272 (/fuzz), which failed to\ncompile: in quick-xml 0.42 names are `&str` (no from_utf8) and\nBytesText has no decode(). junit.rs is the only consumer that breaks;\nreqif.rs reads through serde.\n\nMoving the text handling surfaced a defect already on main with 0.41: a\nfailure or error body was cut at its first entity (`expected a &lt; b`\nstored as `expected a`), because quick-xml reports an entity as a\nGeneralRef event and only the first Text event was kept, and\ntrim_text(true) dropped the spaces around it. The body is now an\nOption<String> that is Some inside a failure/error element and collects\nText, GeneralRef (char refs and the predefined entities; others kept as\nwritten) and CData, trimmed once when the element ends. The now-unused\nTextContext enum is removed.\n\ncargo-vet: the quick-xml exemption moves from 0.41.0 to 0.42.0\n(unaudited, as for the previous bumps).\n\nImplements: REQ-009\nVerifies: REQ-009\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-19T13:12:39Z",
          "tree_id": "bc1f6efd6856d6de6c2f1f3d39a18485fa314388",
          "url": "https://github.com/pulseengine/rivet/commit/593c0d325c66c2ffa622722bcacf6dda2ac02e6f"
        },
        "date": 1795109382433,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61609,
            "range": "± 272",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 731298,
            "range": "± 2078",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9534763,
            "range": "± 166047",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1240,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14402,
            "range": "± 35",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 303035,
            "range": "± 1320",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1983737,
            "range": "± 6069",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 123891,
            "range": "± 1839",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1500339,
            "range": "± 13768",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 20867241,
            "range": "± 164601",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 557547,
            "range": "± 1577",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12669477,
            "range": "± 47074",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 775204261,
            "range": "± 9082886",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2960,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31730,
            "range": "± 239",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 787477,
            "range": "± 5602",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 42342,
            "range": "± 179",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 467539,
            "range": "± 2312",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5745864,
            "range": "± 34987",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 620,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8368,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 276268,
            "range": "± 1388",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 20888,
            "range": "± 79",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 122873,
            "range": "± 826",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1090822,
            "range": "± 10961",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "f6c82f1c765b33972e544a472add4558c1587f2c",
          "message": "feat(cli): rivet review export — commit-pinned JSON snapshot of a release (REQ-416) (#1298)\n\n* feat(cli): rivet review export — commit-pinned JSON snapshot of a release\n\n`rivet review export --release vX [--since <ref>] [--format json]` emits\n{command, commit, release, since, count, artifacts[]} where each artifact\ncarries id, type, title, status, release, description, tags, fields,\nlinks and provenance. A dirty working tree (any porcelain entry,\nuntracked included) exits 1 naming every dirty path. `--since <ref>`\nloads the project at <ref> via the existing git-archive baseline loader\nand reports only added/removed/changed artifacts for vX, with\nchanged_fields on changed ones.\n\nShape is pinned by schemas/json/review-export-output.schema.json, a\ncontract test in json_output_contracts.rs, and documented as the\n`review-export` docs topic.\n\nCloses #1227\n\nImplements: REQ-416\nVerifies: REQ-416\nRefs: REQ-007\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjZqkpapN4wvGGZwHUo\n\n* feat(artifacts): FEAT-141 satisfies REQ-416 (rivet review export)\n\nThe traceability ratchet flagged REQ-416 (implemented) as new\nrequirement-coverage debt: no feature or design decision satisfied it.\nFEAT-141 records the review-export feature and closes the gap.\n\nRefs: REQ-416\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_01KEjmjZqkpapN4wvGGZwHUo\n\n* chore: carry #1232 onto current main\n\nCherry-picking #1232's two commits (from another session) onto main\nafter v0.42.2 put its CHANGELOG entry inside the released [0.42.2]\nsection and duplicated the [0.42.0] heading; the entry moves to\n[Unreleased] / Added. The review-export docs topic's example used\nv0.42.0, which docs check refuses now that the workspace is 0.43.0; it\nuses v0.43.0, and docs/reference is regenerated. requirements.yaml and\ncmd/mod.rs conflicts kept both sides: REQ-416 follows REQ-417/418, and\ncmd/mod.rs declares both review and supplier.\n\nRefs: REQ-416\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* chore: review export ships after v0.43.0\n\nv0.43.0 was cut without #1232 (owner decision 2026-11-19: review export\nwaits for v0.44.0). After rebasing onto the tag, the CHANGELOG entry\nlanded inside the released [0.43.0] section; it moves to [Unreleased],\nand REQ-416 moves from v0.43.0 to v0.44.0.\n\nRefs: REQ-416\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude <noreply@anthropic.com>",
          "timestamp": "2026-11-19T19:31:22Z",
          "tree_id": "09df22529ea43dd1dcd49a8b0baabf0f53caa912",
          "url": "https://github.com/pulseengine/rivet/commit/f6c82f1c765b33972e544a472add4558c1587f2c"
        },
        "date": 1795131237789,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 88453,
            "range": "± 3803",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 962565,
            "range": "± 14704",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 19389181,
            "range": "± 1304139",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1947,
            "range": "± 37",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 23901,
            "range": "± 129",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 373025,
            "range": "± 1333",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 97,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 97,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 97,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2606580,
            "range": "± 20487",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 161116,
            "range": "± 928",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1869572,
            "range": "± 28897",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 28337232,
            "range": "± 1338590",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 763850,
            "range": "± 3750",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 18005342,
            "range": "± 456685",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1204442969,
            "range": "± 22938233",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 4544,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 47202,
            "range": "± 386",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 822311,
            "range": "± 5157",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 64083,
            "range": "± 647",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 728824,
            "range": "± 4256",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 8824368,
            "range": "± 493455",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 1126,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 14440,
            "range": "± 269",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 265907,
            "range": "± 2519",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 27501,
            "range": "± 227",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 160351,
            "range": "± 2670",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1449153,
            "range": "± 40543",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "c72590770c07d6312db1ae019ac3c455e8d739f5",
          "message": "feat(check): rivet check trust-ledger, a shared shrink-only check for the trust-escape ledger (REQ-421) (#1301)\n\n* feat(check): rivet check trust-ledger compares proof escapes with a shared ledger format\n\nrivet check trust-ledger reads the four-field ledger (section, file, kind,\nname) agreed with spar in seam #1300 and scans the sources for Rocq\nAdmitted/Axiom/Parameter/Conjecture/Admit Obligations, Verus\nexternal_body/assume_specification/assume/admit, and every kani::assume\nas kind kani-assume (North Star O3 counts input-narrowing assumptions).\nIt fails on an escape the ledger lacks and on a stale row of a scanned\nkind; rows of other kinds (spar's kani-unwind=N and the like) are\ncounted, not compared. --base <ref> fails when the ledger gained a row\nsince the ref, --kernel compares coqchk -o axioms with the kernel rows,\nand --no-scan only parses, counts and applies --base for a ledger another\nrepo's detector owns.\n\nThe scan and comparison live in rivet-core/src/trust_ledger.rs with 16\nunit tests; the scanner builds the tokens it looks for with concat! so it\nfinds nothing in its own source (a test scans the module itself).\nrivet's ledger gains its 29 kani-assume rows; tools/ci/trust-ledger.py,\nstill the CI job, ignores them and passes.\n\nConfirmed with: 9 CLI tests in rivet-cli/tests/trust_ledger.rs; negative\ncontrols (dropping the stale check reddens the stale test; a literal\nmacro token reddens the self-scan test); cargo-mutants on the diff, 77\ncaught, 4 timeouts, 11 unviable, 5 missed, each then killed by a new\nunit test; full nextest suite 2811 passed; fmt and clippy -D warnings\nclean; rivet docs check PASS.\n\nImplements: REQ-421\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* chore: REQ-416 verified after an independent acceptance review\n\nA fresh-context reviewer (claude-opus-5-5, not a fork of the author)\nfound all 9 acceptance clauses of rivet review export met, from the\nsource and its own runs in throwaway repos; the review is recorded in\nthe artifact's independent-review field. rivet verify accepted the 6\nsource markers as evidence. Confirmed with rivet validate (PASS) and\nthe traceability ratchet (0 new findings).\n\nVerifies: REQ-416\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* test(check): trust-ledger CLI tests carry REQ-421 verify markers\n\nSix of the nine CLI tests cover REQ-421's clauses: counts by kind, a new\nescape, a stale row, carried foreign kinds, --base growth and shrink, and\n--no-scan. REQ-421 stays draft: replacing the compare half of\ntools/ci/trust-ledger.py in CI is a CI change and waits for the owner.\n\nVerifies: REQ-421\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-20T11:02:06Z",
          "tree_id": "bbd954cd1165cf015c39b551b549f6c0cf496af8",
          "url": "https://github.com/pulseengine/rivet/commit/c72590770c07d6312db1ae019ac3c455e8d739f5"
        },
        "date": 1795192596194,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 46462,
            "range": "± 723",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 552530,
            "range": "± 2204",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9204253,
            "range": "± 222973",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1030,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 12402,
            "range": "± 305",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 232047,
            "range": "± 989",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 46,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 46,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 46,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1537479,
            "range": "± 15089",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 108325,
            "range": "± 2862",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1221141,
            "range": "± 10758",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 16072932,
            "range": "± 189996",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 422799,
            "range": "± 4960",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 8789577,
            "range": "± 100084",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 557805216,
            "range": "± 3731117",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2557,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 25380,
            "range": "± 116",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 478660,
            "range": "± 6158",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 33945,
            "range": "± 89",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 364436,
            "range": "± 1524",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 4310186,
            "range": "± 59900",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 481,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 6991,
            "range": "± 375",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 124017,
            "range": "± 922",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 15455,
            "range": "± 550",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 86440,
            "range": "± 595",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 790945,
            "range": "± 6856",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "5512b3ff080922587d8dc3f4b7295da4b8495e0c",
          "message": "chore(plan): move 14 items out of v0.44.0 to v0.45.0 (owner-approved) (#1304)\n\nThe owner chose approve-all on notice 20261119T231817-1ad860 on 2026-11-20.\nMoved with rivet release move: REQ-333, REQ-335, REQ-300, REQ-336,\nREQ-379, REQ-059, REQ-394, REQ-380, REQ-247, REQ-332, REQ-392, REQ-377,\nREQ-360, REQ-296. v0.44.0 keeps 12 artifacts.\n\nThe notice said 15 items; the plan doc lists 14. REQ-378 is in v0.44.0\nscope and on neither the move list nor the keep list, so it stays until\nthe owner places it. The plan doc now records the approval and the move.\n\nRefs: REQ-419, REQ-420\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-20T15:14:00Z",
          "tree_id": "d49c58044204baf6d3a146114cc7f434c927b260",
          "url": "https://github.com/pulseengine/rivet/commit/5512b3ff080922587d8dc3f4b7295da4b8495e0c"
        },
        "date": 1795215973215,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61876,
            "range": "± 438",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 730505,
            "range": "± 3409",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10431760,
            "range": "± 302164",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1230,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14591,
            "range": "± 182",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 296403,
            "range": "± 1015",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2009372,
            "range": "± 9134",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 128661,
            "range": "± 655",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1543214,
            "range": "± 23053",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 26801619,
            "range": "± 1727197",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 538723,
            "range": "± 2100",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 11790024,
            "range": "± 77164",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 717812277,
            "range": "± 4764536",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2875,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31099,
            "range": "± 387",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 761937,
            "range": "± 2921",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 42471,
            "range": "± 138",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 465018,
            "range": "± 1326",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5732403,
            "range": "± 37254",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 604,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8534,
            "range": "± 127",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 287946,
            "range": "± 1513",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21582,
            "range": "± 81",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 126206,
            "range": "± 2467",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1123116,
            "range": "± 10919",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "95dc85e7b22774b8d8b34a24efee0f97d613f0a2",
          "message": "fix(deps): wasmtime-wasi 48.0.10 for RUSTSEC-2026-0587 (#1306)\n\n* fix(deps): wasmtime-wasi 48.0.10 for RUSTSEC-2026-0587\n\nRUSTSEC-2026-0587 (GHSA-f2pq-268w-886c): a WASI filesystem sandbox\nescape on Windows through a drive-prefixed path component, fixed in\nwasmtime-wasi 48.0.10. Cargo Deny fails every PR on it today (seen on\n#1303, job 136290033532).\n\nLockfile only: cargo update -p wasmtime-wasi --precise 48.0.10 moves 19\nwasmtime/wiggle crates 48.0.9 -> 48.0.10 and 13 cranelift/pulley crates\n0.135.9 -> 0.135.10, and drops windows-sys 0.59.0. wasmtime is behind\nrivet-core's optional `wasm` feature; release binaries build without it.\nConfirmed with cargo deny check advisories (ok) and cargo check -p\nrivet-core --features wasm.\n\nTrace: skip\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* chore(vet): import the wasmtime 48.0.10 trusted-publisher entries\n\ncargo vet failed on 32 crates (wasmtime, wiggle, pulley 48.0.10 and\ncranelift 0.135.10): imports.lock still listed the 48.0.9 publisher\nentries. Refreshed with `cargo vet`; the diff only moves those 32\nentries to the 2026-11-19 publish. `cargo vet --locked` now succeeds.\n\nTrace: skip\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-21T04:28:27Z",
          "tree_id": "920c74ba246a7170a3aa16e14de9c0bbdac08432",
          "url": "https://github.com/pulseengine/rivet/commit/95dc85e7b22774b8d8b34a24efee0f97d613f0a2"
        },
        "date": 1795251126635,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 62324,
            "range": "± 302",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 729552,
            "range": "± 8065",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9844451,
            "range": "± 98747",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1195,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14213,
            "range": "± 125",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 288308,
            "range": "± 1103",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 56,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1998005,
            "range": "± 9105",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 131466,
            "range": "± 789",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1570934,
            "range": "± 18942",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 27570641,
            "range": "± 793110",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 549336,
            "range": "± 1809",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12259519,
            "range": "± 122650",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 725410667,
            "range": "± 6424642",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2973,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31953,
            "range": "± 176",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 778349,
            "range": "± 8877",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 41748,
            "range": "± 148",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 462876,
            "range": "± 2352",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 7315026,
            "range": "± 817083",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 613,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 9255,
            "range": "± 43",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 282312,
            "range": "± 10074",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21700,
            "range": "± 132",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 125279,
            "range": "± 833",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1121445,
            "range": "± 10123",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e75f43ca274317ee7d7496755c562701ce41cc4e",
          "message": "ci: stop Intel macOS builds; npm refuses darwin-x64 with a clear message (#1302)\n\nThe owner stopped Intel macOS builds fleet-wide on 2026-11-20. This removes\nthe x86_64-apple-darwin release target (macos-15-intel runner), the\ndarwin-x64 npm platform package, its release-npm matrix row, optional\ndependency, summary line and dependabot entry, and the compliance action's\nIntel macOS download. CI had no Intel macOS job.\n\nnpm/index.js refuses darwin-x64 with \"unsupported platform\", and install.js\nexits 1 with that message before trying a GitHub download that would 404;\nrun.js stops on the same error. The message tells an Intel Mac user to build\nfrom source with cargo install --locked --tag, and an Apple Silicon user\nrunning an x64 Node under Rosetta 2 to switch to an arm64 Node. The\ncompliance action exits 1 with an unsupported-platform line on an Intel\nmacOS runner.\n\nCHANGELOG [Unreleased] carries the release-note sentence.\n\nTrace: skip\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-21T05:26:13Z",
          "tree_id": "2e5b828564aa41a93f18a45aa3f2ebbd24dd5ffb",
          "url": "https://github.com/pulseengine/rivet/commit/e75f43ca274317ee7d7496755c562701ce41cc4e"
        },
        "date": 1795251362404,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 68050,
            "range": "± 1568",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 762640,
            "range": "± 22679",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 19708935,
            "range": "± 1343946",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1511,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 17873,
            "range": "± 105",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 286042,
            "range": "± 3751",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 75,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2031999,
            "range": "± 40459",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 132368,
            "range": "± 1741",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1531510,
            "range": "± 33716",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 28625428,
            "range": "± 2905298",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 572676,
            "range": "± 1915",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12927383,
            "range": "± 312188",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 841995510,
            "range": "± 11405955",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3334,
            "range": "± 72",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 35648,
            "range": "± 451",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 644259,
            "range": "± 25108",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 45804,
            "range": "± 154",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 521687,
            "range": "± 25000",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 8940267,
            "range": "± 1113129",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 881,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11081,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 197233,
            "range": "± 1167",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 20879,
            "range": "± 216",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 123060,
            "range": "± 1186",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1115523,
            "range": "± 12022",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "49699333+dependabot[bot]@users.noreply.github.com",
            "name": "dependabot[bot]",
            "username": "dependabot[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "fe70872a05ceeaa26cf04bdf8d0e430d2303c28f",
          "message": "build(deps): bump regex from 1.13.1 to 1.13.2 in /fuzz (#1316)\n\nBumps [regex](https://github.com/rust-lang/regex) from 1.13.1 to 1.13.2.\n- [Release notes](https://github.com/rust-lang/regex/releases)\n- [Changelog](https://github.com/rust-lang/regex/blob/master/CHANGELOG.md)\n- [Commits](https://github.com/rust-lang/regex/compare/1.13.1...1.13.2)\n\n---\nupdated-dependencies:\n- dependency-name: regex\n  dependency-version: 1.13.2\n  dependency-type: direct:production\n  update-type: version-update:semver-patch\n...\n\nSigned-off-by: dependabot[bot] <support@github.com>\nCo-authored-by: dependabot[bot] <49699333+dependabot[bot]@users.noreply.github.com>",
          "timestamp": "2026-11-21T10:22:58Z",
          "tree_id": "c5f3de71593f2ba5a3cd0648b6dc70bd214835a6",
          "url": "https://github.com/pulseengine/rivet/commit/fe70872a05ceeaa26cf04bdf8d0e430d2303c28f"
        },
        "date": 1795267959037,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61677,
            "range": "± 269",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 743440,
            "range": "± 2478",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10057589,
            "range": "± 428480",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1193,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14461,
            "range": "± 135",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 388977,
            "range": "± 930",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 59,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1997468,
            "range": "± 5935",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 127994,
            "range": "± 272",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1548676,
            "range": "± 19076",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 23016700,
            "range": "± 677862",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 564216,
            "range": "± 2089",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12011253,
            "range": "± 64871",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 690064139,
            "range": "± 7563110",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2950,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31590,
            "range": "± 91",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 837005,
            "range": "± 4577",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 41862,
            "range": "± 91",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 468755,
            "range": "± 2141",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5971624,
            "range": "± 23443",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 621,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8645,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 281724,
            "range": "± 1967",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 20991,
            "range": "± 78",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 123752,
            "range": "± 387",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1119026,
            "range": "± 13854",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "49699333+dependabot[bot]@users.noreply.github.com",
            "name": "dependabot[bot]",
            "username": "dependabot[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "296e5a5583b56cd5b6726c302c46243f2ab17b3a",
          "message": "build(deps): bump the github-actions-all group with 2 updates (#1310)\n\nBumps the github-actions-all group with 2 updates: [taiki-e/install-action](https://github.com/taiki-e/install-action) and [pulseengine/temper/.github/actions/gate-probe](https://github.com/pulseengine/temper).\n\n\nUpdates `taiki-e/install-action` from 2.90.3 to 2.90.5\n- [Release notes](https://github.com/taiki-e/install-action/releases)\n- [Changelog](https://github.com/taiki-e/install-action/blob/main/CHANGELOG.md)\n- [Commits](https://github.com/taiki-e/install-action/compare/cfdb7ed4ccc7c7dce37759eae89dc5674b469b39...ab49d3c64680143e184118bed66a46419fc15519)\n\nUpdates `pulseengine/temper/.github/actions/gate-probe` from 03a53ca7dc3ac604252abcb70b267cd9f8ef623e to 08817a347e2df6166a7a6bd67e4639f7ba5998dd\n- [Release notes](https://github.com/pulseengine/temper/releases)\n- [Changelog](https://github.com/pulseengine/temper/blob/main/CHANGELOG.md)\n- [Commits](https://github.com/pulseengine/temper/compare/03a53ca7dc3ac604252abcb70b267cd9f8ef623e...08817a347e2df6166a7a6bd67e4639f7ba5998dd)\n\n---\nupdated-dependencies:\n- dependency-name: taiki-e/install-action\n  dependency-version: 2.90.5\n  dependency-type: direct:production\n  update-type: version-update:semver-patch\n  dependency-group: github-actions-all\n- dependency-name: pulseengine/temper/.github/actions/gate-probe\n  dependency-version: '08817a347e2df6166a7a6bd67e4639f7ba5998dd'\n  dependency-type: direct:production\n  dependency-group: github-actions-all\n...\n\nSigned-off-by: dependabot[bot] <support@github.com>\nCo-authored-by: dependabot[bot] <49699333+dependabot[bot]@users.noreply.github.com>",
          "timestamp": "2026-11-21T14:52:46Z",
          "tree_id": "ab07e20256e0bbe666101c62f4628e9b8d2b716d",
          "url": "https://github.com/pulseengine/rivet/commit/296e5a5583b56cd5b6726c302c46243f2ab17b3a"
        },
        "date": 1795283217277,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 68110,
            "range": "± 2217",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 736283,
            "range": "± 4687",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 14070638,
            "range": "± 861052",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1451,
            "range": "± 16",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 17914,
            "range": "± 151",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 275660,
            "range": "± 4019",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 76,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 76,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 76,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2046971,
            "range": "± 10058",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 131475,
            "range": "± 1500",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1502701,
            "range": "± 25035",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 25198172,
            "range": "± 987593",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 575301,
            "range": "± 11712",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12649875,
            "range": "± 203986",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 824913369,
            "range": "± 7151204",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3506,
            "range": "± 94",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 35730,
            "range": "± 261",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 632403,
            "range": "± 5816",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 47786,
            "range": "± 476",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 534957,
            "range": "± 4950",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 6921094,
            "range": "± 364217",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 835,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11000,
            "range": "± 344",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 196029,
            "range": "± 714",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21026,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 122938,
            "range": "± 376",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1118955,
            "range": "± 24622",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "bc26179fee460bdfecc0e6baf7bbe10868b8d9d0",
          "message": "ci: pin every third-party action to a full commit SHA (#1303)\n\n* ci: pin every third-party action to a full commit SHA\n\nThe org will require SHA-pinned actions; this pins the 29 references that\nstill used a ref name and adds a version comment to the one pin that lacked\none. Each SHA was resolved from upstream with git ls-remote:\n\n- dtolnay/rust-toolchain@stable (26) and @1.89.0 (1): the head of the\n  branch of that name, since the branch name selects the toolchain;\n  39008827 (stable) and d92bbbb0 (1.89.0).\n- bazel-contrib/setup-bazel@0.19.2 (2): the commit the annotated tag points\n  to, f34d6a05, not the tag object e1614ab8.\n- pulseengine/temper gate-probe, already pinned to 03a53ca7: temper has no\n  release tags, so the comment names main, 2026-11-11, temper#90.\n\nEvery uses: line in .github/workflows and .github/actions now reads\nowner/action@<40-hex> # <version>, local ./ actions aside. The README\nexamples in .github/actions/compliance are documentation for consumers and\nkeep their ref names.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* ci(release): pin Rust 1.100.0 on the SHA-pinned toolchain action\n\nSame change as release/v0.43.x (#1322): the five release.yml toolchain\nsteps use dtolnay/rust-toolchain@fa04a145 with toolchain: 1.100.0, so\nmain and the release branch carry one pin. Owner fleet rule 2026-11-21.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-22T04:35:28Z",
          "tree_id": "f3ea89d6bd547bc782570d1b12c7e4c08db79d79",
          "url": "https://github.com/pulseengine/rivet/commit/bc26179fee460bdfecc0e6baf7bbe10868b8d9d0"
        },
        "date": 1795326680206,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 82858,
            "range": "± 693",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 942141,
            "range": "± 11694",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 15525652,
            "range": "± 497401",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1570,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 19157,
            "range": "± 162",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 327056,
            "range": "± 3391",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 76,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 76,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2639117,
            "range": "± 17101",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 174492,
            "range": "± 1233",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1980625,
            "range": "± 10969",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 36197816,
            "range": "± 886909",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 737743,
            "range": "± 7538",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 17030390,
            "range": "± 214259",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1059379363,
            "range": "± 4442866",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3926,
            "range": "± 26",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 42134,
            "range": "± 273",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 936021,
            "range": "± 7255",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 54845,
            "range": "± 467",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 576400,
            "range": "± 3059",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 8069040,
            "range": "± 429832",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 1076,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11836,
            "range": "± 99",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 339991,
            "range": "± 2872",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 29239,
            "range": "± 194",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 171880,
            "range": "± 1262",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1541468,
            "range": "± 19475",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "fce7fd2f7af3260aa7f16068e7d9adb392ae7013",
          "message": "ci: Kani, Verus, Rocq and the trust ledger join CI Gate (v0.44.0 bet 2a) (#1305)\n\n* ci: Kani, Verus, Rocq and the trust ledger join CI Gate (v0.44.0 bet 2a)\n\nThe owner approved bet 2a on 2026-11-20 (notice 20261119T231817-1ad860,\napprove-all). The four proof jobs become CI Gate needs and kani, verus and\nrocq lose continue-on-error, so a failed proof or ledger check blocks the\nmerge.\n\nThe plan's kill condition held: on the 10 main CI runs before this change,\nevery step of the three proof jobs succeeded (Kani's full 27-harness path,\nVerus, Rocq with the coqchk kernel audit), with no fetch failure.\n\nci-gate-check.sh accepts a proof job's skip only for a recorded reason:\nkani when the detector says rust=false, verus/rocq/trust-ledger when it\nsays proofs=false, and kani/verus/rocq in the merge queue, where their\nif: excludes them. trust-ledger has no event exclusion. Eleven new cases\nin ci-gate-check_test.sh; with the new skip rules deleted, the two\nskip-acceptance cases fail.\n\nPull requests still run Kani with --only-codegen, so the gate makes the\nharnesses compile; a Kani proof that no longer holds is caught by the\nfull run on push to main. The job comments say so.\n\nImplements: REQ-420\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* ci: the traceability job runs rivet check trust-ledger, shrink-only on PRs\n\nThe gated traceability job already builds rivet, so it runs the full\nledger check (kani::assume included) on every event, and on a pull\nrequest with --base at the merge base, so a PR that adds a ledger row\nfails CI Gate. Locally on this branch: PASS with 0 entries added; with\none extra row appended, FAIL with \"1 entry added\".\n\nImplements: REQ-420\nRefs: REQ-421\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-22T06:31:09Z",
          "tree_id": "f92ffe91027326631a0728d2c63eb0a18d37ae68",
          "url": "https://github.com/pulseengine/rivet/commit/fce7fd2f7af3260aa7f16068e7d9adb392ae7013"
        },
        "date": 1795334617039,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61435,
            "range": "± 186",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 721504,
            "range": "± 2044",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9628874,
            "range": "± 224457",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1180,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14306,
            "range": "± 73",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 374534,
            "range": "± 2733",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1991412,
            "range": "± 7552",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 127360,
            "range": "± 296",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1550753,
            "range": "± 24009",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 21183198,
            "range": "± 413473",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 543996,
            "range": "± 2930",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 11645385,
            "range": "± 59587",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 692275935,
            "range": "± 3299468",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2961,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31642,
            "range": "± 217",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 778336,
            "range": "± 4540",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 41722,
            "range": "± 158",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 464978,
            "range": "± 1092",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5788678,
            "range": "± 38356",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 634,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8430,
            "range": "± 59",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 276475,
            "range": "± 2074",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21567,
            "range": "± 276",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 126066,
            "range": "± 390",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1128268,
            "range": "± 13381",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "6ef8887cbd03612fe8da3d447c7aa42450926a88",
          "message": "ci: every lockfile binds the build; CI pins Rust 1.100.0 (#1323)\n\n* ci: every lockfile binds the build, and nested locks are audited\n\nLockfile sweep, owner-approved 2026-11-20 (relayed by pulseengine.eu).\n\n- tools/ci/lockfiles-check.sh, a step in the Cargo Deny job (a CI Gate\n  need): every Cargo workspace root found from the committed Cargo.toml\n  files (., fuzz, compose-witness) has a committed, unignored Cargo.lock\n  that `cargo metadata --locked` accepts, so the ~50 unlocked cargo\n  commands in CI resolve exactly the committed lock. Nested locks pass\n  `cargo deny check advisories` with the root deny.toml. Fails closed\n  below 3 roots. Also checks MODULE.bazel.lock and the npm lockfiles.\n- MODULE.bazel.lock committed (Bazel 9.3.3, `bazel mod deps\n  --lockfile_mode=update`); .bazelversion pins 9.3.3, the version CI ran\n  unpinned; .bazelrc sets `common --lockfile_mode=error`.\n- tools/intro-video: package-lock.json was gitignored; now committed.\n- release.yml: `cargo install cross` gains --locked.\n- The new audit found two advisories: fuzz/Cargo.lock crossbeam-epoch\n  0.9.18 (RUSTSEC-2026-0204) -> 0.9.21; compose-witness unsafe-libyaml\n  (RUSTSEC-2024-0449) via serde_yaml, replaced by rivet-yaml as the root\n  workspace did in #1085. The component builds (cargo component build\n  --release) and returns byte-identical output to the serde_yaml build on\n  sample models; only parse-error wording differs.\n\nLocal negative controls: an out-of-date fuzz/Cargo.lock and a gitignored\nnpm lock each make the script exit 1.\n\nRefs: REQ-347\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* ci: CI pins Rust 1.100.0 like release.yml\n\nThe 22 dtolnay/rust-toolchain steps in ci.yml (19), benchmarks.yml,\ncompliance.yml and rivet-delta.yml were SHA-pinned to the action's\nstable branch (39008827, b725eda5) with no toolchain input, so they\ninstalled whatever stable was current. They now use the master commit\nfa04a145 that release.yml uses, with toolchain: 1.100.0; existing\ncomponents and targets are kept. The compliance action's README\nexample shows the same pin instead of @stable. The dated nightly jobs\nand the MSRV job (1.89.0) are unchanged; no toolchain canary yet.\n\nOwner fleet rule extension, 2026-11-21, relayed by pulseengine.eu: CI\npins the exact release toolchain too.\n\nConfirmed with: no rust-toolchain@39008827/b725eda5 left in\n.github/workflows; every workflow parses; actionlint reports the same\n6 findings as main.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-22T08:52:26Z",
          "tree_id": "7cb6789e5d3c9bf7b7c9919fe6c5e246c5f85c1e",
          "url": "https://github.com/pulseengine/rivet/commit/6ef8887cbd03612fe8da3d447c7aa42450926a88"
        },
        "date": 1795344216268,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 68786,
            "range": "± 919",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 743314,
            "range": "± 31368",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 16686431,
            "range": "± 2029567",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1502,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 18110,
            "range": "± 339",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 287121,
            "range": "± 2179",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 74,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2044921,
            "range": "± 5787",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 132026,
            "range": "± 873",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1493748,
            "range": "± 25642",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 27410393,
            "range": "± 2168922",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 576122,
            "range": "± 7552",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12603204,
            "range": "± 193378",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 820157594,
            "range": "± 9218997",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3288,
            "range": "± 42",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 35987,
            "range": "± 973",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 639273,
            "range": "± 2339",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 46460,
            "range": "± 440",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 530644,
            "range": "± 2816",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 7127263,
            "range": "± 449500",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 853,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11395,
            "range": "± 55",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 202451,
            "range": "± 1874",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 20584,
            "range": "± 298",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 121445,
            "range": "± 814",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1120279,
            "range": "± 29552",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "d9e7913b01214bb4285e0e7903bfef31766c135f",
          "message": "security: url 2.5.9 for RUSTSEC-2026-0592 (#1327)\n\n* fix(deps): url 2.5.9 for RUSTSEC-2026-0592\n\nurl 2.5.8 -> 2.5.9 (Url::origin() stack overflow, RUSTSEC-2026-0592),\nwith form_urlencoded 1.2.2 -> 1.2.3. Lockfile only, via\ncargo update -p url --precise 2.5.9. Of the three Cargo.lock files\nonly the root one carries url; compose-witness and fuzz have none.\n\nConfirmed with cargo audit 0.22.1 on each lock: root exits 0 with CI's\none ignore (RUSTSEC-2026-0462, recorded in deny.toml) and exits 1 on\nmain's lock, naming RUSTSEC-2026-0592; compose-witness and fuzz exit 0;\ncargo deny check advisories is ok. Fleet rule relayed by pulseengine.eu.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* chore(vet): exempt url 2.5.9 and form_urlencoded 1.2.3\n\ncargo vet --locked failed on #1327 with url 2.5.9 and form_urlencoded\n1.2.3 missing safe-to-deploy. url was already vetted by an exemption\n(2.5.8), which moves to 2.5.9; form_urlencoded 1.2.2 was covered by a\nmozilla audit import that stops at 1.2.2, so 1.2.3 gets an exemption.\nBoth are published by Manishearth. cargo vet --locked now succeeds.\n\nTrace: skip\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-22T14:42:45Z",
          "tree_id": "420882cc1e24af66709e0a880e5a4561d717774a",
          "url": "https://github.com/pulseengine/rivet/commit/d9e7913b01214bb4285e0e7903bfef31766c135f"
        },
        "date": 1795373839672,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 84879,
            "range": "± 381",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 896790,
            "range": "± 32642",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 13416479,
            "range": "± 656788",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 2148,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 25885,
            "range": "± 251",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 423523,
            "range": "± 5182",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 94,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 94,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 94,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2540936,
            "range": "± 42661",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 173808,
            "range": "± 616",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1917924,
            "range": "± 61344",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 26460646,
            "range": "± 1017814",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 776669,
            "range": "± 12451",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 17678802,
            "range": "± 410885",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1282124324,
            "range": "± 14227359",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 4483,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 66947,
            "range": "± 1100",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 932769,
            "range": "± 32692",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 62988,
            "range": "± 1536",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 700350,
            "range": "± 7208",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 8578407,
            "range": "± 449845",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 1220,
            "range": "± 25",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 15774,
            "range": "± 509",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 383377,
            "range": "± 2774",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 29338,
            "range": "± 96",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 180799,
            "range": "± 1519",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1631076,
            "range": "± 18253",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "0be207c96ae585cdfa7748f52bbbc7fd10bba52a",
          "message": "ci(release): the release note runs from the last published tag (#1325)\n\nCarries the v0.43.x fix to main (#1318). release-note.sh gains\nrelease_published and previous_published_tag: walking back from the\nnew tag, a predecessor whose GitHub release is missing or still a\ndraft is skipped, and a predecessor whose state cannot be read (no gh,\nan API error) fails the step rather than guessing. release.yml's\nGenerate release note step uses it, with GH_TOKEN for the API read.\nWithout it, v0.43.3's note would have run from the unpublished v0.43.2\nand listed nothing users had not received.\n\nrelease-note_test.sh covers: unpublished predecessor skipped, published\nkept, first release empty, unreadable state fails with no output, and a\nrunner without gh fails. Same code as tag v0.43.3, whose Release run\n44949910277 used it.\n\nRefs: REQ-369\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-24T22:27:26Z",
          "tree_id": "d69a6fed90fa4b3363fb89ba62732909075a212f",
          "url": "https://github.com/pulseengine/rivet/commit/0be207c96ae585cdfa7748f52bbbc7fd10bba52a"
        },
        "date": 1795564411340,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61425,
            "range": "± 243",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 744944,
            "range": "± 3543",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9908989,
            "range": "± 93600",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1240,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14436,
            "range": "± 23",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 352572,
            "range": "± 23394",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 59,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 59,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1976424,
            "range": "± 3092",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 127342,
            "range": "± 183",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1530912,
            "range": "± 14929",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 21417241,
            "range": "± 44170",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 540969,
            "range": "± 1329",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 11697627,
            "range": "± 78764",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 671770084,
            "range": "± 3031903",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2964,
            "range": "± 18",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 32950,
            "range": "± 201",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 761891,
            "range": "± 5317",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 43717,
            "range": "± 116",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 456650,
            "range": "± 6724",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5815438,
            "range": "± 16808",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 590,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 9041,
            "range": "± 44",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 286250,
            "range": "± 1211",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 20904,
            "range": "± 191",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 125153,
            "range": "± 437",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1126032,
            "range": "± 9337",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "6e1b1b54a4b0874802a02aedbf009c6d8de2d007",
          "message": "ci(dependabot): grouped monthly updates, with the regex and gluesql 0.20 bumps (#1335)\n\n* ci(dependabot): grouped monthly updates replace the paused weekly config\n\nFleet template (owner decision 2026-11-21); the owner asked for batched\nversion bumps. Replaces the PAUSED config (open-pull-requests-limit 0)\nrather than restoring the old limits.\n\n- 3 entries instead of 6: github-actions, cargo (5 directories, as\n  before), and npm (the 4 npm directories in one `directories:` list).\n- Every entry: monthly on the 1st at 02:00 UTC, at most 2 open PRs,\n  cooldown default-days 7.\n- Groups: the lockstep groups first, unchanged (github-actions-all,\n  wasm-tools-family, wasmtime, spar), then minor-patch. Majors stay\n  ungrouped, one PR each.\n- Both ignores carried over unchanged (@pulseengine/rivet-*,\n  @types/vscode minor/major); they now sit on the merged npm entry.\n\nParsed old against new: no group, ignore or directory dropped; no YAML\nanchors. No multi-ecosystem group: Dependabot documents it with\n`patterns` only and no update-types filter, so it would pull majors\ninto the combined PR. Dependabot's own check run is the parse oracle.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* build(deps): gluesql 0.20 and regex 1.13.2, folded into the grouped config\n\nTakes the cargo bumps from Dependabot #1311 (regex 1.13.1 to 1.13.2),\n#1312 (gluesql-core 0.19 to 0.20) and #1313 (gluesql_memory_storage 0.19\nto 0.20). The two gluesql crates must move together, which is why each\nPR alone failed to build.\n\ngluesql 0.20 made Glue::execute synchronous, so rivet-core/src/sql.rs\ncalls it directly. The three futures::executor::block_on bridges and\nthe optional futures dependency of the sql feature are removed. The lock\ndrops 13 packages (gluesql-utils, async-recursion, futures-enum, syn 1,\nindexmap 1, toml 1.1.2 among them) and adds none.\n\ncargo-vet exemptions move to the new versions of gluesql-core,\ngluesql_memory_storage, regex, regex-automata and regex-syntax.\n\nConfirmed with cargo test -p rivet-core --features sql (11 sql tests),\ncargo test -p rivet-cli --test cli_commands sql (5), cargo vet --locked,\ncargo deny check, cargo clippy --all-targets -D warnings, cargo fmt.\n\nRefs: REQ-229\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-25T07:28:51Z",
          "tree_id": "c1c84dddc190f706c5c7babc15cfaf5cae1fdc3a",
          "url": "https://github.com/pulseengine/rivet/commit/6e1b1b54a4b0874802a02aedbf009c6d8de2d007"
        },
        "date": 1795599286407,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 67278,
            "range": "± 882",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 821468,
            "range": "± 16812",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10807574,
            "range": "± 97866",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1293,
            "range": "± 34",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 16034,
            "range": "± 248",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 375579,
            "range": "± 7810",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 63,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 63,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 63,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2215849,
            "range": "± 50196",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 144872,
            "range": "± 1365",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1704769,
            "range": "± 44406",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 23509137,
            "range": "± 1232521",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 632208,
            "range": "± 2687",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 15148136,
            "range": "± 532166",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1037144719,
            "range": "± 10864740",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3245,
            "range": "± 49",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 35212,
            "range": "± 714",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 863999,
            "range": "± 8681",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 47585,
            "range": "± 965",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 498700,
            "range": "± 16354",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 6248576,
            "range": "± 259187",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 825,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 10323,
            "range": "± 63",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 296340,
            "range": "± 2885",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 24376,
            "range": "± 1708",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 146358,
            "range": "± 5887",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1304189,
            "range": "± 20801",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "687f8f5bbb7acf638441b146eca1f7cde3ca7359",
          "message": "ci: the MSRV step names its toolchain, so Dependabot can move its pin (#1339)\n\nThe MSRV job pinned dtolnay/rust-toolchain to d92bbbb0, the head of the\naction's 1.89.0 branch, which selects the toolchain by branch and takes\nno input. The grouped actions update (#1336) moves every rust-toolchain\nSHA to master's head df2a88e9, whose action.yml requires `toolchain`,\nso the MSRV job, which CI Gate needs, would fail on the next Rust\nchange. The step now uses df2a88e9 with `toolchain: 1.89.0`, the same\nshape as every other toolchain step. On main this was the only\nrust-toolchain step without a toolchain input.\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-25T11:46:21Z",
          "tree_id": "7290e65f27448f51a2996edb6e83f1a9d91f3a90",
          "url": "https://github.com/pulseengine/rivet/commit/687f8f5bbb7acf638441b146eca1f7cde3ca7359"
        },
        "date": 1795620533023,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61062,
            "range": "± 549",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 736621,
            "range": "± 12938",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9881032,
            "range": "± 79782",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1193,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14203,
            "range": "± 177",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 302389,
            "range": "± 14456",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 59,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 59,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1986803,
            "range": "± 6926",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 125875,
            "range": "± 548",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1539396,
            "range": "± 13571",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 21271221,
            "range": "± 145874",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 554676,
            "range": "± 1656",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 13358480,
            "range": "± 67007",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 831379554,
            "range": "± 6404360",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2937,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 32087,
            "range": "± 497",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 768174,
            "range": "± 4277",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 40797,
            "range": "± 171",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 465904,
            "range": "± 2186",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5804824,
            "range": "± 26355",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 652,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8866,
            "range": "± 36",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 271416,
            "range": "± 14486",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21668,
            "range": "± 100",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 125738,
            "range": "± 651",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1108927,
            "range": "± 4739",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "2e2e2ffb2f6ab550926482cad1777f5154aca28c",
          "message": "docs(requirements): draft REQ-423 to REQ-427 from the 2026-11-25 review (#1348)\n\n* docs(requirements): draft REQ-423 variant-tagged results, REQ-424 component releases\n\nTwo draft requirements from owner questions on 2026-11-25, design only\nuntil reviewed.\n\nREQ-423 (#1341): a test run records the product variant it ran on\n(RunMetadata.variant, import-results --variant checked against the\nfeature model), and coverage --variant and release check --variant count\nonly results from that variant. Extends draft REQ-045 with the evidence\nhalf; same rule REQ-417 applies to environments.\n\nREQ-424 (#1342): components in one repo release and tag independently\n(release check --component, tag <component>/v<ver>), gated on their own\nevidence only, and a product release names the component releases it\nincludes; its check requires each tag to exist and each component to\nhave been cuttable at that tag.\n\nConfirmed with rivet validate (PASS), traceability-ratchet.py against\nmain (0 new) and rivet docs check (PASS).\n\nRefs: REQ-045, REQ-254\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* docs(requirements): draft REQ-425 status evidence, REQ-426 ungoverned links, REQ-427 silent rule changes\n\nThree draft requirements from a review on 2026-11-25, design only until\nreviewed: a hand-edited verified/accepted status passes validate and the\nrelease gate without evidence (#1344); no command shows link types and\nfields that no rule governs (#1345); a rivet upgrade can change\nvalidation silently: coded rules arrive with the binary and cannot be\npinned, and two schema changes shipped without a version bump (#1346).\n\nConfirmed with rivet validate (PASS), traceability-ratchet.py against\nmain (0 new) and rivet docs check (PASS).\n\nRefs: REQ-381, REQ-401, REQ-249\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-25T15:20:57Z",
          "tree_id": "fda4791e9d77308108201bde0e73313f32e778f1",
          "url": "https://github.com/pulseengine/rivet/commit/2e2e2ffb2f6ab550926482cad1777f5154aca28c"
        },
        "date": 1795630239299,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 92142,
            "range": "± 1524",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 1005607,
            "range": "± 69276",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 35548285,
            "range": "± 6581674",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 2264,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 30038,
            "range": "± 562",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 440093,
            "range": "± 6056",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 100,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 100,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 100,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2783150,
            "range": "± 28336",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 187330,
            "range": "± 4026",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 2122056,
            "range": "± 26279",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 48371027,
            "range": "± 9825687",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 867377,
            "range": "± 17352",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 20596489,
            "range": "± 649870",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1551625212,
            "range": "± 27901362",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 4858,
            "range": "± 103",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 61844,
            "range": "± 2158",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 978479,
            "range": "± 11247",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 67414,
            "range": "± 1166",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 782120,
            "range": "± 10667",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 11956665,
            "range": "± 2265474",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 1292,
            "range": "± 21",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 15750,
            "range": "± 253",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 425628,
            "range": "± 6468",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 29813,
            "range": "± 555",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 187617,
            "range": "± 4176",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1747478,
            "range": "± 53872",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "49699333+dependabot[bot]@users.noreply.github.com",
            "name": "dependabot[bot]",
            "username": "dependabot[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "a5f57097a9aa96425a149283aa22369144629492",
          "message": "build(deps): bump serial_test from 3.5.0 to 4.0.1 (#1338)\n\nBumps [serial_test](https://github.com/palfrey/serial_test) from 3.5.0 to 4.0.1.\n- [Release notes](https://github.com/palfrey/serial_test/releases)\n- [Commits](https://github.com/palfrey/serial_test/compare/v3.5.0...v4.0.1)\n\n---\nupdated-dependencies:\n- dependency-name: serial_test\n  dependency-version: 4.0.1\n  dependency-type: direct:production\n  update-type: version-update:semver-major\n...\n\nSigned-off-by: dependabot[bot] <support@github.com>\nCo-authored-by: dependabot[bot] <49699333+dependabot[bot]@users.noreply.github.com>",
          "timestamp": "2026-11-26T04:42:24Z",
          "tree_id": "cd53cd198eb08f80fbc2754b92350dd04103a01d",
          "url": "https://github.com/pulseengine/rivet/commit/a5f57097a9aa96425a149283aa22369144629492"
        },
        "date": 1795680953614,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 78777,
            "range": "± 389",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 951647,
            "range": "± 25245",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 16329363,
            "range": "± 1052627",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1714,
            "range": "± 4",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 19527,
            "range": "± 73",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 380427,
            "range": "± 3768",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 87,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 87,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 87,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2547469,
            "range": "± 18143",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 166453,
            "range": "± 1814",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1963819,
            "range": "± 56431",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 35163711,
            "range": "± 1599951",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 753421,
            "range": "± 11603",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 18690257,
            "range": "± 394423",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1118552118,
            "range": "± 5178429",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 4543,
            "range": "± 76",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 45603,
            "range": "± 776",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 865479,
            "range": "± 7643",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 53682,
            "range": "± 892",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 594761,
            "range": "± 56091",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 9019869,
            "range": "± 614286",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 844,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 12532,
            "range": "± 82",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 366123,
            "range": "± 1859",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 27558,
            "range": "± 729",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 164407,
            "range": "± 4022",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1479351,
            "range": "± 37818",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "85e315b417dea0cb63cf8358ab7708b2367f424a",
          "message": "build(deps): bump pulldown-cmark from 0.12.2 to 0.13.6 (#1353)\n\nMoves the workspace requirement to 0.13 and updates both lockfiles in\none change. fuzz/ has its own Cargo.lock and takes rivet-core by path,\nso a root-only bump (#1337) leaves fuzz/Cargo.lock on 0.12.2 and Cargo\nDeny's `cargo metadata --locked` step fails on it.\n\nAdds a safe-to-deploy delta audit 0.12.2 -> 0.13.6 to\nsupply-chain/audits.toml. The library diff was read in full; new syntax\nis gated behind Options rivet does not set, no new Event carries raw\nHTML, and there is no new unsafe and no new dependency.\n\nNo source change is needed: render_markdown uses only Parser, Options,\nEvent, Tag, TagEnd, CodeBlockKind and html, whose signatures are\nunchanged. Confirmed with cargo vet --locked, cargo clippy -p\nrivet-core --all-targets -D warnings and the 31 markdown unit tests.\n\nSupersedes #1337 and #1340.\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-26T13:39:15Z",
          "tree_id": "22ca110ba96e3f22eafa02b563e236a0f9a9e54b",
          "url": "https://github.com/pulseengine/rivet/commit/85e315b417dea0cb63cf8358ab7708b2367f424a"
        },
        "date": 1795705643898,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 62020,
            "range": "± 299",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 737360,
            "range": "± 2168",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10437104,
            "range": "± 615206",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1204,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14663,
            "range": "± 61",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 365255,
            "range": "± 17005",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1978319,
            "range": "± 10543",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 127910,
            "range": "± 634",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1562384,
            "range": "± 12057",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 25931119,
            "range": "± 833130",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 553265,
            "range": "± 4535",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12890006,
            "range": "± 68997",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 775423426,
            "range": "± 2593156",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2905,
            "range": "± 10",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31384,
            "range": "± 115",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 817677,
            "range": "± 10819",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 42334,
            "range": "± 163",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 463906,
            "range": "± 3004",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 6235994,
            "range": "± 116632",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 573,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8523,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 271075,
            "range": "± 1873",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 20950,
            "range": "± 110",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 125345,
            "range": "± 2081",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1109836,
            "range": "± 13717",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "1372fec88bb243bb20f407527ff03e6f95a701e2",
          "message": "ci: run rivet validate as a wasm32-wasip2 component under wasmtime (#1355)\n\n* ci: run rivet validate as a wasm32-wasip2 component under wasmtime\n\nThe WASM seam job now builds `rivet-cli --no-default-features` for\nwasm32-wasip2 and runs plain `rivet validate` under wasmtime 50.0.3, the\nversion rivet-core embeds (Cargo.lock), installed from the release\ntarball with a pinned sha256.\n\n- Positive: rivet's own project must exit 0 and print `Result: PASS`.\n  Locally the component's output is byte-identical to the native\n  minimal build, which is identical to the full default build\n  (21 documents, PASS with 858 warnings).\n- Negative control: tests/fixtures/wasi-negative plants a verification\n  whose `verifies` link targets a missing requirement. The component\n  must exit exactly 1 (not a trap's 134, not a boundary-rewritten\n  code) and print that dangling-link diagnostic. With the link repaired\n  the step fails, so the control can go red.\n\nTwo changes make the minimal build a wasip2 build:\n- rivet-cli takes rivet-core with default-features = false and passes\n  `aadl` through its own default. `--no-default-features` therefore\n  drops spar and its C++ solver (highs-sys), which does not build for\n  wasip2 without wasi-sdk. `sql` (gluesql, pure Rust) stays on because\n  `rivet sql` calls it ungated. A default build enables the same\n  rivet-core features as before.\n- check_for_updates returns early on WASI: std's thread::spawn panics\n  there and the check shells out to curl, so every `rivet validate`\n  aborted with a wasm trap.\n\nConfirmed with cargo fmt --check, cargo clippy --all-targets -D warnings,\ncargo clippy -p rivet-cli --no-default-features -D warnings, and the new\nstep run locally against the macOS build.\n\nImplements: REQ-202\nRefs: REQ-268\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* docs: README footer names PulseEngine a WebAssembly Component Model engine\n\nOrg-wide footer wording decided by the owner on 2026-11-27. Only the README.md footer line changes.\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-27T13:49:53Z",
          "tree_id": "ebccbeb9d0167c43ea5ed3abcfe94dc11acdbe9a",
          "url": "https://github.com/pulseengine/rivet/commit/1372fec88bb243bb20f407527ff03e6f95a701e2"
        },
        "date": 1795795804902,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 86108,
            "range": "± 2153",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 889222,
            "range": "± 10631",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 13990615,
            "range": "± 689727",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 2122,
            "range": "± 11",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 27577,
            "range": "± 506",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 445310,
            "range": "± 3284",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 96,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 96,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 95,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2530394,
            "range": "± 16715",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 170285,
            "range": "± 2671",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1894944,
            "range": "± 18142",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 28425495,
            "range": "± 864927",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 750159,
            "range": "± 7109",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 19149784,
            "range": "± 402724",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1441479954,
            "range": "± 16247035",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 4446,
            "range": "± 153",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 62371,
            "range": "± 1027",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 899014,
            "range": "± 18818",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 62938,
            "range": "± 530",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 696502,
            "range": "± 6862",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 8933829,
            "range": "± 406160",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 1062,
            "range": "± 13",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 16322,
            "range": "± 200",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 356234,
            "range": "± 1847",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 29892,
            "range": "± 131",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 191979,
            "range": "± 1928",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1684202,
            "range": "± 23428",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "f59461d03232f5a99e7ca4fd9d6925c34452c186",
          "message": "chore: remove private paths (#1359)\n\n* chore: remove private paths\n\nReplace machine-specific absolute paths with repo-relative or generic\nforms in artifacts/requirements.yaml (14 Location lines), five docs\nfiles and scripts/mythos/HOWTO.md. tools/intro-video/generate.sh no\nlonger defaults SPEACHES_URL to a LAN address; the speaches engine now\nrequires SPEACHES_URL and stops with a message when it is unset. No CI\nworkflow calls generate.sh.\n\nLeft as is: vendored mermaid.min.js, the /home/x/proj test fixture in\nrivet-cli/src/serve/api.rs (a generic placeholder), and the illustrative\n/Volumes/Home/username path in the 2026-03-16 STPA-Sec analysis.\n\nTrace: skip\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* docs: generic volume name in the STPA-Sec example path\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-11-28T10:04:21Z",
          "tree_id": "64f4e385b3bc345ee0c4bb9ae4595f61034f5f0c",
          "url": "https://github.com/pulseengine/rivet/commit/f59461d03232f5a99e7ca4fd9d6925c34452c186"
        },
        "date": 1795867354582,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61563,
            "range": "± 270",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 751297,
            "range": "± 2318",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10401634,
            "range": "± 260215",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1222,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14221,
            "range": "± 79",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 391891,
            "range": "± 2663",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1976656,
            "range": "± 7272",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 127826,
            "range": "± 344",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1556739,
            "range": "± 16727",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 28299491,
            "range": "± 1092491",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 548286,
            "range": "± 3567",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12771981,
            "range": "± 61519",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 777734496,
            "range": "± 3740347",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2970,
            "range": "± 28",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31014,
            "range": "± 275",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 873083,
            "range": "± 4262",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 42533,
            "range": "± 223",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 471951,
            "range": "± 4455",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 6193171,
            "range": "± 83526",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 585,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8914,
            "range": "± 50",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 275264,
            "range": "± 3450",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21663,
            "range": "± 123",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 124948,
            "range": "± 720",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1108687,
            "range": "± 11248",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "49699333+dependabot[bot]@users.noreply.github.com",
            "name": "dependabot[bot]",
            "username": "dependabot[bot]"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "8f59e239e0be65b1e188aba55fd31339ce56a85e",
          "message": "build(deps): bump vscode-languageclient (#1367)\n\nBumps the minor-patch group with 1 update in the /vscode-rivet directory: [vscode-languageclient](https://github.com/Microsoft/vscode-languageserver-node/tree/HEAD/client).\n\n\nUpdates `vscode-languageclient` from 11.0.0 to 11.0.1\n- [Release notes](https://github.com/Microsoft/vscode-languageserver-node/releases)\n- [Commits](https://github.com/Microsoft/vscode-languageserver-node/commits/release/client/11.0.1/client)\n\n---\nupdated-dependencies:\n- dependency-name: vscode-languageclient\n  dependency-version: 11.0.1\n  dependency-type: direct:production\n  update-type: version-update:semver-patch\n  dependency-group: minor-patch\n...\n\nSigned-off-by: dependabot[bot] <support@github.com>\nCo-authored-by: dependabot[bot] <49699333+dependabot[bot]@users.noreply.github.com>",
          "timestamp": "2026-12-01T04:52:42Z",
          "tree_id": "90a2abd8ef3d6d945ade039c252e924b49b2ba7d",
          "url": "https://github.com/pulseengine/rivet/commit/8f59e239e0be65b1e188aba55fd31339ce56a85e"
        },
        "date": 1796102867806,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 62139,
            "range": "± 257",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 743283,
            "range": "± 14800",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10402756,
            "range": "± 283702",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1233,
            "range": "± 8",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14612,
            "range": "± 71",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 389739,
            "range": "± 2673",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 59,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1987838,
            "range": "± 5327",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 128785,
            "range": "± 530",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1517818,
            "range": "± 17076",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 27179065,
            "range": "± 681259",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 552110,
            "range": "± 1842",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12792166,
            "range": "± 86476",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 777919745,
            "range": "± 6057625",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2950,
            "range": "± 27",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 32031,
            "range": "± 107",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 764937,
            "range": "± 3799",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 43150,
            "range": "± 130",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 465039,
            "range": "± 1628",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5915159,
            "range": "± 152636",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 636,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8438,
            "range": "± 54",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 254998,
            "range": "± 1838",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21817,
            "range": "± 83",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 124701,
            "range": "± 440",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1103533,
            "range": "± 10200",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "f97316829420077c887a54100ba47006e3f788a4",
          "message": "docs(requirements): REQ-428 on main, as shipped in v0.43.4 (#1360) (#1370)\n\nREQ-428 was minted on release/v0.43.x for the v0.43.4 patch (the\ndoc-linkage sublabel cut on a character boundary, #1360, and the\nrelease's url 2.5.9 update). This copies the artifact to main\nunchanged (release v0.43.4, status verified, refines REQ-400) so no\nother branch gives the id to something else, and adds `REQ-428` to the\ntwo sublabel tests' markers, as on the release branch.\n\nConfirmed at this tree: validate PASS, docs check PASS, `rivet coverage\n--tests` lists REQ-428 with 2 test markers, traceability ratchet 0 new\nfindings against origin/main, fmt clean.\n\nVerifies: REQ-428\nRefs: #1360, #1362, #1363\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-02T02:25:40Z",
          "tree_id": "d8f54732ed9cac3487b83a09c39db87e651506f6",
          "url": "https://github.com/pulseengine/rivet/commit/f97316829420077c887a54100ba47006e3f788a4"
        },
        "date": 1796185902703,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61597,
            "range": "± 583",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 730966,
            "range": "± 6505",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9668712,
            "range": "± 322052",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1212,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14493,
            "range": "± 133",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 299229,
            "range": "± 20726",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1972054,
            "range": "± 16128",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 128144,
            "range": "± 888",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1526716,
            "range": "± 16076",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 25408238,
            "range": "± 1199666",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 548095,
            "range": "± 2469",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12773230,
            "range": "± 70638",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 768093139,
            "range": "± 4885590",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2951,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31477,
            "range": "± 246",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 775411,
            "range": "± 3457",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 41680,
            "range": "± 88",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 468320,
            "range": "± 2519",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5914666,
            "range": "± 85575",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 636,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 9224,
            "range": "± 60",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 262833,
            "range": "± 2022",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21009,
            "range": "± 92",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 123359,
            "range": "± 452",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1110940,
            "range": "± 14020",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "e93cf6da145d0cfe28a3b925487100e4ba71bad9",
          "message": "docs(yaml): a String field takes any scalar's text, as serde_yaml 0.9.34 does (#1354) (#1373)\n\n#1354 reports that rivet_yaml::from_str reads `name: 1`, `true` and `~`\ninto a String field as text while serde_yaml 0.9.34 refuses them.\nMeasured with serde_yaml 0.9.34 built from the cargo cache: it returns\nOk for all six of `1`, `true`, `~`, `null`, an empty value and `1.5`,\ngiving \"1\", \"true\", \"~\", \"null\", \"\" and \"1.5\". Its deserialize_str\nvisits any scalar as a string. So rivet-yaml matches serde_yaml here,\nand refusing null for String would be a deliberate divergence, which is\na maintainer call.\n\nThe issue's fallback ask is to document it. The README's supported\nsubset gains a section: a String target takes the scalar's text, null\nincluded; Option<String> reads the three null forms as None and a quoted\n'~' as Some(\"~\"); typed targets refuse a scalar of another type with a\nline and column.\n\nA unit test pins each sentence: the five String readings, the three\nNone readings, the quoted tilde, and `flag: yes` against bool refused at\nline 2, column 7.\n\nConfirmed: cargo test -p rivet-yaml (115 + 7 + 2 + 1 + 74 passed), fmt,\nclippy -p rivet-yaml --all-targets -D warnings, docs check PASS.\n\nVerifies: REQ-346\nRefs: #1354\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-02T05:04:57Z",
          "tree_id": "e84e813735984b24c10da026331f62b3943b9486",
          "url": "https://github.com/pulseengine/rivet/commit/e93cf6da145d0cfe28a3b925487100e4ba71bad9"
        },
        "date": 1796199081387,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61923,
            "range": "± 370",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 759233,
            "range": "± 2803",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10252466,
            "range": "± 492748",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1198,
            "range": "± 9",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14604,
            "range": "± 236",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 362776,
            "range": "± 26075",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 55,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 54,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1969541,
            "range": "± 11402",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 127813,
            "range": "± 631",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1549744,
            "range": "± 15207",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 22138924,
            "range": "± 675827",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 553577,
            "range": "± 3826",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12866239,
            "range": "± 117906",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 772232234,
            "range": "± 4946948",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2927,
            "range": "± 19",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 32118,
            "range": "± 178",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 862545,
            "range": "± 5325",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 42610,
            "range": "± 144",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 470710,
            "range": "± 1970",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 6095880,
            "range": "± 79813",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 664,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8900,
            "range": "± 123",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 264666,
            "range": "± 2088",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21829,
            "range": "± 83",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 125077,
            "range": "± 726",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1107935,
            "range": "± 15689",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "654f997e11c14ab37eaa73f59e656e19587522be",
          "message": "fix(yaml): read 0b and signed hex/octal as text, per the core schema (#1374)\n\nYAML 1.2.2 10.3.2 types `[-+]?[0-9]+`, `0o[0-7]+` and `0x[0-9a-fA-F]+`\nas integers. The parsers ported from serde_yaml also took `0b101` and a\nsign before `0x`/`0o` (`-0x1F`, `+0o7`), which is YAML 1.1, so\n`rivet yaml to-json` printed `[5,-31,7]` for `[0b101, -0x1F, +0o7]`.\n\nA new `core_int_form` check runs before integer parsing in `visit_int`\n(untyped values, `Number::from_str`) and in the typed integer targets,\nso those forms read as text and an integer field refuses them with a\nline and column. The parsers themselves keep the wider set because the\nemitter quotes by them (`visit_hint`): a string `0b101` is still\nwritten as `'0b101'`, which a YAML 1.1 reader also takes as text.\n\nThe new test failed first on `0b101` reading as 5. With the fix,\n`cargo test -p rivet-yaml` passes and yaml-test-suite at 6e6c296a\nreports 402 cases, 0 wrong. No YAML file in the repo uses these forms.\n\nFixes: REQ-346\nRefs: #1257\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-02T08:28:26Z",
          "tree_id": "41e72f619da77326f141c5e1afce19a9979c7a1d",
          "url": "https://github.com/pulseengine/rivet/commit/654f997e11c14ab37eaa73f59e656e19587522be"
        },
        "date": 1796206976670,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 68572,
            "range": "± 322",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 734033,
            "range": "± 7320",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 13922395,
            "range": "± 890856",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1451,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 17908,
            "range": "± 190",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 273233,
            "range": "± 2402",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 76,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 75,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 75,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2026590,
            "range": "± 3190",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 132504,
            "range": "± 2274",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1539320,
            "range": "± 80411",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 24615936,
            "range": "± 958937",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 586682,
            "range": "± 14657",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 14687629,
            "range": "± 325826",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1046036440,
            "range": "± 19694113",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3298,
            "range": "± 24",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 35303,
            "range": "± 126",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 637255,
            "range": "± 4298",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 46997,
            "range": "± 362",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 531550,
            "range": "± 7950",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 7175891,
            "range": "± 802903",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 852,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11229,
            "range": "± 122",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 203665,
            "range": "± 2530",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21917,
            "range": "± 190",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 131192,
            "range": "± 1055",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1189711,
            "range": "± 24661",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "3ceaf349c021931a79dc5779af6ac18cf6fb0e04",
          "message": "fix(yaml): refuse reserved @ and ` at a scalar's start, and multi-line block keys (#1376)\n\nThe rest of #1258 after #1282:\n\n- `@` and `` ` `` are c-reserved (YAML 1.2 §5.3) and cannot start a plain\n  scalar. `a: [@x]` read as the text `@x`; it is now refused where tags\n  are refused (`refuse_unsupported`), so block values, keys, sequence\n  items and flow items all report line and column. `x@y`, `\"@x\"` and a\n  block scalar body starting with `` ` `` read as before.\n- An implicit key in block context is on one line (§7.4.2). A quoted\n  key spanning lines (`\"multi\\n  key\": 2`) was read with its break\n  folded; `parse_mapping_entry` now reports it. Flow mappings use their\n  own entry parser, so `{\"multi\\n  key\": 2}` still reads, as the spec\n  allows there.\n\nyaml-test-suite at 6e6c296a: 162 matched, 0 wrong, invalid rejected\n69 -> 71, invalid accepted 25 -> 23; the ratchet constants and the\nREADME counts (which still showed 134/122/53/41) move with it. The\npre-fix binary accepted every refused input in the new test.\n\nFixes: REQ-346\nRefs: #1258\n\n\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-02T10:32:30Z",
          "tree_id": "10ab947e143c7f29e82864f5d6493e38d182ecca",
          "url": "https://github.com/pulseengine/rivet/commit/3ceaf349c021931a79dc5779af6ac18cf6fb0e04"
        },
        "date": 1796212417731,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 61234,
            "range": "± 511",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 749250,
            "range": "± 15577",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 10181739,
            "range": "± 332392",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1197,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 14505,
            "range": "± 62",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 361714,
            "range": "± 19825",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 58,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 59,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 60,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2017373,
            "range": "± 8868",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 127730,
            "range": "± 575",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1547644,
            "range": "± 20117",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 25420625,
            "range": "± 1837221",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 553779,
            "range": "± 3337",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12851130,
            "range": "± 57679",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 776044571,
            "range": "± 3438461",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2872,
            "range": "± 12",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 31962,
            "range": "± 534",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 828583,
            "range": "± 6675",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 41463,
            "range": "± 148",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 466358,
            "range": "± 2611",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 6013146,
            "range": "± 27717",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 703,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8562,
            "range": "± 45",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 279729,
            "range": "± 3113",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 21197,
            "range": "± 122",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 122102,
            "range": "± 615",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1090071,
            "range": "± 8641",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "d6aacc047bc960f719fca7081df64e1fa7e792bc",
          "message": "fix(yaml): read single-pair flow entries ([a: 1]); out-of-range integers are an error (#1378)\n\n* fix(yaml): read single-pair flow entries, and name the integer range\n\nThe rest of #1259 after #1282:\n\n- `[a: 1]` is a single-pair entry, a one-entry mapping (YAML 1.2 §7.4.1,\n  ns-flow-pair); it was refused with \"unexpected token in flow\n  sequence\". `parse_flow_sequence` now wraps the key it consumed, from a\n  rowan checkpoint, in the Mapping / MappingEntry / Key nodes a flow\n  mapping builds, so the deserializer and the HIR walkers need nothing\n  new. The key is implicit and must be on one line (§7.4.2): a plain\n  item folded across lines (`[a\\n b: 1]`) is an error, not `[\"a\",\n  {\"b\": 1}]`.\n- An integer outside -2^63 to 2^64-1 failed with \"invalid type: integer\n  as u128\" up to 2^128, and above that fell through to the float parse\n  (`1e39`, or text when written in hex). Untyped reads now fail with\n  \"integer `N` is out of range\" for all of them; the emitter quotes\n  such strings so they read back as text. A typed u128/i128 field\n  still reads what fits it. The README's subset table names the limit.\n\nyaml-test-suite at 6e6c296a: matched 162 -> 167, refused 94 -> 89,\n0 wrong; the MATCHED ratchet and README counts move with it.\n`cargo test -p rivet-core` passes on the CST change.\n\nFixes: REQ-346\nRefs: #1259\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* fix(yaml): a flow pair's value may start on the next line; a quoted value ends at its quote\n\nMutation testing on #1378 left three mutants alive in parse_flow_pair and\ncolon_follows. Writing the tests that kill them found two misreads in the\nnew pair code:\n\n- `[a:\\n  c]` read as [{a: null}, \"c\"]. YAML's flow separation (6.7)\n  lets the value start on a later line, after comments; libyaml reads\n  [{a: c}]. The pair now skips whitespace, line breaks and comments\n  after the `:`.\n- `[a: 'q' b]` read as [{a: q}], dropping `b`. A quoted value now ends\n  at its closing quote, so the text after it is the sequence's item, as\n  `[a: [x] b]` already was.\n\nTests cover a space before the `:`, a flow-mapping value, the next-line\nand comment forms, and an alias value. Confirmed with cargo mutants on\nboth functions (--lib): 25 mutants, 0 missed. yaml-test-suite: 402\ncases, 0 wrong, counts unchanged.\n\nRefs: REQ-346\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-02T15:29:29Z",
          "tree_id": "5d8e3936b53b2e110c7499f4f9200b9aca3304a5",
          "url": "https://github.com/pulseengine/rivet/commit/d6aacc047bc960f719fca7081df64e1fa7e792bc"
        },
        "date": 1796228538191,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 82201,
            "range": "± 435",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 984957,
            "range": "± 11672",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 18308353,
            "range": "± 828758",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1603,
            "range": "± 15",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 19226,
            "range": "± 318",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 337939,
            "range": "± 4144",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 78,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 78,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 78,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2694018,
            "range": "± 23457",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 175508,
            "range": "± 1483",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 2039018,
            "range": "± 20616",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 38093833,
            "range": "± 987276",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 752005,
            "range": "± 7627",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 17272570,
            "range": "± 191353",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 1048266379,
            "range": "± 5711014",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3930,
            "range": "± 71",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 43039,
            "range": "± 235",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 965674,
            "range": "± 14015",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 55335,
            "range": "± 995",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 582031,
            "range": "± 15770",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 8980119,
            "range": "± 416110",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 904,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 12029,
            "range": "± 180",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 359638,
            "range": "± 2377",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 29528,
            "range": "± 229",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 169902,
            "range": "± 895",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1534861,
            "range": "± 12186",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": true,
          "id": "c24b5d6a032824dec162bf62b1a2bb4241ff2910",
          "message": "fix(yaml): refuse an explicit key (? a) in a flow collection (#1381)\n\n* fix(yaml): refuse an explicit key in a flow collection\n\n`?` followed by white space is the explicit-key indicator (YAML 1.2\n§6.9.2), never text. rivet-yaml refuses explicit keys in block context,\nbut in a flow collection the lexer handed `? a` back as a plain scalar,\nso `{? a : b}` read as `{\"? a\": \"b\"}` and `[? a]` as `[\"? a\"]` (#1254).\n`refuse_unsupported`, which already catches tags, now refuses a plain\nscalar that is `?` or starts with `? `/`?\\t`, wherever it sits, with\nline and column. `?x` and a quoted `'? a'` read as before.\n\nyaml-test-suite at 6e6c296a: 162 matched, 94 refused (unchanged, so no\nvalid case moved), 0 wrong; invalid rejected 69 -> 71, invalid\naccepted 25 -> 23. The ratchets, README counts and the subset table\nrow move with it.\n\nFixes: REQ-346\nRefs: #1254\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* test(cli): yaml to-json reports an explicit key at its `?`\n\n#1254 refuses an explicit key when the scalar starts with `? `, so the\nblock form `? [a]\\n: 1` is now refused at 1:1 (the indicator) instead of\n2:1 (the `:` line). The CLI test pinned 2:1 for all three refusals; it\nnow names each case's position. Confirmed with the full cli_commands\nsuite: 275 passed.\n\nVerifies: REQ-408\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-02T18:32:55Z",
          "tree_id": "7db55e89c177e8aee86d555959d17eb82bf7afbe",
          "url": "https://github.com/pulseengine/rivet/commit/c24b5d6a032824dec162bf62b1a2bb4241ff2910"
        },
        "date": 1796239051000,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 68420,
            "range": "± 1176",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 727775,
            "range": "± 11516",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 17114162,
            "range": "± 1610058",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1485,
            "range": "± 7",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 17401,
            "range": "± 150",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 273346,
            "range": "± 2767",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 75,
            "range": "± 1",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 75,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 76,
            "range": "± 0",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 2045820,
            "range": "± 16038",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 130416,
            "range": "± 3721",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1533049,
            "range": "± 28197",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 34059129,
            "range": "± 2679356",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 576237,
            "range": "± 1374",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12937209,
            "range": "± 322534",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 827359627,
            "range": "± 11521519",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 3388,
            "range": "± 74",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 35756,
            "range": "± 323",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 668985,
            "range": "± 58363",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 46588,
            "range": "± 540",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 522784,
            "range": "± 32032",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 9509361,
            "range": "± 1206281",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 854,
            "range": "± 6",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 11132,
            "range": "± 199",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 201946,
            "range": "± 2944",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 20736,
            "range": "± 507",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 123847,
            "range": "± 2644",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1122346,
            "range": "± 31633",
            "unit": "ns/iter"
          }
        ]
      },
      {
        "commit": {
          "author": {
            "email": "ralf_beier@me.com",
            "name": "Ralf Anton Beier",
            "username": "avrabe"
          },
          "committer": {
            "email": "noreply@github.com",
            "name": "GitHub",
            "username": "web-flow"
          },
          "distinct": false,
          "id": "be9f522f6d577b305ebc53862dd5813aea4ee206",
          "message": "feat(release): verify-on lists where a requirement must pass under require: results (#1382)\n\n* feat(release): verify-on lists where a requirement must pass; require: results needs each\n\nStep 2 of #1241, with the design the maintainer chose: a declared field\nrather than a list derived from variant bindings (DD-085).\n\n`fields: { verify-on: [macos-arm64, rpi5] }` (or one name) lists\nenvironments, matched exactly against a results file's\n`run.environment`. `Evidence::require_environments` records each listed\nenvironment with no passing latest result in `not_exercised_on` and\nturns Passing into NotExercised; Failing and NoResults keep their state.\nA pass with no environment matches no name. `verify_on` keeps a\nnon-text entry as its YAML text, so a malformed list matches nothing\nand withholds rather than being dropped.\n\n`rivet release status` under `require: results` applies it per\nartifact. The not-ready listing says \"not exercised on rpi5\n(verify-on)\", appended to the failing / no-result reasons when those\napply, and the JSON row gains `not_exercised_on`, only in that mode and\nonly when non-empty. Artifacts without the field read as before.\n\nThe recorded-results topic documents the field and now says that the\nlatest result is kept per environment (REQ-417); release-status lists\nthe new reason. docs/reference is regenerated.\n\nConfirmed with the two new result_trace unit tests and the CLI test\nrelease_status_require_results_needs_a_pass_on_each_verify_on_environment\n(not cuttable naming rpi5, then cuttable once an rpi5 pass is\nrecorded). Negative control: without the require_environments call in\nrelease.rs the CLI test fails at its first assertion. cli_commands\n(276) and rivet-core --lib (1444) pass; clippy --all-targets, fmt,\nvalidate, docs check and the traceability ratchet are clean.\n\nImplements: REQ-429\nRefs: REQ-417, REQ-413, DD-085, #1241\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n* fix(release): keep Evidence's public shape; require_environments returns what is missing\n\nSemver Checks failed on #1382: Evidence is exhaustively constructible\nthrough rivet-core's public API, so the added `not_exercised_on` field is\na major change (constructible_struct_adds_field). The field is gone.\n`Evidence::require_environments(&mut self, required)` now updates the\nstate as before and returns the environments with no pass; release.rs\nkeeps them beside the evidence. Text, JSON and readiness are unchanged.\n\nConfirmed with result_trace unit tests (17 passed), the cli_commands\nsuite (276 passed) and clippy --all-targets -D warnings.\n\nImplements: REQ-429\n\nCo-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>\nClaude-Session: https://claude.ai/code/session_015HMQUV3u86jN2hmCtXNTc9\n\n---------\n\nCo-authored-by: Claude Opus 5.5 <noreply@anthropic.com>",
          "timestamp": "2026-12-02T20:16:07Z",
          "tree_id": "35d753fffb1249a2236c3ddf3964baf2b68bf380",
          "url": "https://github.com/pulseengine/rivet/commit/be9f522f6d577b305ebc53862dd5813aea4ee206"
        },
        "date": 1796244317746,
        "tool": "cargo",
        "benches": [
          {
            "name": "store_insert/100",
            "value": 58524,
            "range": "± 4103",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/1000",
            "value": 679735,
            "range": "± 3806",
            "unit": "ns/iter"
          },
          {
            "name": "store_insert/10000",
            "value": 9605256,
            "range": "± 565171",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/100",
            "value": 1148,
            "range": "± 86",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/1000",
            "value": 13684,
            "range": "± 509",
            "unit": "ns/iter"
          },
          {
            "name": "store_lookup/10000",
            "value": 307472,
            "range": "± 28379",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/100",
            "value": 56,
            "range": "± 5",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/1000",
            "value": 56,
            "range": "± 2",
            "unit": "ns/iter"
          },
          {
            "name": "store_by_type/10000",
            "value": 55,
            "range": "± 3",
            "unit": "ns/iter"
          },
          {
            "name": "schema_load_and_merge",
            "value": 1907958,
            "range": "± 93986",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/100",
            "value": 133669,
            "range": "± 6490",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/1000",
            "value": 1530491,
            "range": "± 72667",
            "unit": "ns/iter"
          },
          {
            "name": "link_graph_build/10000",
            "value": 21121990,
            "range": "± 1420694",
            "unit": "ns/iter"
          },
          {
            "name": "validate/100",
            "value": 520773,
            "range": "± 27510",
            "unit": "ns/iter"
          },
          {
            "name": "validate/1000",
            "value": 12388273,
            "range": "± 598100",
            "unit": "ns/iter"
          },
          {
            "name": "validate/10000",
            "value": 747028417,
            "range": "± 29770006",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/100",
            "value": 2711,
            "range": "± 39",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/1000",
            "value": 29715,
            "range": "± 903",
            "unit": "ns/iter"
          },
          {
            "name": "traceability_matrix/10000",
            "value": 772001,
            "range": "± 22726",
            "unit": "ns/iter"
          },
          {
            "name": "diff/100",
            "value": 38593,
            "range": "± 2550",
            "unit": "ns/iter"
          },
          {
            "name": "diff/1000",
            "value": 429892,
            "range": "± 5896",
            "unit": "ns/iter"
          },
          {
            "name": "diff/10000",
            "value": 5534280,
            "range": "± 247322",
            "unit": "ns/iter"
          },
          {
            "name": "query/100",
            "value": 612,
            "range": "± 30",
            "unit": "ns/iter"
          },
          {
            "name": "query/1000",
            "value": 8953,
            "range": "± 587",
            "unit": "ns/iter"
          },
          {
            "name": "query/10000",
            "value": 258762,
            "range": "± 11099",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/10",
            "value": 19539,
            "range": "± 1061",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/100",
            "value": 116063,
            "range": "± 6888",
            "unit": "ns/iter"
          },
          {
            "name": "document_parse/1000",
            "value": 1038264,
            "range": "± 37925",
            "unit": "ns/iter"
          }
        ]
      }
    ]
  }
}