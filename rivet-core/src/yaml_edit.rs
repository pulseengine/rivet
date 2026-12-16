//! Indentation-aware YAML editor for safe artifact file modification.
//!
//! The previous approach in `mutate.rs` used `find()` + string insertion which
//! broke when the YAML structure was non-trivial (wrong indentation, fields
//! placed outside artifact blocks).
//!
//! `YamlEditor` understands YAML indentation structure and performs all edits
//! within the correct indentation context, guaranteeing:
//! - Lossless roundtrip: `parse(content).to_string() == content`
//! - Correct indentation for inserted fields / links
//! - Block boundaries respected (edits never leak outside an artifact)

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

/// An indentation-aware, line-based YAML editor for artifact files.
///
/// This is **not** a full YAML parser. It handles only the subset used in
/// rivet artifact files (the `artifacts:` list-of-mappings format).
#[derive(Debug, Clone)]
pub struct YamlEditor {
    lines: Vec<String>,
}

impl YamlEditor {
    /// Parse YAML content into an editor. Every line is preserved exactly,
    /// including comments, blank lines, and trailing whitespace.
    pub fn parse(content: &str) -> Self {
        let lines: Vec<String> = content.lines().map(String::from).collect();
        Self { lines }
    }

    /// Find the line range `[start, end)` for the artifact with the given ID.
    ///
    /// The artifact block starts at the `- id: <ID>` line and extends until
    /// the next list item at the same (or lesser) indentation, or EOF.
    pub fn find_artifact_block(&self, id: &str) -> Option<(usize, usize)> {
        let id_pattern = format!("- id: {id}");

        let mut start = None;
        let mut dash_indent = 0;

        for (i, line) in self.lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed == id_pattern || trimmed == format!("{id_pattern} ") {
                // Also accept trailing space (unlikely but defensive)
                start = Some(i);
                dash_indent = line.len() - line.trim_start().len();
                continue;
            }
            // More robust: match allowing for quotes around the id
            if start.is_none() {
                // Check for `- id: "ID"` or `- id: 'ID'`
                let quoted_double = format!("- id: \"{id}\"");
                let quoted_single = format!("- id: '{id}'");
                if trimmed == quoted_double || trimmed == quoted_single {
                    start = Some(i);
                    dash_indent = line.len() - line.trim_start().len();
                    continue;
                }
            }

            if let Some(s) = start {
                if i == s {
                    continue;
                }
                // An empty line does not end the block
                if trimmed.is_empty() {
                    continue;
                }
                let this_indent = line.len() - line.trim_start().len();
                // A new list item at the same or lesser indentation ends the block
                if trimmed.starts_with("- ") && this_indent <= dash_indent {
                    return Some((s, i));
                }
                // A top-level key (no leading dash) at lesser/equal indent ends the block
                if this_indent <= dash_indent && !trimmed.starts_with('-') {
                    return Some((s, i));
                }
            }
        }

