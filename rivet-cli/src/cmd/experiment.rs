//! `rivet experiment freeze` — pre-register an experiment card (#1385,
//! REQ-430). The checks live in `rivet_core::experiment`; `rivet validate`
//! runs them on every load.

use anyhow::Result;
use rivet_core::experiment;

use crate::{Cli, ProjectContext, validate_format};

/// Freeze `id` for `tag`: write the card's `frozen` block and status
/// `approved`. Creating the tag stays with the user, so the command prints
/// the two git steps that follow.
pub(crate) fn cmd_experiment_freeze(cli: &Cli, id: &str, tag: &str, format: &str) -> Result<bool> {
    validate_format(format, &["text", "json"])?;
    let ctx = ProjectContext::load(cli)?;
    let file = ctx
        .store
        .get(id)
        .and_then(|a| a.source_file.clone())
        .ok_or_else(|| anyhow::anyhow!("no artifact `{id}` with a source file in this project"))?;
    rivet_core::own_files::check_file(&cli.project, &file)?;
    let out = experiment::freeze_card_in_file(
        id,
        tag,
        &file,
        &ctx.store,
        &ctx.schema,
        &cli.project,
        &experiment::ExperimentScope::of_config(&ctx.config),
    )?;
    let f = &out.frozen;
    if format == "json" {
        let v = serde_json::json!({
            "command": "experiment freeze",
            "id": id,
            "file": file.display().to_string(),
            "tag": f.tag,
            "card_sha256": f.card_sha256,
            "judge_sha256": f.judge_sha256,
        });
        println!("{}", serde_json::to_string_pretty(&v)?);
    } else {
        println!("froze {id} in {}", file.display());
        println!("  card-sha256:  {}", f.card_sha256);
        println!("  judge-sha256: {}", f.judge_sha256);
        println!("next: commit the card, then tag that commit (runs count only from it):");
        // Quoted for a shell; `git add` first, so a new file is committed too.
        let quoted = format!("'{}'", file.display().to_string().replace('\'', "'\\''"));
        println!("  git add -- {quoted}");
        println!("  git commit -S -m \"experiment: freeze {id}\" -- {quoted}");
        println!("  git tag -s {} -m \"experiment {id}\"", f.tag);
    }
    Ok(true)
}