        start.map(|s| (s, self.lines.len()))
    }

    /// Return the indentation of a field line within an artifact block.
    /// This is the indent of the `- id:` line plus some offset for continuation
    /// fields (typically +4 for 2-space YAML with `- ` prefix).
    fn field_indent(&self, block_start: usize) -> usize {
        let start_line = &self.lines[block_start];
        let dash_indent = start_line.len() - start_line.trim_start().len();
        // The `- ` takes 2 chars, so fields are at dash_indent + 2 + (yaml indent, typically 2)
        // But let's detect from actual content: look at the second line
        for line in self.lines.iter().skip(block_start + 1) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            // If the line is a continuation field (type:, title:, status:, etc.)
            let this_indent = line.len() - line.trim_start().len();
            if this_indent > dash_indent {
                return this_indent;
            }
            break;
        }
        // Fallback: dash_indent + 4 (standard 2-space YAML)
        dash_indent + 4
    }

    /// Find a field line within an artifact block.
    /// Returns the line index if found.
    fn find_field_in_block(
        &self,
        block_start: usize,
        block_end: usize,
        key: &str,
    ) -> Option<usize> {
        let field_indent = self.field_indent(block_start);
        let key_prefix = format!("{key}:");
        for (i, line) in self
            .lines
            .iter()
            .enumerate()
            .take(block_end)
            .skip(block_start + 1)
        {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let this_indent = line.len() - line.trim_start().len();
            if this_indent == field_indent && (trimmed.starts_with(&key_prefix)) {
                return Some(i);
            }
        }
        None
    }

    /// Remove a field from an artifact block, including any continuation
    /// lines (block scalars, nested block mappings, block-style lists).
    ///
    /// Returns `Ok(true)` if the field existed and was removed, `Ok(false)`
    /// if the field was not present (which is also the backlog state for a
    /// never-released artifact, so callers of `--set-release ""` can treat
    /// it as success either way).
    ///
    /// Uses the same `field_block_end` extent helper as `set_field`, so a
    /// removal of a multi-line field (hypothetically a block-literal
    /// `description:`) consumes the whole block and does not orphan
    /// deeper-indented children into the next field's scope.
    pub fn remove_field(&mut self, id: &str, key: &str) -> Result<bool, String> {
        let (block_start, block_end) = self
            .find_artifact_block(id)
            .ok_or_else(|| format!("artifact '{id}' not found"))?;

        let field_indent = self.field_indent(block_start);
        if let Some(field_line) = self.find_field_in_block(block_start, block_end, key) {
            let scalar_end = self.field_block_end(field_line, block_end, field_indent);
            self.lines.drain(field_line..scalar_end);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Set a scalar field value within an artifact block.
    ///
    /// If the field already exists, its value is replaced (including any
    /// block-scalar continuation lines). If it does not exist, a new line
    /// is inserted at the correct indentation.
    ///
    /// `value` may contain embedded `\n` characters — each becomes its own
    /// line. This supports rendering of YAML block-literal scalars where
    /// the caller pre-indents continuation lines (see `yaml_render_scalar_value`).
    pub fn set_field(&mut self, id: &str, key: &str, value: &str) -> Result<(), String> {
        let (block_start, block_end) = self
            .find_artifact_block(id)
            .ok_or_else(|| format!("artifact '{id}' not found"))?;

        let field_indent = self.field_indent(block_start);
        let indent_str = " ".repeat(field_indent);

        // Render the field as one or more lines. The first line is
        // `<indent><key>: <first-value-line>`; subsequent value lines (if the
        // value contains '\n') are kept verbatim — callers are responsible
        // for their indentation (block-literal continuation lines must be
        // indented deeper than the key).
        let rendered = format!("{indent_str}{key}: {value}");
        let new_lines: Vec<String> = rendered.split('\n').map(str::to_string).collect();

        if let Some(field_line) = self.find_field_in_block(block_start, block_end, key) {
            // Replace existing field AND its full on-disk extent — block
            // scalars (`|`/`>`), nested block mappings, and block-style LISTS
            // (e.g. a multi-line `tags:`). `field_block_end` consumes all
            // deeper-indented continuation lines. A narrower scalar-only
            // helper used to live here and handled only the `|`/`>` case, so
            // replacing a block-list `tags:` (via `--add-tag`/`--remove-tag`)
            // orphaned the `- item` children and corrupted the whole file
            // (#618, same class as #573/#613).
            let scalar_end = self.field_block_end(field_line, block_end, field_indent);
            self.lines.splice(field_line..scalar_end, new_lines);
        } else {
            // Insert new field. Place it after the last simple field before
            // any `links:`, `fields:`, or `tags:` section — or at the end
            // of the block.
            let insert_at = self.find_insert_position(block_start, block_end, key);
            for (i, line) in new_lines.into_iter().enumerate() {
                self.lines.insert(insert_at + i, line);
            }
        }

        Ok(())
    }

    /// End (exclusive) of a field's on-disk extent, consuming any continuation
    /// lines indented deeper than the field key — covering ALL multi-line
    /// shapes: block scalars (`|`/`>`), nested block MAPPINGS (e.g.
    /// `provenance:` with its `created-by`/`model` children), and block-style
    /// LISTS (e.g. a multi-line `tags:`). This is the ONLY extent helper —
    /// both the insert path (`find_insert_position`) and the replace path
    /// (`set_field`) use it, so a new field can neither be spliced *inside* a
    /// block (the `--set-release`/`--set-field` regression on a trailing
    /// `provenance:`/`links:` block) nor orphan a replaced block-list's items
    /// (the `--add-tag`/`--remove-tag` corruption, #618).
    /// The end of the field that starts at `start` and runs to `end`, with
    /// its trailing blank lines left out. Those blank lines separate this
    /// artifact from the next one, so a rewrite of the field keeps them
    /// (#1358). `start` is the field's key line, so it is never blank.
    fn end_before_trailing_blanks(&self, start: usize, end: usize) -> usize {
        self.lines
            .get(start..end)
            .and_then(|range| range.iter().rposition(|l| !l.trim().is_empty()))
            .map_or(end, |last| start.saturating_add(last).saturating_add(1))
    }

    fn field_block_end(&self, field_line: usize, block_end: usize, field_indent: usize) -> usize {
        let mut end = field_line + 1;
        while end < block_end {
            let line = &self.lines[end];
            if line.trim().is_empty() {
                // A blank line belongs to a block scalar (`>`/`|`) only when a
                // deeper-indented line follows it. Peek past the run of blanks:
                // if the next non-blank line is still inside the block, the
                // blanks are part of the scalar; otherwise the block has ended.
                // Without this, a folded/literal scalar with an internal blank
                // line is truncated and the new field gets spliced *inside* it,
                // corrupting the YAML (#613 — `--set-release` on an artifact
                // with a folded `description:`).
                let mut peek = end + 1;
                while peek < block_end && self.lines[peek].trim().is_empty() {
                    peek += 1;
                }
                if peek < block_end {
                    let next = &self.lines[peek];
                    let next_indent = next.len() - next.trim_start().len();
                    if next_indent > field_indent {
                        end = peek + 1;
                        continue;
                    }
                }
                break;
            }
            let indent = line.len() - line.trim_start().len();
            if indent > field_indent {
                end += 1;
            } else {
                break;
            }
        }
        end
    }

    /// Find the best position to insert a new field.
    ///
    /// Strategy: insert after the last existing "simple" field (id, type,
    /// title, status, description) and before complex sections (tags, links,
    /// fields). If the key itself is one of the complex ones, insert at the
    /// appropriate position.
    fn find_insert_position(&self, block_start: usize, block_end: usize, key: &str) -> usize {
        let field_indent = self.field_indent(block_start);

        // Preferred ordering of base fields
        let base_order = ["id", "type", "title", "status", "description"];
        let complex_keys = ["tags", "links", "fields"];

        // Find the position of each known field
        let mut last_base_end = block_start + 1; // after `- id:` line at minimum

        for i in (block_start + 1)..block_end {
            let line = &self.lines[i];
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let this_indent = line.len() - line.trim_start().len();
            if this_indent != field_indent {
                continue;
            }
            // Extract key name
            if let Some(k) = trimmed.split(':').next() {
                if base_order.contains(&k) || (!complex_keys.contains(&k) && !k.starts_with("- ")) {
                    // Consume the whole field, including nested block-mapping
                    // children (e.g. `provenance:`), so the insert lands AFTER
                    // the block, not inside it.
                    let end = self.field_block_end(i, block_end, field_indent);
                    last_base_end = end;
                }
            }
        }

        // For base fields like "status", insert after the last base field
        if base_order.contains(&key) {
            // Try to respect ordering: find the right position
            if let Some(my_pos) = base_order.iter().position(|&k| k == key) {
                // Find the last field that comes before this key in the ordering
                for check_key in base_order[..my_pos].iter().rev() {
                    if let Some(line_idx) =
                        self.find_field_in_block(block_start, block_end, check_key)
                    {
                        return self.field_block_end(line_idx, block_end, field_indent);
                    }
                }
            }
            return last_base_end;
        }

        last_base_end
    }

    /// Add a link to an artifact's `links:` array.
    ///
    /// If the `links:` section exists, the new link is appended to it.
    /// If not, a new `links:` section is created at the end of the artifact
    /// block (before any trailing blank lines).
    pub fn add_link(&mut self, id: &str, link_type: &str, target: &str) -> Result<(), String> {
        let (block_start, block_end) = self
            .find_artifact_block(id)
            .ok_or_else(|| format!("artifact '{id}' not found"))?;

        let field_indent = self.field_indent(block_start);
        let indent_str = " ".repeat(field_indent);
        let link_item_indent = " ".repeat(field_indent + 2);

        if let Some(links_line) = self.find_field_in_block(block_start, block_end, "links") {
            // The new entry follows the last line of the links section (the
            // lines deeper than `links:`). Blank lines after it stay after
            // the new entry: inserting past them put the link below the
            // blank line that separates two artifacts (#1245).
            let links_indent = field_indent;
            let mut insert_at = links_line + 1;
            for (i, line) in self
                .lines
                .iter()
                .enumerate()
                .take(block_end)
                .skip(links_line + 1)
            {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let this_indent = line.len() - line.trim_start().len();
                if this_indent <= links_indent {
                    break;
                }
                insert_at = i + 1;
            }
            // Insert new link entries
            let type_line = format!("{link_item_indent}- type: {link_type}");
            let target_line = format!("{link_item_indent}  target: {target}");
            self.lines.insert(insert_at, target_line);
            self.lines.insert(insert_at, type_line);
        } else {
            // No links section — create one at the end of the block,
            // before trailing blank lines.
            let mut insert_at = block_end;
            while insert_at > block_start + 1
                && self
                    .lines
                    .get(insert_at - 1)
                    .is_some_and(|l| l.trim().is_empty())
            {
                insert_at -= 1;
            }
            let links_header = format!("{indent_str}links:");
            let type_line = format!("{link_item_indent}- type: {link_type}");
            let target_line = format!("{link_item_indent}  target: {target}");
            self.lines.insert(insert_at, target_line);
            self.lines.insert(insert_at, type_line);
            self.lines.insert(insert_at, links_header);
        }

        Ok(())
    }

    /// Remove a specific link from an artifact's `links:` array.
    ///
    /// Matches on both `type` and `target`. If the `links:` section becomes
    /// empty after removal, the `links:` header line is also removed.
    pub fn remove_link(&mut self, id: &str, link_type: &str, target: &str) -> Result<(), String> {
        let (block_start, block_end) = self
            .find_artifact_block(id)
            .ok_or_else(|| format!("artifact '{id}' not found"))?;

        let links_line = self
            .find_field_in_block(block_start, block_end, "links")
            .ok_or_else(|| format!("artifact '{id}' has no links section"))?;

        let field_indent = self.field_indent(block_start);
        let links_content_indent = field_indent + 2;

        // Find the link to remove: scan for `- type: <link_type>` followed by
        // `target: <target>` within the links section.
        let mut link_start = None;
        let mut link_end = None;
        let mut i = links_line + 1;
        while i < block_end {
            let line = &self.lines[i];
            let trimmed = line.trim();
            if trimmed.is_empty() {
                i += 1;
                continue;
            }
            let this_indent = line.len() - line.trim_start().len();
            if this_indent < links_content_indent {
                break;
            }
            // Match `- type: <link_type>`
            if trimmed == format!("- type: {link_type}") && this_indent == links_content_indent {
                // Check next non-empty line for `target: <target>`
                let mut j = i + 1;
                while j < block_end && self.lines[j].trim().is_empty() {
                    j += 1;
                }
                if j < block_end && self.lines[j].trim() == format!("target: {target}") {
                    link_start = Some(i);
                    link_end = Some(j + 1);
                    break;
                }
            }
            i += 1;
        }

        let link_start = link_start.ok_or_else(|| {
            format!("link '{link_type} -> {target}' not found in artifact '{id}'")
        })?;
        let link_end = link_end.unwrap();

        // Remove the link lines
        self.lines.drain(link_start..link_end);

        // Check if the links section is now empty (only header remains)
        // Recalculate block boundaries after the drain
        let (_, new_block_end) = self
            .find_artifact_block(id)
            .expect("artifact must still exist after link removal");
        let links_line = self.find_field_in_block(block_start, new_block_end, "links");
        if let Some(ll) = links_line {
            let mut has_content = false;
            let mut k = ll + 1;
            while k < new_block_end {
                let line = &self.lines[k];
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    k += 1;
                    continue;
                }
                let this_indent = line.len() - line.trim_start().len();
                if this_indent <= field_indent {
                    break;
                }
                has_content = true;
                break;
            }
            if !has_content {
                self.lines.remove(ll);
            }
        }

        Ok(())
    }

    /// Remove an entire artifact block (including any preceding blank line
    /// that separates it from the previous artifact).
    pub fn remove_artifact(&mut self, id: &str) -> Result<(), String> {
        let (block_start, block_end) = self
            .find_artifact_block(id)
            .ok_or_else(|| format!("artifact '{id}' not found"))?;

        // Also remove a preceding blank line if it exists (visual separator)
        let remove_start = if block_start > 0 && self.lines[block_start - 1].trim().is_empty() {
            block_start - 1
        } else {
            block_start
        };

        self.lines.drain(remove_start..block_end);

        Ok(())
    }

    /// Set or replace provenance metadata on an artifact.
    ///
    /// If a `provenance:` section already exists, it is replaced entirely.
    /// If not, one is appended at the end of the artifact block (before any
    /// trailing blank lines).
    pub fn set_provenance(
        &mut self,
        id: &str,
        created_by: &str,
        model: Option<&str>,
        session_id: Option<&str>,
        timestamp: Option<&str>,
        reviewed_by: Option<&str>,
    ) -> Result<(), String> {
        let (block_start, block_end) = self
            .find_artifact_block(id)
            .ok_or_else(|| format!("artifact '{id}' not found"))?;

        let field_indent = self.field_indent(block_start);
        let indent_str = " ".repeat(field_indent);
        let sub_indent = " ".repeat(field_indent + 2);

        // Build the provenance lines
        let mut prov_lines = Vec::new();
        prov_lines.push(format!("{indent_str}provenance:"));
        prov_lines.push(format!("{sub_indent}created-by: {created_by}"));
        if let Some(m) = model {
            prov_lines.push(format!("{sub_indent}model: {m}"));
        }
        if let Some(sid) = session_id {
            prov_lines.push(format!("{sub_indent}session-id: {sid}"));
        }
        if let Some(ts) = timestamp {
            prov_lines.push(format!("{sub_indent}timestamp: {ts}"));
        }
        if let Some(rb) = reviewed_by {
            prov_lines.push(format!("{sub_indent}reviewed-by: {rb}"));
        }

        // Check if provenance section already exists
        if let Some(prov_line) = self.find_field_in_block(block_start, block_end, "provenance") {
            // Find the extent of the provenance block (all deeper-indented lines)
            let mut prov_end = prov_line + 1;
            while prov_end < block_end {
                let line = &self.lines[prov_end];
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    prov_end += 1;
                    continue;
                }
                let this_indent = line.len() - line.trim_start().len();
                if this_indent <= field_indent {
                    break;
                }
                prov_end += 1;
            }
            let prov_end = self.end_before_trailing_blanks(prov_line, prov_end);
            // Replace the old provenance block
            self.lines.splice(prov_line..prov_end, prov_lines);
        } else {
            // Insert at the end of the block, before trailing blank lines
            let mut insert_at = block_end;
            while insert_at > block_start + 1
                && self
                    .lines
                    .get(insert_at - 1)
                    .is_some_and(|l| l.trim().is_empty())
            {
                insert_at -= 1;
            }
            for (i, line) in prov_lines.into_iter().enumerate() {
                self.lines.insert(insert_at + i, line);
            }
        }

        Ok(())
    }

    /// Merge into an artifact's `provenance:` block, preserving every
    /// sub-field the caller does not supply.
    ///
    /// This is the counterpart to [`Self::set_provenance`], which replaces the
    /// block wholesale. Replacement is the wrong default for `rivet stamp`:
    /// the documented hook invocation passes `--created-by` alone, so a
    /// replace erased `provenance.model` on 270 artifacts and `session-id` on
    /// 4 in this repository's own tree, and advanced `timestamp` on 575 (#912).
    ///
    /// Rules:
    /// - `created-by`: the caller's value wins when supplied; the existing
    ///   value survives when not, and `ai-assisted` is written only when the
    ///   artifact has no `created-by` yet. Writing the default over a stored
    ///   value turned `created-by: human` into `ai-assisted` whenever a
    ///   reviewer was recorded with `rivet stamp <ID> --reviewed-by` (#1358).
    /// - `model`, `session-id`, `reviewed-by`: the caller's value wins when
    ///   supplied; the existing value survives when not.
    /// - `timestamp` is CREATE-ONLY. `model.rs` documents it as the timestamp
    ///   *of creation* and the Polarion export maps it to `WorkItem.created`,
    ///   so an existing value is preserved even when the caller supplies one.
    ///   Use [`Self::set_provenance`] to deliberately re-stamp.
    /// - Any other sub-field — notably the nested `federation:` block from
    ///   `rivet supplier pull`, for which there is no parameter — is carried
    ///   over verbatim, including its continuation lines.
    pub fn merge_provenance(
        &mut self,
        id: &str,
        created_by: Option<&str>,
        model: Option<&str>,
        session_id: Option<&str>,
        timestamp: Option<&str>,
        reviewed_by: Option<&str>,
    ) -> Result<(), String> {
        let (block_start, block_end) = self
            .find_artifact_block(id)
            .ok_or_else(|| format!("artifact '{id}' not found"))?;

        let field_indent = self.field_indent(block_start);
        let sub_indent = " ".repeat(field_indent.saturating_add(2));

        // Read the existing block, if any, before mutating anything.
        let existing = self.find_field_in_block(block_start, block_end, "provenance");
        let mut old_scalars: std::collections::BTreeMap<String, String> =
            std::collections::BTreeMap::new();
        let mut carried: Vec<String> = Vec::new();

        if let Some(prov_line) = existing {
            let mut prov_end = prov_line.saturating_add(1);
            while prov_end < block_end {
                let line = &self.lines[prov_end];
                if !line.trim().is_empty() {
                    let this_indent = line.len().saturating_sub(line.trim_start().len());
                    if this_indent <= field_indent {
                        break;
                    }
                }
                prov_end = prov_end.saturating_add(1);
            }

            // Flow style — `provenance: {created-by: x, model: y}` — keeps
            // everything on the `provenance:` line itself, so the block-style
            // walk below sees an empty body and would drop every sub-field.
            // 18 artifacts in this repository are written this way (#912).
            let head = self.lines[prov_line]
                .trim()
                .strip_prefix("provenance:")
                .unwrap_or("")
                .trim()
                .to_string();
            if head.starts_with('{') {
                let inner = head.strip_suffix('}').ok_or_else(|| {
                    format!(
                        "artifact '{id}': provenance is a multi-line flow mapping, which \
                         cannot be merged without reformatting it. Rewrite it as a block \
                         mapping, or use set_provenance to replace it deliberately."
                    )
                })?;
                for pair in inner.trim_start_matches('{').split(',') {
                    if let Some((k, v)) = pair.split_once(':') {
                        old_scalars.insert(k.trim().to_string(), v.trim().to_string());
                    }
                }
            }

            // Segment the body: a line at exactly sub_indent opens a
            // sub-field; deeper lines continue whichever one is open.
            let known = [
                "created-by",
                "model",
                "session-id",
                "timestamp",
                "reviewed-by",
            ];
            let mut carrying = false;
            for line in &self.lines[prov_line.saturating_add(1)..prov_end] {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let this_indent = line.len().saturating_sub(line.trim_start().len());
                if this_indent == sub_indent.len() {
                    let key = trimmed.split(':').next().unwrap_or("").trim();
                    if known.contains(&key) {
                        carrying = false;
                        let value = trimmed
                            .split_once(':')
                            .map(|(_, v)| v.trim())
                            .unwrap_or("")
                            .to_string();
                        old_scalars.insert(key.to_string(), value);
                    } else {
                        // Unknown sub-field (e.g. `federation:`) — carry it
                        // and everything nested beneath it.
                        carrying = true;
                        carried.push(line.clone());
                    }
                } else if carrying {
                    carried.push(line.clone());
                }
            }
        }

        // Caller wins where supplied; the stored value survives where not.
        let pick = |supplied: Option<&str>, key: &str| -> Option<String> {
            supplied
                .map(str::to_string)
                .or_else(|| old_scalars.get(key).cloned())
        };
        // Create-only: an existing creation timestamp is never advanced.
        let effective_timestamp = old_scalars
            .get("timestamp")
            .cloned()
            .or_else(|| timestamp.map(str::to_string));

        let created_by = pick(created_by, "created-by").unwrap_or_else(|| "ai-assisted".into());
        let mut prov_lines = vec![
            format!("{}provenance:", " ".repeat(field_indent)),
            format!("{sub_indent}created-by: {created_by}"),
        ];
        if let Some(m) = pick(model, "model") {
            prov_lines.push(format!("{sub_indent}model: {m}"));
        }
        if let Some(sid) = pick(session_id, "session-id") {
            prov_lines.push(format!("{sub_indent}session-id: {sid}"));
        }
        if let Some(ts) = effective_timestamp {
            prov_lines.push(format!("{sub_indent}timestamp: {ts}"));
        }
        if let Some(rb) = pick(reviewed_by, "reviewed-by") {
            prov_lines.push(format!("{sub_indent}reviewed-by: {rb}"));
        }
        prov_lines.extend(carried);

        if let Some(prov_line) = existing {
            let mut prov_end = prov_line.saturating_add(1);
            while prov_end < block_end {
                let line = &self.lines[prov_end];
                if !line.trim().is_empty() {
                    let this_indent = line.len().saturating_sub(line.trim_start().len());
                    if this_indent <= field_indent {
                        break;
                    }
                }
                prov_end = prov_end.saturating_add(1);
            }
            let prov_end = self.end_before_trailing_blanks(prov_line, prov_end);
            self.lines.splice(prov_line..prov_end, prov_lines);
        } else {
            let mut insert_at = block_end;
            while insert_at > block_start.saturating_add(1)
                && self
                    .lines
                    .get(insert_at.saturating_sub(1))
                    .is_some_and(|l| l.trim().is_empty())
            {
                insert_at = insert_at.saturating_sub(1);
            }
            for (i, line) in prov_lines.into_iter().enumerate() {
                self.lines.insert(insert_at.saturating_add(i), line);
            }
        }

        Ok(())
    }

    /// Serialize the editor contents back to a string.
    ///
    /// The output preserves the exact original formatting for any lines that
    /// were not modified.
    fn render_impl(&self) -> String {
        if self.lines.is_empty() {
            return String::new();
        }
        // Join with newlines and add trailing newline (standard for YAML files)
        let mut out = self.lines.join("\n");
        out.push('\n');
        out
    }
}

impl std::fmt::Display for YamlEditor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.render_impl())
    }
}

// ── Mutation helpers that bridge YamlEditor into the existing mutate API ──

use crate::error::Error;
use crate::model::Link;
use std::path::Path;

use super::mutate::ModifyParams;

/// Return `true` if a YAML scalar requires explicit quoting to be parsed back
/// as a plain string.
///
/// This errs on the safe side: any of the YAML "plain scalar" pitfalls
/// (leading indicators, `#`, `:`, `-`, `?`, quotes, commas, brackets, braces,
/// `&`, `*`, `!`, `|`, `>`, `@`, `` ` ``, `%`), values that look like YAML
/// 1.1 reserved words (`true`/`false`/`yes`/`no`/`null`/`~`), leading/trailing
/// whitespace, or things that parse as numbers — all force quoting.
fn yaml_plain_scalar_needs_quoting(s: &str) -> bool {
    if s.is_empty() {
        return true;
    }
    // Any control char / newline / tab → quote (caller of inline variant
    // should have picked block scalar; defensive).
    if s.chars().any(|c| c.is_control()) {
        return true;
    }
    // Leading whitespace is ambiguous.
    if s.starts_with(' ') || s.ends_with(' ') {
        return true;
    }
    // YAML indicator chars at the start.
    let first = s.chars().next().unwrap();
    if matches!(
        first,
        '#' | '&'
            | '*'
            | '!'
            | '|'
            | '>'
            | '\''
            | '"'
            | '%'
            | '@'
            | '`'
            | ','
            | '['
            | ']'
            | '{'
            | '}'
            | '?'
            | ':'
            | '-'
    ) {
        return true;
    }
    // `: ` or ` #` anywhere breaks plain scalars.
    if s.contains(": ") || s.contains(" #") {
        return true;
    }
    // Trailing colon → mapping key confusion.
    if s.ends_with(':') {
        return true;
    }
    // YAML 1.1 boolean / null literals (case-insensitive).
    let lower = s.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "true" | "false" | "yes" | "no" | "on" | "off" | "null" | "~"
    ) {
        return true;
    }
    // Pure number → would parse as number, not string.
    if s.parse::<f64>().is_ok() {
        return true;
    }
    false
}

/// Emit a YAML scalar suitable for use inline on the same line as a key
/// (e.g. `title: <value>`). Never produces a block scalar; multi-line input
/// is double-quoted with `\n` escapes. Callers that want block scalars for
/// multi-line text should use [`yaml_render_scalar_value`] instead.
pub(crate) fn yaml_quote_inline_scalar(s: &str) -> String {
    if yaml_plain_scalar_needs_quoting(s) || s.contains('\n') {
        yaml_double_quote(s)
    } else {
        s.to_string()
    }
}

/// Double-quote a YAML scalar, escaping backslash/double-quote/control chars
/// using the YAML double-quoted style.
fn yaml_double_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\x{:02X}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Render a YAML scalar value for use as the right-hand side of a key at
/// `field_indent`. Multi-line values use a block-literal scalar (`|`) with
/// continuation lines indented by `field_indent + 2`; single-line values
/// fall through to [`yaml_quote_inline_scalar`].
///
/// The returned string begins with the value — for multi-line it starts with
/// `|\n<indented content>`; for single-line it is the value or its quoted
/// form. The caller is expected to concatenate `"{key}: "` + result.
pub(crate) fn yaml_render_scalar_value(s: &str, field_indent: usize) -> String {
    if !s.contains('\n') {
        return yaml_quote_inline_scalar(s);
    }
    // Block-literal scalar preserves newlines exactly.
    let content_indent = " ".repeat(field_indent + 2);
    // Handle trailing newline: YAML's default chomp keeps a single trailing
    // newline; use `|-` if there is no trailing newline so round-tripping is
    // exact.
    let chomped = if s.ends_with('\n') { "|" } else { "|-" };
    let mut out = String::from(chomped);
    for line in s.split('\n') {
        out.push('\n');
        if line.is_empty() {
            // Blank lines must still appear; a literal empty line is fine
            // (it's just a newline at content_indent depth — YAML accepts a
            // truly empty line between block-scalar content lines).
        } else {
            out.push_str(&content_indent);
            out.push_str(line);
        }
    }
    // Strip the trailing empty-line artifact if the source ended in `\n`:
    // `split('\n')` on "a\n" yields ["a", ""], which our loop emits as
    // "\n{indent}a\n" — the trailing blank line is intentional because the
    // block-literal's default-chomp behaviour keeps exactly one newline.
    out
}

/// Modify an artifact in its YAML file using the safe editor.
pub fn modify_artifact_in_file(
    id: &str,
    params: &ModifyParams,
    file_path: &Path,
    store: &crate::store::Store,
    schema: &crate::schema::Schema,
) -> Result<(), Error> {
    let content = std::fs::read_to_string(file_path)
        .map_err(|e| Error::Io(format!("{}: {}", file_path.display(), e)))?;

    let new_content = modify_artifact_yaml(&content, id, params, store, schema)?;

    std::fs::write(file_path, &new_content)
        .map_err(|e| Error::Io(format!("{}: {}", file_path.display(), e)))?;

    Ok(())
}

/// Apply modify params to YAML content using `YamlEditor`.
pub fn modify_artifact_yaml(
    content: &str,
    id: &str,
    params: &ModifyParams,
    store: &crate::store::Store,
    schema: &crate::schema::Schema,
) -> Result<String, Error> {
    let mut editor = YamlEditor::parse(content);

    // Verify artifact exists in the file
    if editor.find_artifact_block(id).is_none() {
        return Err(Error::Validation(format!(
            "artifact '{id}' not found in file"
        )));
    }

    // Set title
    if let Some(ref new_title) = params.set_title {
        let quoted = yaml_quote_inline_scalar(new_title);
        editor
            .set_field(id, "title", &quoted)
            .map_err(Error::Validation)?;
    }

    // Set status
    if let Some(ref new_status) = params.set_status {
        let quoted = yaml_quote_inline_scalar(new_status);
        editor
            .set_field(id, "status", &quoted)
            .map_err(Error::Validation)?;
    }

    // Set release (top-level, first-class release-planning dimension — #516).
    // An empty value clears the release scope back to backlog: `rivet modify
    // --help` documents an "unassigned artifact is backlog", and the only way
    // to produce one with the earlier set-only logic was to hand-edit the
    // YAML — writing `release: ""` instead left a quoted empty string that
    // `rivet query '(= release "")'` still matched as a value rather than as
    // backlog (#1115).
    if let Some(ref new_release) = params.set_release {
        if new_release.is_empty() {
            editor
                .remove_field(id, "release")
                .map_err(Error::Validation)?;
        } else {
            let quoted = yaml_quote_inline_scalar(new_release);
            editor
                .set_field(id, "release", &quoted)
                .map_err(Error::Validation)?;
        }
    }

    // Set description (top-level). Multi-line values are emitted as a YAML
    // block-literal scalar; single-line values that contain YAML-significant
    // characters are double-quoted.
    if let Some(ref new_desc) = params.set_description {
        let (block_start, _) = editor
            .find_artifact_block(id)
            .ok_or_else(|| Error::Validation(format!("artifact '{id}' not found")))?;
        let field_indent = editor.field_indent(block_start);
        let rendered = yaml_render_scalar_value(new_desc, field_indent);
        editor
            .set_field(id, "description", &rendered)
            .map_err(Error::Validation)?;
    }

    // Handle tags
    if !params.add_tags.is_empty() || !params.remove_tags.is_empty() {
        let artifact = store
            .get(id)
            .ok_or_else(|| Error::Validation(format!("artifact '{id}' not found in store")))?;
        let mut current_tags = artifact.tags.clone();
        for tag in &params.remove_tags {
            current_tags.retain(|t| t != tag);
        }
        for tag in &params.add_tags {
            if !current_tags.contains(tag) {
                current_tags.push(tag.clone());
            }
        }
        if current_tags.is_empty() {
            // Remove the tags line entirely
            let (block_start, block_end) = editor.find_artifact_block(id).unwrap();
            if let Some(tags_line) = editor.find_field_in_block(block_start, block_end, "tags") {
                editor.lines.remove(tags_line);
            }
        } else {
            // Quote each tag before re-emitting the flow list. Without this, a
            // tag carrying a YAML flow indicator (`: `, `,`, `[`, `]`, `#`, …) —
            // e.g. a legitimately-quoted `"release: v1.0"` read back from the
            // store — is re-emitted bare (`release: v1.0`), which turns the flow
            // list into a map and makes the WHOLE FILE unparseable, silently
            // dropping every artifact in it. Mirrors the hardened `add` path
            // (mutate.rs) which quotes each tag via `yaml_quote_inline_scalar`.
            let tags_value = format!(
                "[{}]",
                current_tags
                    .iter()
                    .map(|t| yaml_quote_inline_scalar(t))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            editor
                .set_field(id, "tags", &tags_value)
                .map_err(Error::Validation)?;
        }
    }

    // Set custom fields
    for (key, value) in &params.set_fields {
        // Custom fields live under the `fields:` mapping. We need to handle
        // these differently — they are nested one level deeper.
        let (block_start, block_end) = editor.find_artifact_block(id).unwrap();
        let field_indent = editor.field_indent(block_start);

        // #687: block-style writes below used to emit the CLI-supplied value
        // RAW, so a value containing `: ` (or any other plain-scalar indicator
        // — `#`, leading `-`/`?`/`[`/`{`, …) produced invalid YAML. The parser
        // then failed on the whole file and every artifact in it silently
        // vanished. Route through the same helper the sibling setters
        // (`set_title`/`set_status`/`set_release`) use.
        let quoted_value = yaml_quote_inline_scalar(value);
        // REQ-385 / #1008: a field the schema declares boolean or numeric is
        // written as an unquoted typed scalar, so it parses back as that type.
        let typed = match store.get(id) {
            Some(a) => crate::mutate::typed_field_scalar(schema, &a.artifact_type, key, value)?,
            None => None,
        };
        let quoted_value = typed.clone().unwrap_or(quoted_value);

        if let Some(fields_line) = editor.find_field_in_block(block_start, block_end, "fields") {
            let sub_indent = field_indent + 2;

            // #573: if `fields:` is written in FLOW style (`fields: { a: 1 }`),
            // appending a block child below it yields a block key under a flow
            // mapping — invalid YAML. The file then fails to parse and EVERY
            // artifact in it silently vanishes (data loss). Normalize the inline
            // map to block style first: parse it with the real YAML parser,
            // set/replace the key, and re-emit each entry as a block sub-field.
            let after_colon = editor.lines[fields_line]
                .split_once("fields:")
                .map(|(_, rest)| rest.trim())
                .unwrap_or("");
            if after_colon.starts_with('{') {
                let mut map: rivet_yaml::Mapping =
                    rivet_yaml::from_str(after_colon).map_err(|e| {
                        Error::Validation(format!(
                            "parsing flow-style `fields:` map for '{id}': {e}"
                        ))
                    })?;
                let typed_value = match &typed {
                    Some(s) => rivet_yaml::from_str::<rivet_yaml::Value>(s).map_err(|e| {
                        Error::Validation(format!("typed value for '{key}' in '{id}': {e}"))
                    })?,
                    None => rivet_yaml::Value::String(value.clone()),
                };
                map.insert(rivet_yaml::Value::String(key.clone()), typed_value);
                let block = rivet_yaml::to_string(&map).map_err(|e| {
                    Error::Validation(format!("re-emitting `fields:` map for '{id}': {e}"))
                })?;
                let indent = " ".repeat(sub_indent);
                editor.lines.remove(fields_line);
                let mut at = fields_line;
                editor
                    .lines
                    .insert(at, format!("{}fields:", " ".repeat(field_indent)));
                at += 1;
                for l in block.lines() {
                    editor.lines.insert(at, format!("{indent}{l}"));
                    at += 1;
                }
                continue;
            }

            // Look for the sub-key within the fields mapping
            let sub_prefix = format!("{key}:");
            let mut found = false;
            for i in (fields_line + 1)..block_end {
                let line = &editor.lines[i];
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let this_indent = line.len() - line.trim_start().len();
                if this_indent <= field_indent {
                    break;
                }
                if this_indent == sub_indent && trimmed.starts_with(&sub_prefix) {
                    // #806: replace the sub-key's FULL on-disk extent, not just
                    // its first line. A block scalar (`|`/`>`/`|-`), a nested
                    // block mapping, or a block list under this key occupies
                    // continuation lines below it; assigning to `lines[i]` alone
                    // left them ORPHANED. That either folded them into the new
                    // value as a multi-line plain scalar (silent corruption —
                    // exit 0) or, when a body line contained `: `, produced an
                    // unparseable file, which drops every artifact in it.
                    //
                    // This is the same invariant `set_field` upholds via
                    // `field_block_end` (see #613/#618/#625) — the hardening was
                    // never propagated to this sibling path. The indent basis
                    // here is `sub_indent`, since custom fields live one level
                    // deeper, under `fields:`.
                    let extent_end = editor.field_block_end(i, block_end, sub_indent);
                    editor.lines.splice(
                        i..extent_end,
                        [format!("{}{key}: {quoted_value}", " ".repeat(sub_indent))],
                    );
                    found = true;
                    break;
                }
            }
            if !found {
                // Insert new sub-field at end of fields section
                let mut insert_at = fields_line + 1;
                while insert_at < block_end {
                    let line = &editor.lines[insert_at];
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        insert_at += 1;
                        continue;
                    }
                    let this_indent = line.len() - line.trim_start().len();
                    if this_indent <= field_indent {
                        break;
                    }
                    insert_at += 1;
                }
                editor.lines.insert(
                    insert_at,
                    format!("{}{key}: {quoted_value}", " ".repeat(sub_indent)),
                );
            }
        } else {
            // No `fields:` section — create one
            let mut insert_at = block_end;
            while insert_at > block_start + 1
                && editor
                    .lines
                    .get(insert_at - 1)
                    .is_some_and(|l| l.trim().is_empty())
            {
                insert_at -= 1;
            }
            let sub_indent = field_indent + 2;
            editor.lines.insert(
                insert_at,
                format!("{}{key}: {quoted_value}", " ".repeat(sub_indent)),
            );
            editor
                .lines
                .insert(insert_at, format!("{}fields:", " ".repeat(field_indent)));
        }
    }

    let out = editor.to_string();

    // #979: post-write parse gate. The primary block-scalar corruption class
    // (#573/#613/#618/#625/#806) is caught inside `field_block_end` and the
    // sibling extent helpers, but the reporter's second ask was that `modify`
    // never report success on a file it corrupted. A round-trip through
    // `serde_yaml` before we hand `out` back is the "re-parse the file it
    // wrote" check: any future regression that produces syntactically invalid
    // YAML fails here with the caller's id and the parser's own diagnostic,
    // rather than being written to disk and blamed on the next `rivet
    // validate` on a file the tool itself just wrote.
    rivet_yaml::from_str::<rivet_yaml::Value>(&out).map_err(|e| {
        Error::Validation(format!(
            "modify produced invalid YAML for '{id}' (post-write parse check): {e}"
        ))
    })?;

    Ok(out)
}

/// Add a link entry to an artifact in its YAML file using the safe editor.
pub fn add_link_to_file(source_id: &str, link: &Link, file_path: &Path) -> Result<(), Error> {
    let content = std::fs::read_to_string(file_path)
        .map_err(|e| Error::Io(format!("{}: {}", file_path.display(), e)))?;

    let new_content = add_link_yaml(&content, source_id, link)?;

    std::fs::write(file_path, new_content)
        .map_err(|e| Error::Io(format!("{}: {}", file_path.display(), e)))?;

    Ok(())
}

/// Add a link to an artifact in YAML text, returning the new text.
///
/// The pure half of [`add_link_to_file`] — reads nothing, writes nothing — so a
/// batch can compute every file before committing any of it (REQ-367).
///
/// # Errors
/// Returns [`Error::Validation`] if the source artifact is not in `content`.
pub fn add_link_yaml(content: &str, source_id: &str, link: &Link) -> Result<String, Error> {
    let mut editor = YamlEditor::parse(content);
    editor
        .add_link(source_id, &link.link_type, &link.target)
        .map_err(Error::Validation)?;
    Ok(editor.to_string())
}

/// Remove a link from an artifact in its YAML file using the safe editor.
pub fn remove_link_from_file(
    source_id: &str,
    link_type: &str,
    target_id: &str,
    file_path: &Path,
) -> Result<(), Error> {
    let content = std::fs::read_to_string(file_path)
        .map_err(|e| Error::Io(format!("{}: {}", file_path.display(), e)))?;

    let mut editor = YamlEditor::parse(&content);
    editor
        .remove_link(source_id, link_type, target_id)
        .map_err(Error::Validation)?;

    std::fs::write(file_path, editor.to_string())
        .map_err(|e| Error::Io(format!("{}: {}", file_path.display(), e)))?;

    Ok(())
}

/// Remove an artifact from its YAML file using the safe editor.
pub fn remove_artifact_from_file(artifact_id: &str, file_path: &Path) -> Result<(), Error> {
    let content = std::fs::read_to_string(file_path)
        .map_err(|e| Error::Io(format!("{}: {}", file_path.display(), e)))?;

    let mut editor = YamlEditor::parse(&content);
    editor
        .remove_artifact(artifact_id)
        .map_err(Error::Validation)?;

    std::fs::write(file_path, editor.to_string())
        .map_err(|e| Error::Io(format!("{}: {}", file_path.display(), e)))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_YAML: &str = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First requirement
    status: draft
    description: >
      Multi-line description
      that spans two lines.
    tags: [core, safety]
    fields:
      priority: must
      category: functional
    links:
      - type: satisfies
        target: SC-1
      - type: satisfies
        target: SC-3

  - id: REQ-002
    type: requirement
    title: Second requirement
    status: approved
    tags: [core]

  - id: REQ-003
    type: requirement
    title: Third requirement
    status: draft
    description: >
      Another description.
    tags: [testing]
    links:
      - type: satisfies
        target: REQ-001";

    // rivet: verifies REQ-034
    #[test]
    fn test_roundtrip_preserves_content() {
        let editor = YamlEditor::parse(SAMPLE_YAML);
        assert_eq!(editor.to_string(), format!("{SAMPLE_YAML}\n"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_find_artifact_block_first() {
        let editor = YamlEditor::parse(SAMPLE_YAML);
        let (start, end) = editor.find_artifact_block("REQ-001").unwrap();
        assert_eq!(start, 1); // `- id: REQ-001`
        // Block ends at the blank line before REQ-002
        assert!(end > start);
        assert!(editor.lines[start].contains("REQ-001"));
        // The next non-blank line at or before `end` should be the last line of REQ-001
        // or `end` points to the start of REQ-002
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_find_artifact_block_middle() {
        let editor = YamlEditor::parse(SAMPLE_YAML);
        let (start, end) = editor.find_artifact_block("REQ-002").unwrap();
        assert!(editor.lines[start].contains("REQ-002"));
        // REQ-002 is a short block (4 content lines)
        assert!(end > start);
        // The block should not include REQ-003
        for (i, line) in editor.lines.iter().enumerate().take(end).skip(start) {
            assert!(
                !line.contains("REQ-003"),
                "REQ-002 block should not contain REQ-003 at line {i}"
            );
        }
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_find_artifact_block_last() {
        let editor = YamlEditor::parse(SAMPLE_YAML);
        let (start, end) = editor.find_artifact_block("REQ-003").unwrap();
        assert!(editor.lines[start].contains("REQ-003"));
        // Last artifact extends to EOF
        assert_eq!(end, editor.lines.len());
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_find_artifact_block_not_found() {
        let editor = YamlEditor::parse(SAMPLE_YAML);
        assert!(editor.find_artifact_block("REQ-999").is_none());
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_set_field_updates_existing() {
        let mut editor = YamlEditor::parse(SAMPLE_YAML);
        editor.set_field("REQ-001", "status", "approved").unwrap();
        let output = editor.to_string();
        assert!(output.contains("    status: approved"));
        // Verify REQ-001 no longer has "status: draft" (REQ-003 still has it)
        let lines: Vec<&str> = output.lines().collect();
        let req001_start = lines.iter().position(|l| l.contains("REQ-001")).unwrap();
        let req002_start = lines.iter().position(|l| l.contains("REQ-002")).unwrap();
        for line in lines.iter().take(req002_start).skip(req001_start) {
            assert!(
                !line.contains("status: draft"),
                "REQ-001 should no longer have 'status: draft'"
            );
        }
        // Other fields should be unchanged
        assert!(output.contains("    title: First requirement"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_set_field_adds_new_field() {
        let mut editor = YamlEditor::parse(SAMPLE_YAML);
        // REQ-002 has no description; add a status change to verify insertion
        editor.set_field("REQ-002", "status", "rejected").unwrap();
        let output = editor.to_string();
        // The status field should be at the correct indent
        let lines: Vec<&str> = output.lines().collect();
        let req002_start = lines.iter().position(|l| l.contains("REQ-002")).unwrap();
        // Find the status line within REQ-002
        let mut found_status = false;
        for line in lines.iter().skip(req002_start + 1) {
            if line.contains("- id:") {
                break;
            }
            if line.trim().starts_with("status: rejected") {
                found_status = true;
                // Verify correct indentation (should match other fields)
                let indent = line.len() - line.trim_start().len();
                assert_eq!(indent, 4, "status field should be at indent 4");
                break;
            }
        }
        assert!(found_status, "status field should have been added");
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_set_field_replaces_block_scalar() {
        let mut editor = YamlEditor::parse(SAMPLE_YAML);
        // Replace the multi-line description of REQ-001
        editor
            .set_field("REQ-001", "description", "Simple one-liner")
            .unwrap();
        let output = editor.to_string();
        assert!(output.contains("    description: Simple one-liner"));
        // The old multi-line content should be gone
        assert!(!output.contains("Multi-line description"));
        assert!(!output.contains("that spans two lines"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_add_link_to_existing_links() {
        let mut editor = YamlEditor::parse(SAMPLE_YAML);
        editor
            .add_link("REQ-001", "derives-from", "REQ-099")
            .unwrap();
        let output = editor.to_string();
        assert!(output.contains("- type: derives-from"));
        assert!(output.contains("target: REQ-099"));
        // Existing links should still be there
        assert!(output.contains("- type: satisfies"));
        assert!(output.contains("target: SC-1"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn add_link_goes_before_the_blank_line_that_separates_artifacts() {
        // #1245: the new entry follows the last link, and the blank line
        // stays before the next artifact.
        let before = "\
artifacts:
  - id: REQ-040
    type: requirement
    title: Migrate
    links:
      - type: depends-on
        target: REQ-010

  - id: REQ-050
    type: requirement
    title: Next
";
        let after = "\
artifacts:
  - id: REQ-040
    type: requirement
    title: Migrate
    links:
      - type: depends-on
        target: REQ-010
      - type: constraint-satisfies
        target: CC-005

  - id: REQ-050
    type: requirement
    title: Next
";
        let mut editor = YamlEditor::parse(before);
        editor
            .add_link("REQ-040", "constraint-satisfies", "CC-005")
            .unwrap();
        assert_eq!(editor.to_string(), after);

        // Unlink then link (changing a link's type) lands in the same place.
        let mut editor = YamlEditor::parse(&editor.to_string());
        editor
            .remove_link("REQ-040", "constraint-satisfies", "CC-005")
            .unwrap();
        assert_eq!(editor.to_string(), before);
        editor.add_link("REQ-040", "satisfies", "CC-005").unwrap();
        assert_eq!(
            editor.to_string(),
            after.replace("constraint-satisfies", "satisfies")
        );

        // Several blank lines, and the last artifact in the file: blank
        // lines at the end of the list stay after it.
        let wide = before.replace("REQ-010\n\n", "REQ-010\n\n\n");
        let mut editor = YamlEditor::parse(&wide);
        editor.add_link("REQ-040", "satisfies", "CC-005").unwrap();
        assert!(
            editor
                .to_string()
                .contains("target: REQ-010\n      - type: satisfies\n        target: CC-005\n\n\n  - id: REQ-050"),
            "{}",
            editor.to_string()
        );
        let last = "artifacts:\n  - id: A-1\n    links:\n      - type: x\n        target: B\n\n\n";
        let mut editor = YamlEditor::parse(last);
        editor.add_link("A-1", "y", "C").unwrap();
        assert_eq!(
            editor.to_string(),
            "artifacts:\n  - id: A-1\n    links:\n      - type: x\n        target: B\n      - type: y\n        target: C\n\n\n"
        );

        // A field after `links:` in the same artifact ends the list: the
        // new link goes before it, not after it.
        let more = before.replace(
            "        target: REQ-010\n",
            "        target: REQ-010\n    status: draft\n",
        );
        let mut editor = YamlEditor::parse(&more);
        editor.add_link("REQ-040", "satisfies", "CC-005").unwrap();
        assert!(
            editor.to_string().contains(
                "target: REQ-010\n      - type: satisfies\n        target: CC-005\n    status: draft\n\n  - id: REQ-050"
            ),
            "{}",
            editor.to_string()
        );

        // A blank line between two links stays where it is; the new link
        // follows the last one.
        let gap = before.replace(
            "        target: REQ-010\n",
            "        target: REQ-010\n\n      - type: refines\n        target: REQ-011\n",
        );
        let mut editor = YamlEditor::parse(&gap);
        editor.add_link("REQ-040", "satisfies", "CC-005").unwrap();
        assert!(
            editor.to_string().contains(
                "target: REQ-010\n\n      - type: refines\n        target: REQ-011\n      - type: satisfies\n        target: CC-005\n\n  - id: REQ-050"
            ),
            "{}",
            editor.to_string()
        );

        // An empty `links:` key: the first entry goes directly under it.
        let empty = before.replace("      - type: depends-on\n        target: REQ-010\n", "");
        let mut editor = YamlEditor::parse(&empty);
        editor.add_link("REQ-040", "satisfies", "CC-005").unwrap();
        assert!(
            editor.to_string().contains(
                "    title: Migrate\n    links:\n      - type: satisfies\n        target: CC-005\n\n  - id: REQ-050"
            ),
            "{}",
            editor.to_string()
        );
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_add_link_creates_links_section() {
        let mut editor = YamlEditor::parse(SAMPLE_YAML);
        // REQ-002 has no links section
        editor.add_link("REQ-002", "satisfies", "REQ-001").unwrap();
        let output = editor.to_string();
        // Verify the links section was created in REQ-002
        let lines: Vec<&str> = output.lines().collect();
        let req002_start = lines.iter().position(|l| l.contains("REQ-002")).unwrap();
        let mut found_links = false;
        for line in lines.iter().skip(req002_start + 1) {
            if line.contains("- id:") && !line.contains("REQ-002") {
                break;
            }
            if line.trim() == "links:" {
                found_links = true;
            }
        }
        assert!(
            found_links,
            "links section should have been created for REQ-002"
        );
        assert!(output.contains("- type: satisfies"));
        assert!(output.contains("target: REQ-001"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_remove_link() {
        let mut editor = YamlEditor::parse(SAMPLE_YAML);
        editor.remove_link("REQ-001", "satisfies", "SC-1").unwrap();
        let output = editor.to_string();
        // The SC-1 link should be gone
        assert!(!output.contains("target: SC-1"));
        // The SC-3 link should still be there
        assert!(output.contains("target: SC-3"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_remove_artifact() {
        let mut editor = YamlEditor::parse(SAMPLE_YAML);
        editor.remove_artifact("REQ-002").unwrap();
        let output = editor.to_string();
        assert!(!output.contains("REQ-002"));
        assert!(output.contains("REQ-001"));
        assert!(output.contains("REQ-003"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_set_status_after_tags_description_bug() {
        // This is the bug case: setting status on an artifact that has
        // description after tags. The old string-manipulation approach
        // would place the status outside the artifact block.
        let content = "\
artifacts:
  - id: FEAT-010
    type: feature
    title: Some feature
    tags: [alpha, beta]
    description: >
      A description that comes after tags.
    links:
      - type: satisfies
        target: REQ-001

  - id: FEAT-011
    type: feature
    title: Another feature
    status: draft";

        let mut editor = YamlEditor::parse(content);
        editor.set_field("FEAT-010", "status", "approved").unwrap();
        let output = editor.to_string();

        // The status should be inside the FEAT-010 block
        let lines: Vec<&str> = output.lines().collect();
        let feat010_start = lines.iter().position(|l| l.contains("FEAT-010")).unwrap();
        let feat011_start = lines.iter().position(|l| l.contains("FEAT-011")).unwrap();

        let mut status_line = None;
        for (i, line) in lines
            .iter()
            .enumerate()
            .take(feat011_start)
            .skip(feat010_start + 1)
        {
            if line.trim().starts_with("status:") {
                status_line = Some(i);
                break;
            }
        }

        assert!(
            status_line.is_some(),
            "status should appear within FEAT-010 block, not after it"
        );

        let idx = status_line.unwrap();
        assert!(
            idx > feat010_start && idx < feat011_start,
            "status at line {idx} should be between FEAT-010 (line {feat010_start}) and FEAT-011 (line {feat011_start})"
        );

        // Verify indentation matches
        let indent = lines[idx].len() - lines[idx].trim_start().len();
        assert_eq!(indent, 4);
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_remove_only_link_removes_section() {
        let content = "\
artifacts:
  - id: REQ-050
    type: requirement
    title: Single link artifact
    status: draft
    links:
      - type: satisfies
        target: SC-1";

        let mut editor = YamlEditor::parse(content);
        editor.remove_link("REQ-050", "satisfies", "SC-1").unwrap();
        let output = editor.to_string();
        // The links: header should be removed too
        assert!(!output.contains("links:"));
        // But the artifact should still exist
        assert!(output.contains("REQ-050"));
        assert!(output.contains("title: Single link artifact"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_remove_last_artifact() {
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First

  - id: REQ-002
    type: requirement
    title: Last";

        let mut editor = YamlEditor::parse(content);
        editor.remove_artifact("REQ-002").unwrap();
        let output = editor.to_string();
        assert!(!output.contains("REQ-002"));
        assert!(output.contains("REQ-001"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_remove_first_artifact() {
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First

  - id: REQ-002
    type: requirement
    title: Second";

        let mut editor = YamlEditor::parse(content);
        editor.remove_artifact("REQ-001").unwrap();
        let output = editor.to_string();
        assert!(!output.contains("REQ-001"));
        assert!(output.contains("REQ-002"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_roundtrip_real_world_artifact() {
        // A realistic artifact with all field types
        let content = "\
artifacts:
  - id: REQ-023
    type: requirement
    title: Conditional validation rules
    status: draft
    description: >
      The validation engine must support conditional rules where field
      requirements or link cardinality depend on the value of another field.
    tags: [validation, schema, safety]
    links:
      - type: satisfies
        target: SC-12
    fields:
      priority: should
      category: functional
      upstream-ref: \"eclipse-score/docs-as-code#180\"
";
        let editor = YamlEditor::parse(content);
        assert_eq!(editor.to_string(), content);
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_multiple_modifications() {
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: Original title
    status: draft
    tags: [core]";

        let mut editor = YamlEditor::parse(content);
        editor
            .set_field("REQ-001", "title", "Updated title")
            .unwrap();
        editor.set_field("REQ-001", "status", "approved").unwrap();
        let output = editor.to_string();
        assert!(output.contains("title: Updated title"));
        assert!(output.contains("status: approved"));
        assert!(!output.contains("Original title"));
        assert!(!output.contains("status: draft"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_add_link_not_found() {
        let mut editor = YamlEditor::parse(SAMPLE_YAML);
        let result = editor.add_link("NOPE-999", "satisfies", "REQ-001");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not found"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_remove_link_not_found() {
        let mut editor = YamlEditor::parse(SAMPLE_YAML);
        let result = editor.remove_link("REQ-001", "satisfies", "NOPE-999");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not found"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_remove_artifact_not_found() {
        let mut editor = YamlEditor::parse(SAMPLE_YAML);
        let result = editor.remove_artifact("NOPE-999");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not found"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_set_provenance_adds_new() {
        let mut editor = YamlEditor::parse(SAMPLE_YAML);
        editor
            .set_provenance(
                "REQ-002",
                "ai-assisted",
                Some("claude-opus-4-6"),
                Some("sess-123"),
                Some("2026-04-05T12:00:00Z"),
                None,
            )
            .unwrap();
        let output = editor.to_string();
        assert!(output.contains("    provenance:"));
        assert!(output.contains("      created-by: ai-assisted"));
        assert!(output.contains("      model: claude-opus-4-6"));
        assert!(output.contains("      session-id: sess-123"));
        assert!(output.contains("      timestamp: 2026-04-05T12:00:00Z"));
        // reviewed-by should not appear when None
        assert!(!output.contains("reviewed-by"));
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_set_provenance_replaces_existing() {
        let yaml_with_prov = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First
    provenance:
      created-by: ai
      model: old-model
      timestamp: 2025-01-01T00:00:00Z";

        let mut editor = YamlEditor::parse(yaml_with_prov);
        editor
            .set_provenance(
                "REQ-001",
                "human",
                None,
                None,
                Some("2026-04-05T12:00:00Z"),
                Some("Jane Doe"),
            )
            .unwrap();
        let output = editor.to_string();
        assert!(output.contains("      created-by: human"));
        assert!(output.contains("      reviewed-by: Jane Doe"));
        assert!(output.contains("      timestamp: 2026-04-05T12:00:00Z"));
        // Old model should be gone
        assert!(!output.contains("old-model"));
        assert!(!output.contains("model:"));
    }

    /// `federation:` has no `merge_provenance` parameter, so the only way it
    /// survives a stamp is the carry-over path. No artifact carries one today,
    /// which is exactly why this is a test rather than an observation (#912).
    // rivet: verifies REQ-337
    #[test]
    fn test_merge_provenance_carries_unknown_nested_blocks() {
        let yaml = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First
    provenance:
      created-by: ai-assisted
      model: claude-opus-5
      federation:
        source-org: acme
        received-at: 2026-01-01T00:00:00Z";

        let mut editor = YamlEditor::parse(yaml);
        editor
            .merge_provenance(
                "REQ-001",
                Some("ai-assisted"),
                None,
                None,
                Some("2026-09-09T00:00:00Z"),
                None,
            )
            .unwrap();
        let out = editor.to_string();
        assert!(
            out.contains("federation:"),
            "federation block must survive: {out}"
        );
        assert!(
            out.contains("source-org: acme"),
            "nested lines must survive: {out}"
        );
        assert!(
            out.contains("received-at: 2026-01-01T00:00:00Z"),
            "nested lines must survive: {out}"
        );
        assert!(
            out.contains("model: claude-opus-5"),
            "model must survive: {out}"
        );
    }

    /// Flow-style provenance keeps every sub-field on the `provenance:` line,
    /// so the block-style walk sees an empty body. 18 artifacts in this
    /// repository are written this way and lost `model` until this was handled.
    // rivet: verifies REQ-337
    #[test]
    fn test_merge_provenance_reads_flow_style() {
        let yaml = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First
    provenance: {created-by: ai-assisted, model: claude-opus-4-8, timestamp: 2026-07-15T00:00:00Z}";

        let mut editor = YamlEditor::parse(yaml);
        editor
            .merge_provenance(
                "REQ-001",
                Some("ai-assisted"),
                None,
                None,
                Some("2026-09-09T00:00:00Z"),
                None,
            )
            .unwrap();
        let out = editor.to_string();
        assert!(
            out.contains("model: claude-opus-4-8"),
            "flow-style model must survive: {out}"
        );
        assert!(
            out.contains("timestamp: 2026-07-15T00:00:00Z"),
            "flow-style creation timestamp must not advance: {out}"
        );
    }

    /// The create-only rule must not degrade into never-set.
    // rivet: verifies REQ-337
    #[test]
    fn test_merge_provenance_sets_timestamp_when_absent() {
        let yaml = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First";

        let mut editor = YamlEditor::parse(yaml);
        editor
            .merge_provenance(
                "REQ-001",
                Some("ai"),
                None,
                None,
                Some("2026-09-09T00:00:00Z"),
                None,
            )
            .unwrap();
        let out = editor.to_string();
        assert!(out.contains("timestamp: 2026-09-09T00:00:00Z"), "{out}");
        assert!(out.contains("created-by: ai"), "{out}");
    }

    /// Recording a reviewer must not rewrite who created the artifact (#1358).
    // rivet: verifies REQ-337
    #[test]
    fn merge_provenance_without_created_by_keeps_the_stored_author() {
        let yaml = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First
    provenance:
      created-by: human
      timestamp: 2026-12-16T11:04:50Z

  - id: REQ-002
    type: requirement
    title: Second
";
        let mut editor = YamlEditor::parse(yaml);
        editor
            .merge_provenance("REQ-001", None, None, None, None, Some("alice"))
            .unwrap();
        editor
            .merge_provenance("REQ-002", None, None, None, None, Some("bob"))
            .unwrap();
        assert_eq!(
            editor.to_string(),
            "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First
    provenance:
      created-by: human
      timestamp: 2026-12-16T11:04:50Z
      reviewed-by: alice

  - id: REQ-002
    type: requirement
    title: Second
    provenance:
      created-by: ai-assisted
      reviewed-by: bob
"
        );

        // The wholesale replace keeps the separating blank line too.
        let mut editor = YamlEditor::parse(yaml);
        editor
            .set_provenance("REQ-001", "ai", None, None, None, None)
            .unwrap();
        assert!(
            editor
                .to_string()
                .contains("    provenance:\n      created-by: ai\n\n  - id: REQ-002\n"),
            "{}",
            editor
        );
    }

    // rivet: verifies REQ-034
    #[test]
    fn test_set_provenance_not_found() {
        let mut editor = YamlEditor::parse(SAMPLE_YAML);
        let result = editor.set_provenance("NOPE-999", "human", None, None, None, None);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not found"));
    }

    // ── YAML-safe scalar quoting (Fixes: REQ-002) ─────────────────────

    // rivet: verifies REQ-002
    #[test]
    fn test_yaml_quote_inline_scalar_plain() {
        // Safe plain scalars remain unquoted.
        assert_eq!(yaml_quote_inline_scalar("hello world"), "hello world");
        assert_eq!(yaml_quote_inline_scalar("Foo"), "Foo");
        assert_eq!(yaml_quote_inline_scalar("abc123"), "abc123");
    }

    // rivet: verifies REQ-002
    #[test]
    fn test_yaml_quote_inline_scalar_needs_quoting() {
        // Anything with YAML-significant characters gets double-quoted.
        assert_eq!(yaml_quote_inline_scalar("- foo"), "\"- foo\"");
        assert_eq!(yaml_quote_inline_scalar("yes"), "\"yes\"");
        assert_eq!(yaml_quote_inline_scalar("42"), "\"42\"");
        assert_eq!(yaml_quote_inline_scalar(""), "\"\"");
        // Backticks at the start trigger quoting; interior backticks are fine.
        assert_eq!(yaml_quote_inline_scalar("`x"), "\"`x\"");
        assert_eq!(
            yaml_quote_inline_scalar("uses `x` inside"),
            "uses `x` inside"
        );
        // `: ` anywhere is ambiguous.
        assert_eq!(yaml_quote_inline_scalar("key: value"), "\"key: value\"");
    }

    // rivet: verifies REQ-002
    #[test]
    fn test_yaml_render_scalar_value_multiline_block_literal() {
        let input = "Line one\nLine two\nLine three";
        let out = yaml_render_scalar_value(input, 4);
        // Starts with |- (no trailing newline in input)
        assert!(
            out.starts_with("|-\n"),
            "expected block literal, got: {out:?}"
        );
        assert!(out.contains("      Line one"));
        assert!(out.contains("      Line two"));
        assert!(out.contains("      Line three"));
    }

    // rivet: verifies REQ-002
    #[test]
    fn test_set_field_writes_multiline_description_as_block_scalar() {
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First
    description: old one-liner
    status: draft";

        let mut editor = YamlEditor::parse(content);
        let rendered = yaml_render_scalar_value("First line\nSecond line `with backticks`", 4);
        editor
            .set_field("REQ-001", "description", &rendered)
            .unwrap();
        let output = editor.to_string();

        // Must parse back as YAML — no unquoted-scalar corruption.
        let parsed: rivet_yaml::Value = rivet_yaml::from_str(&output)
            .unwrap_or_else(|e| panic!("output must parse as YAML: {e}\n---\n{output}"));
        let desc = &parsed["artifacts"][0]["description"];
        let s = desc.as_str().expect("description should be a string");
        assert!(s.contains("First line"));
        assert!(s.contains("Second line"));
        assert!(s.contains("`with backticks`"));

        // The old one-liner is gone.
        assert!(!output.contains("old one-liner"));
    }

    // rivet: verifies REQ-002
    #[test]
    fn test_set_field_writes_description_with_backticks_as_quoted_scalar() {
        // Single-line value with backticks at start → double-quoted.
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First
    status: draft";

        let mut editor = YamlEditor::parse(content);
        let rendered = yaml_render_scalar_value("`rivet validate` is handy", 4);
        editor
            .set_field("REQ-001", "description", &rendered)
            .unwrap();
        let output = editor.to_string();

        // Must parse back cleanly.
        let parsed: rivet_yaml::Value = rivet_yaml::from_str(&output)
            .unwrap_or_else(|e| panic!("output must parse as YAML: {e}\n---\n{output}"));
        assert_eq!(
            parsed["artifacts"][0]["description"].as_str(),
            Some("`rivet validate` is handy")
        );
    }

    /// issue #360: `ModifyParams.set_description` (wired to the CLI
    /// `--set-description` flag) writes the top-level `description` field.
    // rivet: partially-verifies REQ-136
    #[test]
    fn modify_applies_set_description_param() {
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First
    status: draft";
        let params = crate::mutate::ModifyParams {
            set_description: Some("Updated via --set-description".to_string()),
            ..Default::default()
        };
        let store = crate::store::Store::new();
        let out = modify_artifact_yaml(
            content,
            "REQ-001",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect("modify must succeed");
        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&out).expect("output must parse as YAML");
        assert_eq!(
            parsed["artifacts"][0]["description"].as_str(),
            Some("Updated via --set-description"),
            "set_description must write the top-level description"
        );
    }

    // rivet: verifies REQ-004
    /// #573: `--set-field` on an artifact whose `fields:` is written in FLOW
    /// style (`fields: { a: 1 }`) used to append a block child under the flow
    /// mapping, producing invalid YAML — the whole file then failed to parse
    /// and every artifact in it silently vanished (data loss). The write must
    /// stay parseable, preserve sibling artifacts, and apply the new field.
    #[test]
    fn set_field_on_flow_style_fields_map_stays_parseable() {
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: t
    status: draft
    description: d
    fields: { priority: must, category: functional }
  - id: REQ-002
    type: requirement
    title: t2
    status: draft
    description: d2
    fields: { priority: must, category: functional }";
        let params = crate::mutate::ModifyParams {
            set_fields: vec![("release".to_string(), "v0.1.0".to_string())],
            ..Default::default()
        };
        let store = crate::store::Store::new();
        let out = modify_artifact_yaml(
            content,
            "REQ-001",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect("modify must succeed");

        // Must still be valid YAML — the corruption made this fail.
        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&out).expect("output must parse as YAML");
        let arts = parsed["artifacts"].as_sequence().expect("artifacts seq");
        // The sibling artifact must survive (it used to vanish).
        assert_eq!(arts.len(), 2, "both artifacts must remain after the edit");
        // The new field is applied to REQ-001 …
        assert_eq!(
            parsed["artifacts"][0]["fields"]["release"].as_str(),
            Some("v0.1.0"),
            "release field must be set on REQ-001"
        );
        // … and the pre-existing flow-map entries are preserved.
        assert_eq!(
            parsed["artifacts"][0]["fields"]["priority"].as_str(),
            Some("must"),
            "existing flow-map field must be preserved"
        );
        assert_eq!(
            parsed["artifacts"][0]["fields"]["category"].as_str(),
            Some("functional")
        );
    }

    // rivet: verifies REQ-004
    /// #573 sibling case: updating a key that already lives inside a flow-style
    /// `fields:` map must replace it in place and keep the file parseable.
    #[test]
    fn set_field_updates_existing_key_in_flow_style_map() {
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: t
    status: draft
    fields: { priority: must, category: functional }";
        let params = crate::mutate::ModifyParams {
            set_fields: vec![("priority".to_string(), "should".to_string())],
            ..Default::default()
        };
        let store = crate::store::Store::new();
        let out = modify_artifact_yaml(
            content,
            "REQ-001",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect("modify must succeed");
        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&out).expect("output must parse as YAML");
        assert_eq!(
            parsed["artifacts"][0]["fields"]["priority"].as_str(),
            Some("should"),
            "existing flow-map key must be updated in place"
        );
        assert_eq!(
            parsed["artifacts"][0]["fields"]["category"].as_str(),
            Some("functional"),
            "untouched flow-map key must be preserved"
        );
    }

    // rivet: verifies REQ-004
    /// Regression: inserting a NEW base field (e.g. `release` via
    /// `--set-release`) on an artifact whose last field is a block MAPPING
    /// (`provenance:` with children) used to splice the new key BETWEEN
    /// `provenance:` and its children, producing invalid YAML — the artifact
    /// then failed to load. The new field must land AFTER the whole block.
    /// Surfaced by dogfooding the #516 release field while planning v0.22.
    #[test]
    fn set_field_inserts_after_trailing_provenance_block() {
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: t
    status: implemented
    description: d
    provenance:
      created-by: ai-assisted
      model: claude-opus-4-8";
        let params = crate::mutate::ModifyParams {
            set_release: Some("v0.22.0".to_string()),
            ..Default::default()
        };
        let store = crate::store::Store::new();
        let out = modify_artifact_yaml(
            content,
            "REQ-001",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect("modify must succeed");

        // Must still parse — the corruption made this fail.
        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&out).expect("output must parse as YAML");
        assert_eq!(
            parsed["artifacts"][0]["release"].as_str(),
            Some("v0.22.0"),
            "release must be set as a top-level field"
        );
        // The provenance block must survive intact, not be split.
        assert_eq!(
            parsed["artifacts"][0]["provenance"]["created-by"].as_str(),
            Some("ai-assisted"),
            "provenance block must remain intact under its own key"
        );
        assert_eq!(
            parsed["artifacts"][0]["provenance"]["model"].as_str(),
            Some("claude-opus-4-8")
        );
    }

    // rivet: verifies REQ-004
    /// Regression (#613): inserting a new base field (`--set-release`) on an
    /// artifact with a folded/literal `description:` scalar that contains an
    /// INTERNAL BLANK LINE used to splice the new key inside the block — the
    /// blank prematurely ended the scalar, truncating the description and
    /// producing a misattributed/invalid value. The new field must land after
    /// the entire scalar.
    #[test]
    fn set_field_inserts_after_folded_scalar_with_blank_line() {
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: t
    status: implemented
    description: >
      Line one of a folded block.

      Line two after a blank.
    tags:
      - x";
        let params = crate::mutate::ModifyParams {
            set_release: Some("v1.0.0".to_string()),
            ..Default::default()
        };
        let store = crate::store::Store::new();
        let out = modify_artifact_yaml(
            content,
            "REQ-001",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect("modify must succeed");

        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&out).expect("output must parse as YAML");
        assert_eq!(
            parsed["artifacts"][0]["release"].as_str(),
            Some("v1.0.0"),
            "release must be set as a sibling field"
        );
        // The folded description must remain whole — both lines, not truncated.
        let desc = parsed["artifacts"][0]["description"]
            .as_str()
            .expect("description must still be a scalar");
        assert!(
            desc.contains("Line one") && desc.contains("Line two"),
            "the folded description must not be split/truncated; got: {desc:?}"
        );
        assert_eq!(
            parsed["artifacts"][0]["tags"][0].as_str(),
            Some("x"),
            "sibling fields after the scalar must survive"
        );
    }

    // rivet: verifies REQ-034
    #[test]
    fn set_field_replaces_block_style_list_without_orphaning_items() {
        // #618 (same data-loss class as #573/#613): replacing a block-style
        // `tags:` list (what `--add-tag`/`--remove-tag` render to) went through
        // a scalar-only extent helper, so only the `tags:` key line was
        // rewritten and the deeper-indented `- item` children were orphaned
        // under the new flow value — making the whole file unparseable and
        // silently dropping EVERY artifact in it.
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First
    status: draft
    tags:
      - core
      - safety
  - id: REQ-002
    type: requirement
    title: Second
    status: draft";
        let mut editor = YamlEditor::parse(content);
        editor
            .set_field("REQ-001", "tags", "[core, safety, newtag]")
            .unwrap();
        let out = editor.to_string();

        // The whole document must still parse — the regression produced a
        // block-mapping/sequence type clash that serde_yaml rejects outright.
        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&out).expect("output must parse as YAML");

        // The orphaned `- core` / `- safety` lines must be GONE: the new
        // flow-style value fully replaces the old block list.
        assert!(
            !out.contains("      - core"),
            "old block-list items must not be orphaned; got:\n{out}"
        );
        let tags: Vec<&str> = parsed["artifacts"][0]["tags"]
            .as_sequence()
            .expect("tags must be a sequence")
            .iter()
            .filter_map(rivet_yaml::Value::as_str)
            .collect();
        assert_eq!(tags, vec!["core", "safety", "newtag"]);

        // The untouched sibling artifact must survive intact — the corruption
        // dropped it along with the whole file.
        assert_eq!(
            parsed["artifacts"][1]["id"].as_str(),
            Some("REQ-002"),
            "sibling artifact after the edited one must survive"
        );
    }

    // rivet: verifies REQ-034
    /// #687: `rivet modify --set-field` used to write the value RAW under a
    /// block-style `fields:` sub-map — so a value containing `: ` (or any
    /// other plain-scalar indicator) produced invalid YAML, the whole file
    /// then failed to parse, and every artifact in it silently vanished.
    /// The write must be quoted so the file stays parseable, and every
    /// sibling artifact must survive.
    #[test]
    fn set_field_quotes_value_with_colon_space_and_preserves_siblings() {
        let content = "\
artifacts:
  - id: DD-1
    type: design-decision
    title: First
    status: approved
    fields:
      priority: must
  - id: DD-2
    type: design-decision
    title: Second
    status: approved";
        let hostile = "CURVE-AGILE: Ed25519 preferred, ECDSA-P256 fallback";
        let params = crate::mutate::ModifyParams {
            set_fields: vec![("rationale".to_string(), hostile.to_string())],
            ..Default::default()
        };
        let store = crate::store::Store::new();
        let out = modify_artifact_yaml(
            content,
            "DD-1",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect("modify must succeed");

        // Must still be valid YAML — the raw-write corruption made this fail.
        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&out).expect("output must parse as YAML");
        let arts = parsed["artifacts"].as_sequence().expect("artifacts seq");
        assert_eq!(arts.len(), 2, "both artifacts must survive the edit");
        assert_eq!(
            parsed["artifacts"][0]["fields"]["rationale"].as_str(),
            Some(hostile),
            "hostile value must round-trip verbatim"
        );
        assert_eq!(
            parsed["artifacts"][0]["fields"]["priority"].as_str(),
            Some("must"),
            "pre-existing sibling sub-field must be preserved"
        );
        assert_eq!(
            parsed["artifacts"][1]["id"].as_str(),
            Some("DD-2"),
            "sibling artifact must not silently vanish"
        );
    }

    // rivet: verifies REQ-034
    /// #687 companion: quoting must ALSO apply when `--set-field` creates the
    /// `fields:` section from scratch (no pre-existing `fields:` line). Same
    /// data-loss shape otherwise — an unquoted colon-space corrupts the file.
    #[test]
    fn set_field_creating_fields_section_quotes_hostile_value() {
        let content = "\
artifacts:
  - id: DD-1
    type: design-decision
    title: First
    status: approved
  - id: DD-2
    type: design-decision
    title: Second
    status: approved";
        let hostile = "note: something: with colons";
        let params = crate::mutate::ModifyParams {
            set_fields: vec![("rationale".to_string(), hostile.to_string())],
            ..Default::default()
        };
        let store = crate::store::Store::new();
        let out = modify_artifact_yaml(
            content,
            "DD-1",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect("modify must succeed");

        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&out).expect("output must parse as YAML");
        assert_eq!(
            parsed["artifacts"].as_sequence().map(Vec::len),
            Some(2),
            "sibling artifact must survive when fields section is created"
        );
        assert_eq!(
            parsed["artifacts"][0]["fields"]["rationale"].as_str(),
            Some(hostile),
        );
    }

    // rivet: verifies REQ-034
    /// #687 companion: updating an EXISTING key inside a block-style `fields:`
    /// map with a hostile value must also quote. This exercises the replace
    /// branch (line finds an existing sub-key and overwrites it) — a distinct
    /// write site from the insert branch above.
    #[test]
    fn set_field_updating_existing_key_quotes_hostile_value() {
        let content = "\
artifacts:
  - id: DD-1
    type: design-decision
    title: First
    status: approved
    fields:
      rationale: old-value";
        let hostile = "CURVE-AGILE: X, Y";
        let params = crate::mutate::ModifyParams {
            set_fields: vec![("rationale".to_string(), hostile.to_string())],
            ..Default::default()
        };
        let store = crate::store::Store::new();
        let out = modify_artifact_yaml(
            content,
            "DD-1",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect("modify must succeed");

        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&out).expect("output must parse as YAML");
        assert_eq!(
            parsed["artifacts"][0]["fields"]["rationale"].as_str(),
            Some(hostile),
            "hostile replacement value must round-trip verbatim"
        );
    }

    /// #806: `--set-field` used to overwrite only the FIRST line of the target
    /// sub-key, orphaning a block scalar's body. The orphaned lines then either
    /// folded into the new value (silent corruption) or broke the parse.
    ///
    /// Every case below asserts EXACT equality of the new value — not merely
    /// that the output parses. Mode 1 of #806 produced a perfectly parseable
    /// file whose value had silently become `"short first body line …"`, so a
    /// parse-only assertion would have greened on the data loss.
    ///
    /// The custom-`fields:` path had no multi-line-value test at all before
    /// this, which is why #613/#618/#625 hardened only the sibling `set_field`.
    fn set_rationale(content: &str) -> String {
        let params = crate::mutate::ModifyParams {
            set_fields: vec![("rationale".to_string(), "short".to_string())],
            ..Default::default()
        };
        let store = crate::store::Store::new();
        modify_artifact_yaml(
            content,
            "REQ-001",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect("modify must succeed")
    }

    fn assert_rationale_replaced(out: &str, case: &str) {
        let parsed: rivet_yaml::Value = rivet_yaml::from_str(out)
            .unwrap_or_else(|e| panic!("{case}: output must parse as YAML: {e}\n---\n{out}"));
        assert_eq!(
            parsed["artifacts"][0]["fields"]["rationale"].as_str(),
            Some("short"),
            "{case}: value must be exactly the new scalar, with no orphaned body folded in"
        );
        assert_eq!(
            parsed["artifacts"][0]["fields"]["priority"].as_str(),
            Some("must"),
            "{case}: sibling field must survive"
        );
        assert_eq!(
            parsed["artifacts"][0]["title"].as_str(),
            Some("T"),
            "{case}: base fields must survive"
        );
    }

    // rivet: partially-verifies REQ-293
    #[test]
    fn set_field_replaces_block_literal_without_orphaning_body() {
        let out = set_rationale(
            "\
artifacts:
  - id: REQ-001
    type: requirement
    title: T
    status: draft
    fields:
      rationale: |
        first body line
        second body line
      priority: must",
        );
        assert_rationale_replaced(&out, "literal |");
    }

    #[test]
    fn set_field_replaces_folded_scalar_without_orphaning_body() {
        let out = set_rationale(
            "\
artifacts:
  - id: REQ-001
    type: requirement
    title: T
    status: draft
    fields:
      rationale: >
        first body line
        second body line
      priority: must",
        );
        assert_rationale_replaced(&out, "folded >");
    }

    #[test]
    fn set_field_replaces_strip_chomped_literal() {
        let out = set_rationale(
            "\
artifacts:
  - id: REQ-001
    type: requirement
    title: T
    status: draft
    fields:
      rationale: |-
        only body line
      priority: must",
        );
        assert_rationale_replaced(&out, "literal |-");
    }

    /// The mode that reaches the user loudest: an orphaned body line containing
    /// `: ` makes the whole file unparseable, so every artifact in it vanishes.
    // rivet: partially-verifies REQ-293
    #[test]
    fn set_field_replaces_block_literal_whose_body_contains_a_colon() {
        let out = set_rationale(
            "\
artifacts:
  - id: REQ-001
    type: requirement
    title: T
    status: draft
    fields:
      rationale: |
        note: prose often has colons
        second body line
      priority: must",
        );
        assert_rationale_replaced(&out, "body with colon");
    }

    /// A body line that looks like a block-list item is the same orphan hazard
    /// `set_field` hit in #618.
    #[test]
    fn set_field_replaces_block_literal_whose_body_looks_like_a_list() {
        let out = set_rationale(
            "\
artifacts:
  - id: REQ-001
    type: requirement
    title: T
    status: draft
    fields:
      rationale: |
        - bullet one
        - bullet two
      priority: must",
        );
        assert_rationale_replaced(&out, "body looks like a list");
    }

    /// Trailing position: the block scalar is the last sub-key of the last
    /// artifact, so its extent runs to the end of the block.
    #[test]
    fn set_field_replaces_block_literal_as_last_field() {
        let out = set_rationale(
            "\
artifacts:
  - id: REQ-001
    type: requirement
    title: T
    status: draft
    fields:
      priority: must
      rationale: |
        first body line
        second body line",
        );
        assert_rationale_replaced(&out, "literal as last field");
    }

    /// A following artifact must not be swallowed by the extent computation.
    // rivet: partially-verifies REQ-293
    #[test]
    fn set_field_replacing_block_literal_leaves_the_next_artifact_intact() {
        let out = set_rationale(
            "\
artifacts:
  - id: REQ-001
    type: requirement
    title: T
    status: draft
    fields:
      rationale: |
        first body line
      priority: must

  - id: REQ-002
    type: requirement
    title: Second
    status: draft
    fields:
      priority: should",
        );
        assert_rationale_replaced(&out, "with following artifact");
        let parsed: rivet_yaml::Value = rivet_yaml::from_str(&out).expect("must parse");
        assert_eq!(
            parsed["artifacts"][1]["id"].as_str(),
            Some("REQ-002"),
            "the following artifact must survive untouched"
        );
        assert_eq!(
            parsed["artifacts"][1]["fields"]["priority"].as_str(),
            Some("should"),
            "the following artifact's fields must survive untouched"
        );
    }

    /// Control: the single-line case that always worked must keep working.
    #[test]
    fn set_field_replaces_plain_scalar_value() {
        let out = set_rationale(
            "\
artifacts:
  - id: REQ-001
    type: requirement
    title: T
    status: draft
    fields:
      rationale: oneline
      priority: must",
        );
        assert_rationale_replaced(&out, "plain scalar control");
    }

    /// #979: the exact reproduction the reporter filed against 0.32.0, run on
    /// current main. The primary corruption (orphaned continuation lines under
    /// a `>` block scalar) was fixed by #806; this test pins the fix at the
    /// issue's own field name (`verification-description`) and its own body
    /// shape (multi-line prose with commas and parens), so a regression on
    /// this shape reddens under the issue number rather than the class one.
    #[test]
    fn set_field_replaces_verification_description_folded_scalar_issue_979() {
        let params = crate::mutate::ModifyParams {
            set_fields: vec![(
                "verification-description".to_string(),
                "SHORT TEST VALUE".to_string(),
            )],
            ..Default::default()
        };
        let store = crate::store::Store::new();
        let out = modify_artifact_yaml(
            "\
artifacts:
  - id: SR-32
    type: requirement
    title: T
    status: draft
    fields:
      priority: must
      verification-description: >
        Foundation: stackful_intrinsic_signatures_pinned +
        stackful_lift_is_async_without_callback. Emitter:
        sr32_has_callback_export_detects_companion (detection),
        ...
",
            "SR-32",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect("modify must succeed");
        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&out).expect("issue-979 output must parse as YAML");
        assert_eq!(
            parsed["artifacts"][0]["fields"]["verification-description"].as_str(),
            Some("SHORT TEST VALUE"),
            "the whole block-scalar node must be replaced, with no body line folded into the new value"
        );
        assert_eq!(
            parsed["artifacts"][0]["fields"]["priority"].as_str(),
            Some("must"),
            "the sibling `priority:` field must survive the replacement"
        );
        assert!(
            !out.contains("Foundation:"),
            "no orphaned continuation line may remain in the on-disk text"
        );
    }

    /// The reporter's second ask ("modify should re-parse the file it wrote
    /// and fail loudly"): a synthesized corruption of the exact #979 shape
    /// (orphaned continuation lines carrying `key:` after a plain scalar
    /// header) reaches the parse gate at the end of `modify_artifact_yaml`
    /// and is refused before any I/O — so a future regression that produces
    /// invalid YAML can no longer report success. The scenario is one this
    /// file's editor cannot itself produce today (the #806 fix removes the
    /// body), so we hand-corrupt an artifact block and drive it through the
    /// modify path to prove the gate is wired.
    #[test]
    fn modify_artifact_yaml_refuses_to_return_unparseable_output_issue_979() {
        // Exactly the corruption the reporter saw against 0.32.0: the header
        // was replaced (`>` gone) but the body's key-shaped continuation lines
        // were left behind. `serde_yaml` rejects this: a mapping value cannot
        // continue with `Foundation:`-shaped tokens at a deeper indent after a
        // plain scalar. The parse gate must refuse it too.
        let broken = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: T
    status: draft
    fields:
      verification-description: SHORT TEST VALUE
        Foundation: stackful_intrinsic_signatures_pinned +
        stackful_lift_is_async_without_callback. Emitter:
        sr32_has_callback_export_detects_companion (detection),
        ...
      priority: must
";
        // Confirm serde_yaml itself rejects the shape, so the gate isn't
        // asserting a stricter rule than the parser it defers to.
        assert!(
            rivet_yaml::from_str::<rivet_yaml::Value>(broken).is_err(),
            "the synthesized corruption must be genuinely unparseable — otherwise\
             the gate cannot catch it"
        );
        // A no-op modify still runs the parse gate on the emitted string.
        let params = crate::mutate::ModifyParams::default();
        let store = crate::store::Store::new();
        let err = modify_artifact_yaml(
            broken,
            "REQ-001",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect_err("the parse gate must refuse invalid YAML instead of returning it");
        let msg = format!("{err}");
        assert!(
            msg.contains("post-write parse check"),
            "the refusal must name the parse gate so the failure mode is legible: got `{msg}`"
        );
        assert!(
            msg.contains("REQ-001"),
            "the refusal must name the artifact id the caller passed: got `{msg}`"
        );
    }

    // rivet: verifies REQ-385
    /// #1008: a field the schema declares boolean is written as a YAML
    /// boolean — block and flow style — while a string field keeps "true"
    /// quoted so it stays a string.
    #[test]
    fn set_field_writes_declared_types_unquoted_and_strings_quoted() {
        let schema = crate::test_helpers::schema_with_fields(
            "requirement",
            &[
                ("backlog", "boolean"),
                ("count", "integer"),
                ("note", "string"),
            ],
        );
        let mut store = crate::store::Store::new();
        store
            .insert(crate::test_helpers::minimal_artifact(
                "REQ-001",
                "requirement",
            ))
            .unwrap();
        let params = crate::mutate::ModifyParams {
            set_fields: vec![
                ("backlog".to_string(), "true".to_string()),
                ("count".to_string(), "3".to_string()),
                ("note".to_string(), "true".to_string()),
            ],
            ..Default::default()
        };
        for (style, content) in [
            (
                "block",
                "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n    fields:\n      priority: must\n",
            ),
            (
                "flow",
                "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n    fields: { priority: must }\n",
            ),
            (
                "absent",
                "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: t\n",
            ),
        ] {
            let out = modify_artifact_yaml(content, "REQ-001", &params, &store, &schema)
                .unwrap_or_else(|e| panic!("{style}: {e}"));
            let parsed: rivet_yaml::Value = rivet_yaml::from_str(&out).unwrap();
            let f = &parsed["artifacts"][0]["fields"];
            assert_eq!(
                f["backlog"],
                rivet_yaml::Value::Bool(true),
                "{style}:\n{out}"
            );
            assert_eq!(f["count"].as_i64(), Some(3), "{style}:\n{out}");
            assert_eq!(f["note"].as_str(), Some("true"), "{style}:\n{out}");
        }
    }

    // rivet: verifies REQ-034
    /// #1115: `rivet modify --set-release ""` must move the artifact back to
    /// backlog (unassigned, per `--help`), not write `release: ""`. The old
    /// behaviour wrote the empty value verbatim through
    /// `yaml_quote_inline_scalar`, which produces a double-quoted empty
    /// scalar: `release: ""`. That is a value that `rivet query '(= release
    /// "")'` still matches, so the artifact looked assigned-but-empty rather
    /// than unassigned, and nothing short of hand-editing the YAML could
    /// clear it. The fix removes the field entirely when the new value is
    /// the empty string.
    #[test]
    fn set_release_to_empty_clears_the_field() {
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: t
    status: draft
    release: v0.37.0
";
        let params = crate::mutate::ModifyParams {
            set_release: Some(String::new()),
            ..Default::default()
        };
        let store = crate::store::Store::new();
        let out = modify_artifact_yaml(
            content,
            "REQ-001",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect("modify must succeed");

        // No `release:` line at all — not `release: ""` and not `release:`
        // with a blank value. Both of those are still a key in the mapping,
        // and `(= release "")` matches them.
        assert!(
            !out.contains("release:"),
            "release field must be fully removed; got:\n{out}"
        );
        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&out).expect("output must parse as YAML");
        assert!(
            parsed["artifacts"][0]
                .as_mapping()
                .expect("artifact entry must be a mapping")
                .get("release")
                .is_none(),
            "release key must not be present in the mapping; got:\n{out}"
        );
        // The sibling fields must survive — this is on the same code path as
        // the field-replace tests above, so the mutation must not drag any
        // neighbouring line into the drained range.
        assert_eq!(parsed["artifacts"][0]["title"].as_str(), Some("t"));
        assert_eq!(parsed["artifacts"][0]["status"].as_str(), Some("draft"));
    }

    // rivet: verifies REQ-034
    /// #1115: clearing a release on an artifact that is already backlog
    /// (no `release:` line) must succeed silently, not error. A no-op clear
    /// is the same end state the caller asked for.
    #[test]
    fn set_release_to_empty_on_backlog_artifact_is_a_noop() {
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: t
    status: draft
";
        let params = crate::mutate::ModifyParams {
            set_release: Some(String::new()),
            ..Default::default()
        };
        let store = crate::store::Store::new();
        let out = modify_artifact_yaml(
            content,
            "REQ-001",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect("modify must succeed even if release is already absent");

        assert!(
            !out.contains("release:"),
            "release field must remain absent; got:\n{out}"
        );
        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&out).expect("output must parse as YAML");
        assert_eq!(parsed["artifacts"][0]["id"].as_str(), Some("REQ-001"));
    }

    // rivet: verifies REQ-034
    /// #1115 regression guard: clearing a release must not disturb a trailing
    /// block (e.g. a `provenance:` nested mapping) that follows the release
    /// line. If the `remove_field` extent helper mis-calculated the end of
    /// the release line, it could drain the provenance block too — the
    /// mirror of the `set_field_inserts_after_trailing_provenance_block`
    /// regression on the write path.
    #[test]
    fn set_release_to_empty_preserves_following_provenance_block() {
        let content = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: t
    status: draft
    release: v0.37.0
    provenance:
      created-by: ai-assisted
      model: claude-opus-4-7
";
        let params = crate::mutate::ModifyParams {
            set_release: Some(String::new()),
            ..Default::default()
        };
        let store = crate::store::Store::new();
        let out = modify_artifact_yaml(
            content,
            "REQ-001",
            &params,
            &store,
            &crate::schema::Schema::merge(&[]),
        )
        .expect("modify must succeed");

        let parsed: rivet_yaml::Value =
            rivet_yaml::from_str(&out).expect("output must parse as YAML");
        assert!(
            parsed["artifacts"][0]
                .as_mapping()
                .unwrap()
                .get("release")
                .is_none(),
            "release must be removed; got:\n{out}"
        );
        assert_eq!(
            parsed["artifacts"][0]["provenance"]["created-by"].as_str(),
            Some("ai-assisted"),
            "provenance block must survive the release removal; got:\n{out}"
        );
        assert_eq!(
            parsed["artifacts"][0]["provenance"]["model"].as_str(),
            Some("claude-opus-4-7")
        );
    }
}
