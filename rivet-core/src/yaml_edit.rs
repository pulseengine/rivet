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
    /// The last line, if the text does not end in a line break.
    open_end: Option<String>,
}

/// A list entry with the id of an artifact.
struct Entry {
    start: usize,
    end: usize,
    column: usize,
    /// It is an entry of `artifacts:` itself.
    direct: bool,
}

impl YamlEditor {
    /// Parse YAML content into an editor. Every line is preserved exactly,
    /// including comments, blank lines, and trailing whitespace.
    pub fn parse(content: &str) -> Self {
        let lines: Vec<String> = content.lines().map(String::from).collect();
        let open_end = lines.last().filter(|_| !content.ends_with('\n')).cloned();
        Self { lines, open_end }
    }

    /// Find the line range `[start, end)` for the artifact with the given ID.
    ///
    /// The artifact block starts at the `- id: <ID>` line and extends until
    /// the next list item at the same (or lesser) indentation, or EOF. If other
    /// lists name the artifact too, this is the entry of `artifacts:`, or the
    /// first one: see [`Self::is_ambiguous`].
    pub fn find_artifact_block(&self, id: &str) -> Option<(usize, usize)> {
        let entries = self.entries(id, true);
        let direct = entries.iter().find(|entry| entry.direct);
        direct
            .or(entries.first())
            .map(|entry| (entry.start, entry.end))
    }

    /// Whether the lines do not tell which entry with this id is the artifact.
    /// An entry of `artifacts:` is, but in other lists it may be a mention.
    fn is_ambiguous(&self, id: &str) -> bool {
        let entries = self.entries(id, false);
        match entries.iter().filter(|entry| entry.direct).count() {
            0 => entries.len() > 1,
            direct => direct > 1,
        }
    }

    /// The list entries with this id, up to the first of `artifacts:` if that
    /// is enough.
    fn entries(&self, id: &str, first_direct: bool) -> Vec<Entry> {
        let starts = [
            format!("- id: {id}"),
            format!("- id: \"{id}\""),
            format!("- id: '{id}'"),
        ];
        let mut entries: Vec<Entry> = Vec::new();
        let mut open: Vec<usize> = Vec::new();
        // The key at the left margin, and the column of the list below it.
        let mut in_artifacts = false;
        let mut list = None;
        // A comment does not end the block. The ones after its last line may
        // belong to the next artifact.
        let mut comment = None;
        // The column of the key whose block text the lines belong to. The text
        // may show an artifact as an example.
        let mut text_of: Option<usize> = None;

        for (i, line) in self.lines.iter().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let this_indent = column_of(line);
            if text_of.is_some_and(|key| this_indent > key) {
                comment = None;
                continue;
            }
            text_of = None;
            if trimmed.starts_with('#') {
                comment = comment.or(Some(i));
                continue;
            }
            while let Some(entry) = open.last().and_then(|at| entries.get_mut(*at)) {
                if this_indent > entry.column {
                    break;
                }
                entry.end = comment.unwrap_or(i);
                open.pop();
                if first_direct && entry.direct {
                    return entries;
                }
            }
            if trimmed.starts_with("- ") {
                let column = *list.get_or_insert(this_indent);
                let text = trimmed.split(" #").next().unwrap_or(trimmed).trim_end();
                if starts.iter().any(|start| text == start) {
                    open.push(entries.len());
                    entries.push(Entry {
                        start: i,
                        end: 0,
                        column: this_indent,
                        direct: in_artifacts && column == this_indent,
                    });
                }
            } else if this_indent == 0 {
                let key = trimmed.trim_start_matches('\u{feff}').split(':').next();
                in_artifacts = key.is_some_and(|k| k.trim_matches(['"', '\'']) == "artifacts");
                list = None;
            }
            comment = None;
            text_of = block_text_key(line);
        }
        let end = comment.unwrap_or(self.lines.len());
        for at in open {
            if let Some(entry) = entries.get_mut(at) {
                entry.end = end;
            }
        }
        entries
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
            if trimmed.is_empty() || trimmed.starts_with('#') {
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
    fn field_block_end(&self, field_line: usize, block_end: usize, field_indent: usize) -> usize {
        let mut end = field_line + 1;
        let indent_of = |line: &str| line.len() - line.trim_start().len();
        // Blank lines and comments of any column are between other lines.
        let between = |line: &str| {
            let text = line.trim();
            text.is_empty() || (text.starts_with('#') && indent_of(line) <= field_indent)
        };
        // The items of a list may stand at the column of its key.
        let item = |line: &str| {
            let text = line.trim();
            indent_of(line) == field_indent && (text == "-" || text.starts_with("- "))
        };
        while end < block_end {
            let line = &self.lines[end];
            if between(line) {
                // A blank line belongs to a block scalar (`>`/`|`) only when a
                // deeper-indented line follows it. Peek past the run of blanks:
                // if the next non-blank line is still inside the block, the
                // blanks are part of the scalar; otherwise the block has ended.
                // Without this, a folded/literal scalar with an internal blank
                // line is truncated and the new field gets spliced *inside* it,
                // corrupting the YAML (#613 — `--set-release` on an artifact
                // with a folded `description:`).
                let mut peek = end + 1;
                while peek < block_end && between(&self.lines[peek]) {
                    peek += 1;
                }
                if peek < block_end {
                    let next = &self.lines[peek];
                    if indent_of(next) > field_indent || item(next) {
                        end = peek + 1;
                        continue;
                    }
                }
                break;
            }
            if indent_of(line) > field_indent || item(line) {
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
            // An empty flow list becomes a block list; `add_link_yaml` refuses
            // one with entries, which this cannot extend.
            if self.lines[links_line].trim_end().ends_with("links: []") {
                self.lines[links_line] = format!("{indent_str}links:");
            }
            // Entries may stand at the column of `links:` itself or deeper
            // than two spaces. An entry at another column than the others'
            // made the whole file unreadable (#809).
            let items_at = self.lines[links_line + 1..block_end]
                .iter()
                .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
                .filter(|l| l.trim_start().starts_with("- "))
                .map_or(field_indent + 2, |l| l.len() - l.trim_start().len());
            let link_item_indent = " ".repeat(items_at);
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
                let entry = this_indent == items_at && trimmed.starts_with("- ");
                if this_indent <= links_indent && !entry {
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

        let prov_lines = provenance_lines(
            field_indent,
            field_indent + 2,
            created_by,
            [
                ("model", model),
                ("session-id", session_id),
                ("timestamp", timestamp),
                ("reviewed-by", reviewed_by),
            ],
        );

        // Check if provenance section already exists
        if let Some(prov_line) = self.find_field_in_block(block_start, block_end, "provenance") {
            let prov_end = self.field_block_end(prov_line, block_end, field_indent);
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

        let created_or_default = created_by.or(Some("ai-assisted"));
        let given = [
            ("created-by", created_by),
            ("model", model),
            ("session-id", session_id),
            ("timestamp", timestamp),
            ("reviewed-by", reviewed_by),
        ];
        let Some(first) = self.find_field_in_block(block_start, block_end, "provenance") else {
            let mut at = block_end;
            while at > block_start.saturating_add(1)
                && self
                    .lines
                    .get(at.saturating_sub(1))
                    .is_some_and(|l| l.trim().is_empty())
            {
                at = at.saturating_sub(1);
            }
            let [_, others @ ..] = given;
            let new = provenance_lines(
                field_indent,
                field_indent.saturating_add(2),
                created_or_default.unwrap_or_default(),
                others,
            );
            self.lines.splice(at..at, new);
            return Ok(());
        };
        let range = first..self.field_block_end(first, block_end, field_indent);
        let mut lines = self.lines.get(range.clone()).unwrap_or_default().to_vec();
        let content = |line: &&String| {
            let text = line.trim();
            !text.is_empty() && !text.starts_with('#')
        };
        let inline = lines.first().and_then(|l| l.split_once(':'));
        let inline = inline.map_or("", |(_, rest)| rest.trim());
        let below = lines.iter().skip(1).find(content).cloned();
        // An anchor or a tag may stand before a block.
        let mut words = inline
            .split_whitespace()
            .take_while(|w| !w.starts_with('#'));
        if !words.all(|word| word.starts_with(['&', '!']))
            || below.as_ref().is_some_and(|l| l.trim().starts_with('{'))
        {
            lines = flow_provenance_as_lines(&lines, field_indent)
                .map_err(|e| format!("artifact '{id}': cannot read its provenance: {e}"))?;
        }
        let sub = lines.iter().skip(1).find(content).map(|l| column_of(l));
        let sub = sub.unwrap_or(field_indent.saturating_add(2));

        // Only the lines of a value that changes are written.
        let mut at = 1;
        for (key, given) in given {
            let old = provenance_entry(&lines, sub, key);
            let empty = old.as_ref().is_none_or(|old| {
                let value = lines.get(old.start).and_then(|l| l.split_once(':'));
                let value = value.map_or("", |(_, v)| v.split(" #").next().unwrap_or(v).trim());
                old.len() == 1 && matches!(value, "" | "~" | "null")
            });
            let value = old.as_ref().and_then(|old| lines.get(old.start));
            let value = value
                .and_then(|l| l.split_once(": "))
                .map(|(_, v)| v.trim());
            let is_there = |text: &&str| {
                let value = value.map(|v| v.split(" #").next().unwrap_or(v).trim_end());
                let one_line = old.as_ref().is_some_and(|old| old.len() == 1);
                one_line && value == Some(yaml_quote_inline_scalar(text).as_str())
            };
            let new = match key {
                "created-by" if empty => created_or_default,
                // The time of creation is never advanced.
                "timestamp" if !empty => None,
                _ => given.filter(|text| !is_there(text)),
            };
            let new = new.map(|text| {
                let text = yaml_quote_inline_scalar(text);
                format!("{}{key}: {text}", " ".repeat(sub))
            });
            let place = old.unwrap_or(at..at);
            at = place.end;
            if let Some(new) = new {
                at = place.start.saturating_add(1);
                lines.splice(place, [new]);
            }
        }
        self.lines.splice(range, lines);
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
        // One more line break would be part of a `|` text in the last line.
        if self.open_end.is_none() || self.lines.last() != self.open_end.as_ref() {
            out.push('\n');
        }
        out
    }
}

const PROVENANCE_KEYS: [&str; 5] = [
    "created-by",
    "model",
    "session-id",
    "timestamp",
    "reviewed-by",
];

pub(crate) fn column_of(line: &str) -> usize {
    line.len().saturating_sub(line.trim_start().len())
}

/// The lines of the entry `key` in a `provenance:` block whose entries stand at
/// column `sub`. Comments and blank lines after it are not part of it.
fn provenance_entry(lines: &[String], sub: usize, key: &str) -> Option<std::ops::Range<usize>> {
    let blank = |line: &String| line.trim().is_empty() || line.trim().starts_with('#');
    let opens = |line: &String| {
        !blank(line) && column_of(line) <= sub && !line.trim_start().starts_with("- ")
    };
    let is_key = |line: &String| {
        let name = line.split(':').next().unwrap_or("").trim();
        opens(line) && name.trim_matches(['"', '\'']) == key
    };
    let (start, _) = lines.iter().enumerate().skip(1).find(|(_, l)| is_key(l))?;
    let mut last = start;
    for (i, line) in lines.iter().enumerate().skip(start.saturating_add(1)) {
        if opens(line) {
            break;
        }
        if !blank(line) {
            last = i;
        }
    }
    Some(start..last.saturating_add(1))
}

/// The lines of a `provenance: {…}` with one entry per line.
fn flow_provenance_as_lines(lines: &[String], field_indent: usize) -> Result<Vec<String>, String> {
    use rivet_yaml::Value;
    // Read as texts: a model `4.10` is not the number 4.1.
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "kebab-case")]
    struct Texts {
        created_by: Option<String>,
        model: Option<String>,
        session_id: Option<String>,
        timestamp: Option<String>,
        reviewed_by: Option<String>,
    }
    #[derive(serde::Deserialize)]
    struct Block<T> {
        provenance: Option<T>,
    }
    /// Whether each number reads as it is written: not a `1.10` or `0x1F`.
    fn is_plain(value: &Value, words: &[&str]) -> bool {
        match value {
            Value::Number(n) => words.contains(&n.to_string().as_str()),
            Value::Sequence(items) => items.iter().all(|v| is_plain(v, words)),
            Value::Mapping(entries) => entries
                .iter()
                .all(|(k, v)| is_plain(k, words) && is_plain(v, words)),
            _ => true,
        }
    }
    let text: String = lines
        .iter()
        .map(|l| {
            let cut = column_of(l).min(field_indent);
            format!("{}\n", l.get(cut..).unwrap_or_default())
        })
        .collect();
    let indent = " ".repeat(field_indent);
    let mut out = vec![format!("{indent}provenance:")];
    let texts: Block<Texts> = rivet_yaml::from_str(&text).map_err(|e| e.to_string())?;
    let all: Block<rivet_yaml::Mapping> = rivet_yaml::from_str(&text).map_err(|e| e.to_string())?;
    let (Some(texts), Some(mut all)) = (texts.provenance, all.provenance) else {
        return Ok(out);
    };
    let texts = [
        texts.created_by,
        texts.model,
        texts.session_id,
        texts.timestamp,
        texts.reviewed_by,
    ];
    for (key, text) in PROVENANCE_KEYS.into_iter().zip(texts) {
        all.remove(key);
        if let Some(text) = text {
            let text = yaml_quote_inline_scalar(&text);
            out.push(format!("{indent}  {key}: {text}"));
        }
    }
    if !all.is_empty() {
        let all = Value::Mapping(all);
        let ends = |c: char| c.is_whitespace() || "{}[],:".contains(c);
        let words: Vec<&str> = text.split(ends).collect();
        if !is_plain(&all, &words) {
            return Err("a number in it might change. Write it with one entry per line".into());
        }
        let text = rivet_yaml::to_string(&all).map_err(|e| e.to_string())?;
        out.extend(text.lines().map(|l| format!("{indent}  {l}")));
    }
    Ok(out)
}

/// The column that the lines of a block text (`|` or `>`) opened on `line` are
/// deeper than, if it opens one.
fn block_text_key(line: &str) -> Option<usize> {
    let header = line.split(" #").next().unwrap_or(line).trim_end();
    let before = header
        .trim_end_matches(|c: char| c.is_ascii_digit() || c == '+' || c == '-')
        .strip_suffix(['|', '>'])?;
    // An anchor or a tag may stand before the header.
    let mut before = before.trim_end();
    while let Some((rest, last)) = before.rsplit_once(' ') {
        if !last.starts_with(['&', '!']) {
            break;
        }
        before = rest.trim_end();
    }
    let mut column = line.len().saturating_sub(line.trim_start().len());
    let mut rest = before.trim_start();
    if !rest.ends_with(':') && rest != "-" && !rest.ends_with(" -") {
        return None;
    }
    while let Some(item) = rest.strip_prefix("- ") {
        let key = item.trim_start();
        column = column.saturating_add(rest.len().saturating_sub(key.len()));
        rest = key;
    }
    Some(column)
}

impl std::fmt::Display for YamlEditor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.render_impl())
    }
}

/// The lines of a `provenance:` block. A name such as `QA: Bob` is quoted; it
/// made the whole file unreadable.
fn provenance_lines(
    field_indent: usize,
    sub_indent: usize,
    created_by: &str,
    others: [(&str, Option<&str>); 4],
) -> Vec<String> {
    let mut lines = vec![format!("{}provenance:", " ".repeat(field_indent))];
    let entries = others
        .into_iter()
        .filter_map(|(key, text)| Some((key, text?)));
    for (key, text) in std::iter::once(("created-by", created_by)).chain(entries) {
        let text = yaml_quote_inline_scalar(text);
        lines.push(format!("{}{key}: {text}", " ".repeat(sub_indent)));
    }
    lines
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
    // Whatever else rivet's own parser reads as something other than this text:
    // `0x1F`, a byte-order mark.
    !matches!(rivet_yaml::from_str(s), Ok(rivet_yaml::Value::String(read)) if read == s)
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

/// A text as it stands in `[ ]` or `{ }`. A comma or a bracket ends an entry
/// there, so a text that holds one is quoted.
fn yaml_flow_scalar(text: &str) -> String {
    match text.contains([',', '[', ']', '{', '}']) {
        true => yaml_double_quote(text),
        false => yaml_quote_inline_scalar(text),
    }
}

/// Emit texts as a flow list.
pub(crate) fn yaml_flow_list(texts: &[String]) -> String {
    let texts: Vec<_> = texts.iter().map(|text| yaml_flow_scalar(text)).collect();
    format!("[{}]", texts.join(", "))
}

/// The entries of the first `{…}` or `[…]` in the line, and where it closes.
/// `None` if it does not close on the line.
pub(crate) fn flow_entries(line: &str) -> Option<(Vec<std::ops::Range<usize>>, usize)> {
    let mut entries: Vec<std::ops::Range<usize>> = Vec::new();
    let (mut depth, mut start) = (0_usize, 0);
    let (mut quote, mut escaped) = (None, false);
    // A quote inside a word is a letter: `it's`.
    let mut last = '{';
    let mut end = None;
    for (at, c) in line.char_indices() {
        if let Some(open) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' && open == '"' {
                escaped = true;
            } else if c == open {
                quote = None;
            }
            last = c;
            continue;
        }
        match c {
            '"' | '\'' if matches!(last, '{' | '[' | ',' | ':') => quote = Some(c),
            // `'it''s'`
            '\'' if last == '\'' => quote = Some(c),
            '{' | '[' => {
                depth = depth.saturating_add(1);
                if depth == 1 {
                    start = at.saturating_add(1);
                }
            }
            '}' | ']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    entries.push(start..at);
                    end = Some(at);
                    break;
                }
            }
            ',' if depth == 1 => {
                entries.push(start..at);
                start = at.saturating_add(1);
            }
            _ => {}
        }
        if !c.is_whitespace() {
            last = c;
        }
    }
    Some((entries, end?))
}

/// The line `{a: 1, b: 2}  # why` with `key` set to `value` in it and all else
/// as it was. `None` if the braces do not close on the line.
fn set_in_flow_map(line: &str, key: &str, value: &str) -> Option<String> {
    let (entries, end) = flow_entries(line)?;
    let is_key = |entry: &std::ops::Range<usize>| {
        let text = format!("{{{}}}", line.get(entry.clone()).unwrap_or_default());
        let map: Option<rivet_yaml::Mapping> = rivet_yaml::from_str(&text).ok();
        map.is_some_and(|map| map.keys().any(|k| is_text(k, key)))
    };
    let mut out = line.to_string();
    if let Some(entry) = entries.iter().find(|entry| is_key(entry)) {
        let text = line.get(entry.clone())?;
        let from = entry.end.checked_sub(text.trim_start().len())?;
        let to = entry.start.checked_add(text.trim_end().len())?;
        out.replace_range(from..to, &format!("{key}: {value}"));
        return Some(out);
    }
    let inside = line.get(..end)?;
    let at = inside.trim_end().len();
    let comma = match inside.trim_end().chars().last()? {
        '{' => "",
        ',' => " ",
        _ => ", ",
    };
    out.insert_str(at, &format!("{comma}{key}: {value}"));
    Some(out)
}

/// The key that a line of a block mapping starts with.
fn key_of(line: &str) -> Option<&str> {
    let (key, _) = line.trim_start().split_once(':')?;
    Some(key.trim_end().trim_matches(['"', '\'']))
}

/// Write the hash of an artifact's `cited-source` and when it was looked at.
///
/// # Errors
/// Returns [`Error::Validation`] if the artifact has no `cited-source`, or if
/// anything else would change.
pub fn set_cited_source_yaml(
    content: &str,
    id: &str,
    sha256: &str,
    last_checked: &str,
) -> Result<String, Error> {
    let refuse = |why: &str| {
        Error::Validation(format!(
            "cannot update the cited-source of '{id}', the file is unchanged: {why}"
        ))
    };
    let new = [("sha256", sha256), ("last-checked", last_checked)];
    let mut editor = YamlEditor::parse(content);
    let (start, end) = editor
        .find_artifact_block(id)
        .ok_or_else(|| refuse("the artifact is not in it"))?;
    let fields = editor
        .find_field_in_block(start, end, "fields")
        .ok_or_else(|| refuse("the artifact has no `fields:`"))?;
    let blank = |line: &str| line.trim().is_empty() || line.trim_start().starts_with('#');
    // The lines below `at` that are its children, and the column of these.
    let below = |lines: &[String], at: usize| -> (Vec<usize>, usize) {
        let parent = lines.get(at).map_or(0, |line| column_of(line));
        let inside: Vec<usize> = lines
            .iter()
            .enumerate()
            .take(end)
            .skip(at.saturating_add(1))
            .filter(|(_, line)| !blank(line))
            .take_while(|(_, line)| column_of(line) > parent)
            .map(|(i, _)| i)
            .collect();
        let first = inside.first().and_then(|i| lines.get(*i));
        let column = first.map_or(0, |line| column_of(line));
        (inside, column)
    };
    let child = |lines: &[String], (inside, column): &(Vec<usize>, usize), key: &str| {
        inside.iter().copied().find(|i| {
            let line = lines.get(*i);
            line.is_some_and(|line| column_of(line) == *column && key_of(line) == Some(key))
        })
    };
    let source = child(&editor.lines, &below(&editor.lines, fields), "cited-source")
        .ok_or_else(|| refuse("it is not on a line of its own below `fields:`"))?;
    let line = editor.lines.get(source).cloned().unwrap_or_default();
    let value = line
        .split_once(':')
        .map_or("", |(_, value)| value)
        .trim_start();
    if value.starts_with('{') {
        let mut flow = value.to_string();
        for (key, value) in new {
            flow = set_in_flow_map(&flow, key, &yaml_flow_scalar(value))
                .ok_or_else(|| refuse("it stands in `{ }` over several lines"))?;
        }
        let head = line.len().saturating_sub(value.len());
        editor.lines[source].replace_range(head.., &flow);
    } else {
        for (key, value) in new {
            let children = below(&editor.lines, source);
            let quoted = yaml_quote_inline_scalar(value);
            let pad = " ".repeat(children.1);
            if let Some(at) = child(&editor.lines, &children, key) {
                let old = &editor.lines[at];
                // Neither value holds a `#`.
                let text = old.split_once(" #").map_or(old.as_str(), |(text, _)| text);
                let note = old.get(text.trim_end().len()..).unwrap_or("").to_string();
                editor.lines[at] = format!("{pad}{key}: {quoted}{note}");
            } else {
                let last = children
                    .0
                    .last()
                    .ok_or_else(|| refuse("it has no `uri:` below it"))?;
                let at = last.saturating_add(1);
                editor.lines.insert(at, format!("{pad}{key}: {quoted}"));
            }
        }
    }
    let out = editor.to_string();
    let (before, after) = check_one(content, &out, id, &["fields"])?;
    // All of `fields:` but what was to be written, and that.
    let split = |artifact: &rivet_yaml::Mapping| {
        let mut fields = artifact.get("fields").and_then(|f| f.as_mapping()).cloned();
        let source = fields.as_mut().and_then(|f| f.get_mut("cited-source"));
        let source = source.and_then(|source| source.as_mapping_mut());
        let mut written = Vec::new();
        if let Some(source) = source {
            for (key, _) in new {
                let value = source.get(key).and_then(|v| v.as_str());
                written.push(value.map(String::from));
            }
            source.retain(|k, _| !new.iter().any(|(key, _)| is_text(k, key)));
        }
        (
            rivet_yaml::Value::Mapping(fields.unwrap_or_default()),
            written,
        )
    };
    let (rest_before, _) = split(&before);
    let (rest_after, written) = split(&after);
    let want: Vec<_> = new.iter().map(|(_, v)| Some(v.to_string())).collect();
    if !same_value(&rest_before, &rest_after) || written != want {
        return Err(refuse(
            "it would not be read back as written. Change it by hand",
        ));
    }
    Ok(out)
}

/// The entries of `artifacts:` as text, see [`split_artifacts`].
pub struct SplitArtifacts {
    /// Each with its `- ` at the left margin and the comments above it.
    pub entries: Vec<String>,
    /// The numbers of the lines that are in no entry.
    pub left: Vec<usize>,
}

/// Where the entries of `artifacts:` stand, by line numbers.
pub(crate) struct EntryScan {
    /// The line of the key.
    pub header: usize,
    /// The column of the dashes.
    pub dash: usize,
    /// The line of each dash.
    pub starts: Vec<usize>,
    /// The line after the list.
    pub end: usize,
}

/// `None` if the entries are not written below each other.
pub(crate) fn scan_entries(lines: &[&str]) -> Option<EntryScan> {
    let blank = |line: &str| line.trim().is_empty();
    let comment = |line: &str| line.trim_start().starts_with('#');
    let (mut header, mut dash) = (None, None);
    let mut starts = Vec::new();
    let mut end = lines.len();
    let mut text_of: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        let column = column_of(line);
        if blank(line) || text_of.is_some_and(|key| column > key) {
            continue;
        }
        text_of = None;
        if comment(line) {
            continue;
        }
        let is_item = line.trim() == "-" || line.trim_start().starts_with("- ");
        if column == 0 && !(is_item && header.is_some()) {
            if header.is_some() {
                end = i;
                break;
            }
            if key_of(line) == Some("artifacts") {
                let (_, value) = line.split_once(':')?;
                if !blank(value) && !comment(value) {
                    return None;
                }
                header = Some(i);
            }
        } else if header.is_some() && is_item && *dash.get_or_insert(column) == column {
            starts.push(i);
        }
        text_of = block_text_key(line);
    }
    Some(EntryScan {
        header: header?,
        dash: dash?,
        starts,
        end,
    })
}

/// Cut a file into the entries of its `artifacts:` list, line by line, so that
/// comments and the way a number is written stay. `None` if the list is not
/// written that way. Whether an entry reads as before is for the caller to
/// check: an alias, for one, needs the entry with the anchor.
pub fn split_artifacts(content: &str) -> Option<SplitArtifacts> {
    let lines: Vec<&str> = content.lines().collect();
    let blank = |line: &str| line.trim().is_empty();
    let comment = |line: &str| line.trim_start().starts_with('#');
    let EntryScan {
        header,
        dash,
        starts,
        end,
    } = scan_entries(&lines)?;
    // Comments below an entry's last line that are not deeper than its dash
    // belong to the next one.
    let mut cuts = vec![header.checked_add(1)?];
    for start in starts.iter().skip(1) {
        let above = lines.get(..*start)?.iter().rev();
        let own = above.take_while(|l| blank(l) || (comment(l) && column_of(l) <= dash));
        cuts.push(start.checked_sub(own.count())?);
    }
    cuts.push(end);
    let entries = cuts
        .windows(2)
        .map(|cut| {
            let part = lines.get(*cut.first()?..*cut.last()?)?;
            let mut text = String::new();
            for line in part {
                text += line.get(column_of(line).min(dash)..).unwrap_or_default();
                text.push('\n');
            }
            let text = text.trim_start_matches('\n').trim_end_matches('\n');
            Some(format!("{text}\n"))
        })
        .collect::<Option<Vec<_>>>()?;
    let left = lines.iter().enumerate().filter(|(i, line)| {
        let outside = *i < header || *i >= end;
        let marker = matches!(line.trim_end(), "---" | "...");
        (outside && !blank(line) && !marker) || (*i == header && line.contains('#'))
    });
    Some(SplitArtifacts {
        entries,
        left: left.map(|(i, _)| i.saturating_add(1)).collect(),
    })
}

/// A file with these entries of [`split_artifacts`].
pub fn join_artifacts(entries: &[&str]) -> String {
    let mut out = String::from("artifacts:\n");
    for line in entries.iter().flat_map(|entry| entry.lines()) {
        if !line.is_empty() {
            out += "  ";
            out += line;
        }
        out.push('\n');
    }
    out
}

/// Double-quote a YAML scalar, escaping backslash/double-quote/control chars
/// using the YAML double-quoted style.
pub(crate) fn yaml_double_quote(s: &str) -> String {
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
            c if c.is_control() || c == '\u{feff}' => {
                out.push_str(&format!("\\u{:04X}", c as u32));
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
    // A block text cannot start with an indented line, end in more than one
    // line break (without `|+`) or hold a control character.
    let indented = s.trim_start_matches('\n').starts_with([' ', '\t']);
    let control = |c: char| c.is_control() && c != '\n' && c != '\t';
    if indented || s.ends_with("\n\n") || s == "\n" || s.contains(control) {
        return yaml_double_quote(s);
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
    let mut want_tags: Option<Vec<String>> = None;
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
        want_tags = Some(current_tags.clone());
        if current_tags.is_empty() {
            editor.remove_field(id, "tags").map_err(Error::Validation)?;
        } else {
            // Each tag is quoted as `add` does it: a bare `release: v1.0` or
            // `a,b` would turn the list into something else.
            let tags_value = yaml_flow_list(&current_tags);
            editor
                .set_field(id, "tags", &tags_value)
                .map_err(Error::Validation)?;
        }
    }

    // Set custom fields
    let mut want_fields = std::collections::BTreeMap::new();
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
        let want = rivet_yaml::from_str::<rivet_yaml::Value>(&quoted_value)
            .map_err(|e| Error::Validation(format!("value for '{key}' in '{id}': {e}")))?;
        want_fields.insert(key.clone(), want);

        if let Some(fields_line) = editor.find_field_in_block(block_start, block_end, "fields") {
            let sub_indent = field_indent + 2;

            // #573: a block child below `fields: { a: 1 }` is invalid YAML, and
            // then every artifact in the file is gone. The key goes into the
            // braces. Written again as a block, the values read the same, but
            // `1.10` became `1.1` and the comment behind them was lost.
            let after_colon = editor.lines[fields_line]
                .split_once("fields:")
                .map(|(_, rest)| rest.trim_start())
                .unwrap_or("")
                .to_string();
            if after_colon.starts_with('{') {
                let in_flow = typed.unwrap_or_else(|| yaml_flow_scalar(value));
                let new = set_in_flow_map(&after_colon, key, &in_flow).ok_or_else(|| {
                    Error::Validation(format!(
                        "cannot set '{key}' of '{id}' here, the file is unchanged: its `fields:` \
                         stand in `{{ }}` over several lines. Change it by hand"
                    ))
                })?;
                let line = &mut editor.lines[fields_line];
                let at = line.len() - after_colon.len();
                line.replace_range(at.., &new);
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

    let mut keys = Vec::new();
    let texts = [
        ("title", &params.set_title),
        ("status", &params.set_status),
        ("release", &params.set_release),
        ("description", &params.set_description),
    ];
    keys.extend(texts.iter().filter(|(_, v)| v.is_some()).map(|(k, _)| *k));
    if want_tags.is_some() {
        keys.push("tags");
    }
    if !params.set_fields.is_empty() {
        keys.push("fields");
    }
    if keys.is_empty() {
        // Nothing may change. No keys at all stand for a removal.
        keys.push("");
    }
    let (before, after) = check_one(content, &out, id, &keys)?;
    let wrong = |what: &str| {
        Err(Error::Validation(format!(
            "cannot change '{what}' of '{id}' here, the file is unchanged: it would not be read \
             back as given. Change it by hand"
        )))
    };
    let lf = |s: &str| s.replace("\r\n", "\n");
    for (key, want) in texts {
        let Some(want) = want else { continue };
        let read = after.get(key).and_then(|v| v.as_str()).unwrap_or("");
        if lf(read) != lf(want) {
            return wrong(key);
        }
    }
    // The reader of the section `loss-scenarios:` prefers this key.
    if params.set_description.is_some()
        && !after.contains_key("type")
        && after.contains_key("scenario")
    {
        return Err(Error::Validation(format!(
            "cannot change the description of '{id}' here, the file is unchanged: its text \
             stands in `scenario:`. Change it by hand"
        )));
    }
    if let Some(want) = want_tags {
        let read = after.get("tags").and_then(|v| v.as_sequence());
        let read: Vec<_> = read.into_iter().flatten().map(|t| t.as_str()).collect();
        if read != want.iter().map(|t| Some(t.as_str())).collect::<Vec<_>>() {
            return wrong("tags");
        }
    }
    if !params.set_fields.is_empty() {
        // Every field that was not named is as before.
        let fields = |a: &rivet_yaml::Mapping| {
            let mut fields = a.get("fields").and_then(|v| v.as_mapping()).cloned();
            if let Some(f) = &mut fields {
                f.retain(|k, _| !params.set_fields.iter().any(|(key, _)| is_text(k, key)));
            }
            fields.unwrap_or_default()
        };
        if !same_value(
            &rivet_yaml::Value::Mapping(fields(&before)),
            &rivet_yaml::Value::Mapping(fields(&after)),
        ) {
            return wrong("fields");
        }
        for (key, _) in &params.set_fields {
            let fields = after.get("fields").and_then(|f| f.as_mapping());
            let read = fields.and_then(|f| f.iter().find(|(k, _)| is_text(k, key)));
            let read = read.map(|(_, value)| value);
            if read != Some(&want_fields[key]) {
                return wrong(key);
            }
        }
    }

    Ok(out)
}

pub(crate) fn same_value(a: &rivet_yaml::Value, b: &rivet_yaml::Value) -> bool {
    // `.nan` is not equal to itself.
    a == b || rivet_yaml::to_string(a).ok() == rivet_yaml::to_string(b).ok()
}

/// Whether a YAML key or id is what the user names `text`. An id `100` reads as
/// a number.
fn is_text(value: &rivet_yaml::Value, text: &str) -> bool {
    match value.as_str() {
        Some(value) => value == text,
        None => rivet_yaml::from_str::<rivet_yaml::Value>(text).is_ok_and(|v| v == *value),
    }
}

fn is_number(text: &str) -> bool {
    rivet_yaml::from_str::<rivet_yaml::Value>(text).is_ok_and(|v| v.is_number())
}

/// `text` as YAML. The result of one edit is the start of the next one, so the
/// last text is kept.
fn read_shared(text: &str) -> Result<std::rc::Rc<rivet_yaml::Value>, String> {
    type Last = Option<(String, std::rc::Rc<rivet_yaml::Value>)>;
    thread_local! {
        static LAST: std::cell::RefCell<Last> = const { std::cell::RefCell::new(None) };
    }
    let known = LAST.with_borrow(|last| {
        let last = last.as_ref().filter(|(known, _)| known == text);
        last.map(|(_, value)| value.clone())
    });
    if let Some(value) = known {
        return Ok(value);
    }
    let value = rivet_yaml::from_str::<rivet_yaml::Value>(text).map_err(|e| e.to_string())?;
    let value = std::rc::Rc::new(value);
    LAST.set(Some((text.to_string(), value.clone())));
    Ok(value)
}

/// The list entries that are the artifacts `ids`. An entry of `artifacts:` is
/// one; in other lists, one that names an artifact may be a mention of it, so
/// it has to be the only one. The error is an id for which that does not hold.
fn entries_of<'a>(
    value: &'a rivet_yaml::Value,
    ids: &[&str],
) -> Result<Vec<&'a rivet_yaml::Mapping>, String> {
    use rivet_yaml::{Mapping, Value};
    struct Search<'a, 'i> {
        texts: std::collections::HashMap<&'i str, usize>,
        others: Vec<(Value, usize)>,
        /// For each id the entries of `artifacts:`, and those of other lists.
        found: Vec<[Vec<&'a Mapping>; 2]>,
    }
    impl<'a> Search<'a, '_> {
        fn list(&mut self, items: &'a [Value], direct: bool) {
            for item in items {
                let id = item.as_mapping().and_then(|map| map.get("id"));
                let at = id.and_then(|id| match id.as_str() {
                    Some(text) => self.texts.get(text).copied(),
                    None => self.others.iter().find(|(v, _)| v == id).map(|(_, i)| *i),
                });
                let found = at.and_then(|at| self.found.get_mut(at));
                if let (Some([artifacts, others]), Some(map)) = (found, item.as_mapping()) {
                    match direct {
                        true => artifacts.push(map),
                        false => others.push(map),
                    }
                }
                self.walk(item);
            }
        }
        fn walk(&mut self, value: &'a Value) {
            match value {
                Value::Sequence(items) => self.list(items, false),
                Value::Mapping(map) => map.iter().for_each(|(_, v)| self.walk(v)),
                _ => {}
            }
        }
    }
    let numbered = || ids.iter().enumerate().map(|(i, id)| (*id, i));
    let mut search = Search {
        texts: numbered().collect(),
        others: numbered()
            .filter_map(|(id, i)| Some((rivet_yaml::from_str::<Value>(id).ok()?, i)))
            .filter(|(value, _)| value.as_str().is_none())
            .collect(),
        found: vec![Default::default(); ids.len()],
    };
    match value {
        Value::Mapping(map) => {
            for (key, value) in map {
                match value.as_sequence() {
                    Some(items) if key.as_str() == Some("artifacts") => search.list(items, true),
                    _ => search.walk(value),
                }
            }
        }
        // The lines of one artifact, see `check_lines`.
        Value::Sequence(items) => search.list(items, true),
        _ => {}
    }
    let found = search.found.into_iter().zip(ids);
    found
        .map(
            |([artifacts, others], id)| match (&artifacts[..], &others[..]) {
                ([one], _) | ([], [one]) => Ok(*one),
                ([], []) => Err(format!("'{id}' would not be read back")),
                _ => Err(twice(id)),
            },
        )
        .collect()
}

fn twice(id: &str) -> String {
    format!("the id '{id}' stands twice in it, and one of them may be a mention")
}

type BeforeAfter = (rivet_yaml::Mapping, rivet_yaml::Mapping);

/// Check that `new` reads as `old` does except for `keys` of the artifacts
/// `ids`, and return each of these artifacts as it was and as it is. With no
/// keys, the artifacts themselves must be gone.
///
/// The editor works on lines. A layout it does not know can make a line of one
/// artifact part of another, and the file may still parse.
pub fn check_edit(
    old: &str,
    new: &str,
    ids: &[&str],
    keys: &[&str],
) -> Result<Vec<BeforeAfter>, Error> {
    check_text(old, new, ids, keys, true).map_err(|why| {
        let id = ids.first().unwrap_or(&"");
        Error::Validation(format!(
            "cannot change '{id}' here, the file is unchanged: {why}. Change it by hand"
        ))
    })
}

/// [`check_edit`] for one artifact.
fn check_one(old: &str, new: &str, id: &str, keys: &[&str]) -> Result<BeforeAfter, Error> {
    let checked = check_edit(old, new, &[id], keys)?;
    Ok(checked.into_iter().next().unwrap_or_default())
}

fn check_text(
    old: &str,
    new: &str,
    ids: &[&str],
    keys: &[&str],
    is_file: bool,
) -> Result<Vec<BeforeAfter>, String> {
    let before = match (read_shared(old), ids) {
        (Ok(value), _) => value,
        // The reader of sections accepts more than YAML does.
        (Err(_), [id]) if is_file => return check_lines(old, new, id, keys),
        (Err(e), _) => return Err(format!("the file does not read as YAML: {e}")),
    };
    let after = read_shared(new).map_err(|e| format!("the result does not read as YAML: {e}"))?;
    let was = match (entries_of(&before, ids), ids) {
        (Ok(entries), _) => entries,
        // As numbers, 1.1 and 1.10 are one. The lines tell them apart.
        (Err(_), [id]) if is_file && is_number(id) => {
            read_shared(new).map_err(|e| format!("the result does not read as YAML: {e}"))?;
            return check_lines(old, new, id, keys);
        }
        (Err(e), _) => return Err(e),
    };
    let is = match keys.is_empty() {
        true => Vec::new(),
        false => entries_of(&after, ids)?,
    };
    let numbered = |entries: &[&rivet_yaml::Mapping]| {
        let entries = entries.iter().enumerate();
        entries
            .map(|(i, map)| (std::ptr::from_ref(*map), i))
            .collect()
    };
    let but = Except {
        was: numbered(&was),
        is: numbered(&is),
        keys,
    };
    if !but.same(&before, &after) {
        return Err("something else in it would change too".into());
    }
    let is = is
        .into_iter()
        .cloned()
        .chain(std::iter::repeat_with(Default::default));
    Ok(was.into_iter().cloned().zip(is).collect())
}

/// Compares two texts except for `keys` of some entries, which are numbered.
struct Except<'a> {
    was: std::collections::HashMap<*const rivet_yaml::Mapping, usize>,
    is: std::collections::HashMap<*const rivet_yaml::Mapping, usize>,
    keys: &'a [&'a str],
}

impl Except<'_> {
    fn same(&self, a: &rivet_yaml::Value, b: &rivet_yaml::Value) -> bool {
        use rivet_yaml::Value;
        match (a, b) {
            (Value::Mapping(a), Value::Mapping(b)) => {
                let (was, is) = (
                    self.was.get(&std::ptr::from_ref(a)),
                    self.is.get(&std::ptr::from_ref(b)),
                );
                let counts = |key: &Value| {
                    was.is_none() || !key.as_str().is_some_and(|key| self.keys.contains(&key))
                };
                let entries = |m: &rivet_yaml::Mapping| m.keys().filter(|k| counts(k)).count();
                was == is
                    && entries(a) == entries(b)
                    && a.iter()
                        .filter(|(key, _)| counts(key))
                        .all(|(key, a)| b.get(key).is_some_and(|b| self.same(a, b)))
            }
            (Value::Sequence(a), b) => {
                let gone = |v: &&Value| {
                    let map = v.as_mapping().map(std::ptr::from_ref);
                    self.keys.is_empty() && map.is_some_and(|map| self.was.contains_key(&map))
                };
                let left: Vec<_> = a.iter().filter(|v| !gone(v)).collect();
                match b {
                    Value::Sequence(b) => {
                        left.len() == b.len() && left.iter().zip(b).all(|(a, b)| self.same(a, b))
                    }
                    // `artifacts:` without an entry is null.
                    Value::Null => left.is_empty() && !a.is_empty(),
                    _ => false,
                }
            }
            _ => same_value(a, b),
        }
    }
}

/// The check for a file that is not YAML as a whole: no line outside the
/// artifact changes, and its own lines pass [`check_text`].
fn check_lines(old: &str, new: &str, id: &str, keys: &[&str]) -> Result<Vec<BeforeAfter>, String> {
    let (was, is) = (YamlEditor::parse(old), YamlEditor::parse(new));
    if was.is_ambiguous(id) {
        return Err(twice(id));
    }
    let (start, end) = was
        .find_artifact_block(id)
        .ok_or_else(|| format!("'{id}' is not in it"))?;
    let (above, rest) = was.lines.split_at(start);
    let (block, below) = rest.split_at(end.saturating_sub(start));
    let changed = is.lines.strip_prefix(above);
    let changed = changed.and_then(|lines| lines.strip_suffix(below));
    let changed = changed.ok_or("something else in it would change too")?;
    if keys.is_empty() {
        return match changed.iter().all(|line| line.trim().is_empty()) {
            true => Ok(vec![Default::default()]),
            false => Err("a part of it would stay".into()),
        };
    }
    let dash = block.first().map_or(0, |line| column_of(line));
    let text = |lines: &[String]| -> String {
        let lines = lines.iter().map(|line| {
            let cut = column_of(line).min(dash);
            format!("{}\n", line.get(cut..).unwrap_or_default())
        });
        lines.collect()
    };
    check_text(&text(block), &text(changed), &[id], keys, false)
}

/// What `rivet stamp` writes, see [`YamlEditor::merge_provenance`].
pub struct Stamp<'a> {
    pub created_by: Option<&'a str>,
    pub model: Option<&'a str>,
    pub session_id: Option<&'a str>,
    pub timestamp: Option<&'a str>,
    pub reviewed_by: Option<&'a str>,
}

/// Stamp the artifacts `ids` in YAML text. Returns the new text, the ids that
/// are stamped, and the others with the reason. An entry in a layout that the
/// editor does not know does not cost the other ones their stamp.
pub fn stamp_yaml(
    content: &str,
    ids: &[&str],
    stamp: &Stamp,
) -> (String, Vec<String>, Vec<(String, String)>) {
    let merge = |editor: &mut YamlEditor, id: &str| {
        editor.merge_provenance(
            id,
            stamp.created_by,
            stamp.model,
            stamp.session_id,
            stamp.timestamp,
            stamp.reviewed_by,
        )
    };
    let check = |old: &str, new: &str, ids: &[&str]| -> Result<(), String> {
        let checked = check_edit(old, new, ids, &["provenance"]).map_err(|e| e.to_string())?;
        match checked.iter().all(|(was, is)| stamp.is_kept(was, is)) {
            true => Ok(()),
            false => Err("the file is unchanged: its provenance would lose something".into()),
        }
    };
    // All at once, as the check reads the whole file. If one of them cannot be
    // stamped, each half on its own.
    let mut good = content.to_string();
    let (mut stamped, mut skipped) = (Vec::new(), Vec::new());
    let mut todo = vec![ids];
    while let Some(ids) = todo.pop() {
        let mut editor = YamlEditor::parse(&good);
        let mut done = Vec::new();
        let mut why = None;
        for id in ids {
            match merge(&mut editor, id) {
                Ok(()) => done.push(*id),
                Err(e) => why = Some(e),
            }
        }
        let out = editor.to_string();
        if why.is_none() && !ids.is_empty() {
            why = check(&good, &out, &done).err();
        }
        match (why, ids) {
            (None, _) => {
                good = if ids.is_empty() { good } else { out };
                stamped.extend(ids.iter().map(|id| id.to_string()));
            }
            (Some(why), [id]) => skipped.push((id.to_string(), why)),
            (Some(_), _) => {
                let (first, second) = ids.split_at(ids.len().div_ceil(2));
                todo.extend([second, first]);
            }
        }
    }
    (good, stamped, skipped)
}

impl Stamp<'_> {
    /// Whether the provenance of an artifact has all it had, but for what this
    /// stamp sets.
    fn is_kept(&self, was: &rivet_yaml::Mapping, is: &rivet_yaml::Mapping) -> bool {
        use rivet_yaml::Value;
        let entries = |a: &rivet_yaml::Mapping| {
            let entries = a.get("provenance").and_then(|p| p.as_mapping());
            entries.cloned().unwrap_or_default()
        };
        let (was, is) = (entries(was), entries(is));
        let given = [
            self.created_by,
            self.model,
            self.session_id,
            None,
            self.reviewed_by,
        ];
        let given = |key: &str| {
            let at = PROVENANCE_KEYS.iter().position(|k| *k == key);
            at.and_then(|at| given.get(at).copied().flatten())
        };
        let kept = was.iter().all(|(key, was)| {
            let is = is.get(key);
            let given = key.as_str().and_then(given);
            // A `4.10` may be quoted now.
            let same = |is: &Value| {
                let text = is.as_str().filter(|_| was.as_str().is_none());
                same_value(was, is) || text.is_some_and(|text| is_text(was, text))
            };
            given.is_some() || *was == Value::Null || is.is_some_and(same)
        });
        let set = PROVENANCE_KEYS.iter().all(|key| {
            given(key).is_none_or(|text| is.get(*key).and_then(|v| v.as_str()) == Some(text))
        });
        kept && set
    }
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
/// Returns [`Error::Validation`] if the source artifact is not in `content`,
/// or if the new text would not read as the old one plus this link.
pub fn add_link_yaml(content: &str, source_id: &str, link: &Link) -> Result<String, Error> {
    let mut editor = YamlEditor::parse(content);
    editor
        .add_link(source_id, &link.link_type, &link.target)
        .map_err(Error::Validation)?;
    let out = editor.to_string();
    let (before, after) = check_one(content, &out, source_id, &["links"])
        .map_err(|e| Error::Validation(format!("{e}. Write `links:` as one entry per line")))?;
    let mut read = links_of(&after);
    // The new entry stands last.
    let added = read.pop().is_some_and(|last| is_link(&last, link));
    if !added || read != links_of(&before) {
        return Err(Error::Validation(format!(
            "could not add the link to '{source_id}', the file is unchanged: its other links \
             would change"
        )));
    }
    Ok(out)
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
    let out = editor.to_string();
    let (before, after) = check_one(&content, &out, source_id, &["links"])?;
    let link = Link {
        link_type: link_type.into(),
        target: target_id.into(),
        external: None,
    };
    let mut want = links_of(&before);
    if let Some(at) = want.iter().position(|l| is_link(l, &link)) {
        want.remove(at);
    }
    if links_of(&after) != want {
        return Err(Error::Validation(format!(
            "could not remove the link from '{source_id}', the file is unchanged: another link \
             would change. Remove it by hand"
        )));
    }

    std::fs::write(file_path, out)
        .map_err(|e| Error::Io(format!("{}: {}", file_path.display(), e)))?;

    Ok(())
}

fn links_of(artifact: &rivet_yaml::Mapping) -> Vec<rivet_yaml::Value> {
    let links = artifact.get("links").and_then(|l| l.as_sequence());
    links.cloned().unwrap_or_default()
}

fn is_link(entry: &rivet_yaml::Value, link: &Link) -> bool {
    is_text(&entry["type"], &link.link_type) && is_text(&entry["target"], &link.target)
}

/// Remove an artifact from YAML text, returning the new text.
///
/// # Errors
/// Returns [`Error::Validation`] if the artifact is not in `content`, or if
/// anything else in it would change.
pub fn remove_artifact_yaml(content: &str, id: &str) -> Result<String, Error> {
    let mut editor = YamlEditor::parse(content);
    editor.remove_artifact(id).map_err(Error::Validation)?;
    let out = editor.to_string();
    check_edit(content, &out, &[id], &[]).map(|_| out)
}

/// Remove an artifact from its YAML file using the safe editor.
pub fn remove_artifact_from_file(artifact_id: &str, file_path: &Path) -> Result<(), Error> {
    let content = std::fs::read_to_string(file_path)
        .map_err(|e| Error::Io(format!("{}: {}", file_path.display(), e)))?;

    let out = remove_artifact_yaml(&content, artifact_id)?;

    std::fs::write(file_path, out)
        .map_err(|e| Error::Io(format!("{}: {}", file_path.display(), e)))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // rivet: verifies REQ-004
    #[test]
    fn a_key_is_set_in_braces_and_nothing_else_moves() {
        for (line, key, want) in [
            ("{a: 1.10}  # why", "b", Some("{a: 1.10, b: v}  # why")),
            ("{ a: 1 }", "b", Some("{ a: 1, b: v }")),
            ("{a: 1,}", "b", Some("{a: 1, b: v}")),
            ("{}", "b", Some("{b: v}")),
            ("{ a : 1 , b: 2 }", "a", Some("{ a: v , b: 2 }")),
            ("{\"a\": 1, b: [x, y]}", "a", Some("{a: v, b: [x, y]}")),
            ("{b: {a: 1}, c: 2}", "a", Some("{b: {a: 1}, c: 2, a: v}")),
            ("{b: [1, 2], a: 3}", "b", Some("{b: v, a: 3}")),
            ("{b: 'it''s, }', a: 3}", "a", Some("{b: 'it''s, }', a: v}")),
            ("{b: it's, a: 3}", "a", Some("{b: it's, a: v}")),
            (
                "{b: \"\\\", }\", a: 3}",
                "a",
                Some("{b: \"\\\", }\", a: v}"),
            ),
            ("{a: 1,", "b", None),
            ("{a: '1", "b", None),
        ] {
            let got = set_in_flow_map(line, key, "v");
            assert_eq!(got.as_deref(), want, "{line} {key}");
        }
    }

    // rivet: verifies REQ-004
    #[test]
    fn the_entries_of_a_file_are_cut_with_their_comments() {
        let text = "# head\n---\nartifacts:  # all\n\n# one\n- id: A\n  text: |\n    x\n\n    # text\n    - id: Z\n  list:\n  - id: B\n    # of the list\n\n# two\n- id: C\nother: 1\n";
        let split = split_artifacts(text).unwrap();
        assert_eq!(
            split.entries,
            [
                "# one\n- id: A\n  text: |\n    x\n\n    # text\n    - id: Z\n  list:\n  - id: B\n    # of the list\n",
                "# two\n- id: C\n",
            ]
        );
        assert_eq!(split.left, [1, 3, 18]);
        let parts: Vec<&str> = split.entries.iter().map(String::as_str).collect();
        let joined = join_artifacts(&parts);
        let read = |text: &str| rivet_yaml::from_str::<rivet_yaml::Value>(text).unwrap();
        assert_eq!(read(&joined).get("artifacts"), read(text).get("artifacts"));
        assert!(split_artifacts("artifacts: [{id: A}]\n").is_none());
        assert!(split_artifacts("losses:\n- id: A\n").is_none());
        assert!(split_artifacts("artifacts:\n").is_none());
    }

    // rivet: verifies REQ-004
    #[test]
    fn a_source_hash_is_written_where_the_key_stands() {
        let head = "artifacts:\n  - id: A-10\n    fields:\n      cited-source: {uri: x}\n  - id: A-1\n    fields:\n";
        for (source, want) in [
            (
                "      cited-source:\n        uri: y\n        sha256: 0  # QA\n",
                "      cited-source:\n        uri: y\n        sha256: abc  # QA\n        last-checked: now\n",
            ),
            (
                "      a: 1.10\n      cited-source: {uri: y}  # c\n      b: 2\n",
                "      a: 1.10\n      cited-source: {uri: y, sha256: abc, last-checked: now}  # c\n      b: 2\n",
            ),
            (
                "      cited-source:\n          uri: y\n          \"sha256\": 0\n\n      # b\n      b: 2\n",
                "      cited-source:\n          uri: y\n          sha256: abc\n          last-checked: now\n\n      # b\n      b: 2\n",
            ),
        ] {
            let got = set_cited_source_yaml(&format!("{head}{source}"), "A-1", "abc", "now");
            assert_eq!(got.unwrap(), format!("{head}{want}"));
        }
        for source in [
            "      b: 2\n",
            "      cited-source:\n",
            "      cited-source: {uri: y,\n        kind: file}\n",
        ] {
            let text = format!("{head}{source}");
            assert!(
                set_cited_source_yaml(&text, "A-1", "abc", "now").is_err(),
                "{source}"
            );
        }
        assert!(set_cited_source_yaml(head, "A", "abc", "now").is_err());
        // A digest of digits only stays a text.
        let text = format!("{head}      cited-source:\n        uri: y\n");
        let out = set_cited_source_yaml(&text, "A-1", "123", "2026-12-24").unwrap();
        assert!(
            out.contains("sha256: \"123\"") || out.contains("sha256: '123'"),
            "{out}"
        );
    }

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
        assert_eq!(editor.to_string(), SAMPLE_YAML);
        let ended = format!("{SAMPLE_YAML}\n");
        assert_eq!(YamlEditor::parse(&ended).to_string(), ended);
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

    /// #809: an entry at another column than the others' made the file
    /// unreadable, and with it every artifact in it.
    // rivet: partially-verifies REQ-296
    #[test]
    fn add_link_keeps_the_column_of_the_existing_links() {
        let link = Link {
            link_type: "refines".into(),
            target: "REQ-3".into(),
            external: None,
        };
        let read = |src: &str| {
            let out = add_link_yaml(src, "REQ-1", &link).unwrap();
            let v: rivet_yaml::Value = rivet_yaml::from_str(&out).unwrap();
            assert_eq!(v["artifacts"].as_sequence().unwrap().len(), 2, "{out}");
            assert_eq!(v["artifacts"][1]["id"].as_str(), Some("REQ-2"));
            v["artifacts"][0].clone()
        };
        for pad in ["", "  ", "    "] {
            let a = read(&format!(
                "artifacts:\n- id: REQ-1\n  links:\n  {pad}- type: traces-to\n    {pad}target: REQ-2\n  \
                 tags: [x]\n\n- id: REQ-2\n"
            ));
            let targets: Vec<_> = a["links"]
                .as_sequence()
                .unwrap()
                .iter()
                .map(|l| l["target"].as_str().unwrap())
                .collect();
            assert_eq!(targets, ["REQ-2", "REQ-3"]);
            assert_eq!(a["tags"][0].as_str(), Some("x"));
        }
        let a = read("artifacts:\n- id: REQ-1\n  links: []\n  title: t\n- id: REQ-2\n");
        assert_eq!(a["links"][0]["type"].as_str(), Some("refines"));
        assert_eq!(a["title"].as_str(), Some("t"));
        // A flow list with entries cannot be extended: refused, not broken.
        let flow = "artifacts:\n- id: REQ-1\n  links: [{type: a, target: REQ-2}]\n- id: REQ-2\n";
        let e = add_link_yaml(flow, "REQ-1", &link).unwrap_err().to_string();
        assert!(e.contains("the file is unchanged"), "{e}");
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

    /// Each of these changed another part of the file, or left it unreadable,
    /// and the command reported success.
    // rivet: verifies REQ-007, CC-L-14
    #[test]
    fn an_edit_changes_only_what_it_was_asked_to() {
        use rivet_yaml::Value;
        let schema = crate::schema::Schema::merge(&[]);
        let read = |text: &str| -> Value { rivet_yaml::from_str(text).expect("reads") };
        let file = |body: &str| {
            format!(
                "artifacts:\n  - id: A-1\n    title: one\n{body}\n  # About two.\n  - id: A-2\n    \
                 title: two\n    status: draft\n"
            )
        };
        let modify = |text: &str, id: &str, params: crate::mutate::ModifyParams| {
            let mut store = crate::store::Store::new();
            let v = read(text);
            for a in v["artifacts"].as_sequence().unwrap() {
                let tags = a["tags"].as_sequence().into_iter().flatten();
                store.upsert(crate::model::Artifact {
                    id: a["id"].as_str().unwrap().into(),
                    tags: tags.map(|t| t.as_str().unwrap().into()).collect(),
                    ..Default::default()
                });
            }
            modify_artifact_yaml(text, id, &params, &store, &schema)
        };
        // The last tag goes, and the field above stays.
        for tags in [
            "tags:\n      - x",
            "tags:\n    - x",
            "tags: [x]",
            "tags:\n  # why\n      - x",
            "tags: [\n      x]",
        ] {
            let text = file(&format!("    status: draft\n    {tags}\n    note: n\n"));
            let params = crate::mutate::ModifyParams {
                remove_tags: vec!["x".into()],
                ..Default::default()
            };
            let out = read(&modify(&text, "A-1", params).unwrap());
            let mut want = read(&text);
            let one = &mut want["artifacts"][0];
            one.as_mapping_mut().unwrap().remove("tags");
            assert_eq!(out, want, "{tags}");
        }
        // A comment at any column is inside the entry, one before the next
        // entry belongs to that.
        for body in [
            "    status: draft\n#   release: v2\n    note: n\n",
            "    text: |\n      a\n\n        - id: A-2\n          title: example\n      b\n",
            "    fields:\n      text: >-\n        x\n          - id: A-2\n        y\n    note: n\n",
        ] {
            let text = file(body);
            let out = match remove_artifact_yaml(&text, "A-1") {
                Ok(out) => out,
                Err(e) => panic!("{body}: {e}"),
            };
            assert!(
                out.starts_with("artifacts:\n") && out.contains("  # About two.\n  - id: A-2\n"),
                "{out}"
            );
            assert_eq!(read(&out)["artifacts"][0], read(&text)["artifacts"][1]);
            let params = crate::mutate::ModifyParams {
                set_status: Some("approved".into()),
                ..Default::default()
            };
            let mut want = read(&text);
            want["artifacts"][1]["status"] = "approved".into();
            assert_eq!(read(&modify(&text, "A-2", params).unwrap()), want, "{body}");
            let out = read(&remove_artifact_yaml(&text, "A-2").unwrap());
            assert_eq!(out["artifacts"][0], read(&text)["artifacts"][0]);
        }
        // What the editor cannot do is refused.
        let shared =
            "artifacts:\n  - id: A-1\n    fields: &f\n      a: x\n  - id: A-2\n    fields: *f\n";
        assert!(remove_artifact_yaml(shared, "A-1").is_err());
        for (text, key) in [(shared, "a"), (file("").as_str(), "a #b"), (shared, "b")] {
            let params = crate::mutate::ModifyParams {
                set_fields: vec![(key.into(), "1".into())],
                ..Default::default()
            };
            let e = modify(text, "A-1", params).unwrap_err().to_string();
            assert!(e.contains("A-1"), "{key}: {e}");
        }
        // The check itself: another artifact, and a field that was not named.
        let text = file("    status: draft\n");
        for other in [("title: two", "title: 2"), ("title: one", "title: 1")] {
            let new = text.replace(other.0, other.1);
            assert!(check_edit(&text, &new, &["A-1"], &["status"]).is_err());
        }
        assert!(check_edit(&text, &text, &["A-1"], &[]).is_err());
        assert!(check_edit(&text, &text, &["A-3"], &["status"]).is_err());
    }

    /// An artifact is the entry that is nested least: others may mention it. An
    /// id may be a number, and a file that only the reader of sections accepts
    /// can be edited too.
    // rivet: verifies REQ-007, CC-L-14
    #[test]
    fn an_edit_finds_the_artifact_and_not_a_mention_of_it() {
        let schema = crate::schema::Schema::merge(&[]);
        let params = crate::mutate::ModifyParams {
            set_status: Some("approved".into()),
            ..Default::default()
        };
        let real = |id: &str| format!("  - id: {id}\n    title: two\n    status: draft\n");
        let mentions = [
            "    fields:\n      steps:\n        - id: ID\n          status: draft\n",
            "    fields:\n      steps: [{id: ID, status: draft}]\n",
            "    ref:\n      id: ID\n      status: draft\n",
            "    note: n\n",
            "    note: Timing: too late\n",
        ];
        for id in ["A-2", "100", "1.10"] {
            for mention in mentions {
                let one = format!("  - id: A-1\n    title: one\n{}", mention.replace("ID", id));
                let other = "  - id: A-3\n    title: three\n";
                let real = real(id);
                for (above, below) in [
                    (format!("{one}{other}"), String::new()),
                    (one.clone(), other.to_string()),
                    (String::new(), format!("{one}{other}")),
                ] {
                    let text = format!("artifacts:\n{above}{real}{below}");
                    let mut store = crate::store::Store::new();
                    store.upsert(crate::model::Artifact {
                        id: id.into(),
                        ..Default::default()
                    });
                    let approved = real.replace("draft", "approved");
                    let out = modify_artifact_yaml(&text, id, &params, &store, &schema)
                        .unwrap_or_else(|e| panic!("{e}\n{text}"));
                    assert_eq!(out, format!("artifacts:\n{above}{approved}{below}"));
                    let out =
                        remove_artifact_yaml(&text, id).unwrap_or_else(|e| panic!("{e}\n{text}"));
                    assert_eq!(out, format!("artifacts:\n{above}{below}"));
                }
            }
        }
        let link = Link {
            link_type: "refines".into(),
            target: "100".into(),
            external: None,
        };
        let text = format!("artifacts:\n{}", real("7"));
        let out = add_link_yaml(&text, "7", &link).unwrap();
        assert!(out.ends_with("target: 100\n"), "{out}");
        // In other lists than `artifacts:` an entry may be a mention, at any
        // depth, and then nothing is changed.
        let ca = "controllers:\n  - id: C-1\n    control-actions:\n      - id: CA-2\n        action: go\n";
        let mentions = [
            "review-log:\n  - id: CA-2\n    note: seen\n",
            "  - id: C-2\n    feedback:\n      - id: CA-2\n        note: seen\n",
            "x:\n  - y: {z: [{id: CA-2}]}\n",
        ];
        for tail in ["", "z:\n  - note: Timing: too late\n"] {
            let stamp = |text: &str| {
                let stamp = Stamp {
                    created_by: Some("human"),
                    model: None,
                    session_id: None,
                    timestamp: None,
                    reviewed_by: None,
                };
                stamp_yaml(text, &["CA-2"], &stamp)
            };
            let alone = format!("{ca}{tail}");
            assert_eq!(stamp(&alone).1, ["CA-2"]);
            let left = remove_artifact_yaml(&alone, "CA-2").unwrap();
            assert!(!left.contains("CA-2"), "{left}");
            for mention in &mentions[..if tail.is_empty() { 3 } else { 2 }] {
                let text = format!("{ca}{mention}{tail}");
                assert!(remove_artifact_yaml(&text, "CA-2").is_err(), "{text}");
                let (out, done, skipped) = stamp(&text);
                assert_eq!((out, done.len(), skipped.len()), (text, 0, 1));
            }
        }
        // As numbers these ids are one.
        let text = format!("artifacts:\n{}{}", real("1.1"), real("1.10"));
        let out = remove_artifact_yaml(&text, "1.1").unwrap();
        assert_eq!(out, format!("artifacts:\n{}", real("1.10")));
        // Which of two entries is meant cannot be told.
        let twice = format!("artifacts:\n{0}{0}", real("A-2"));
        let e = remove_artifact_yaml(&twice, "A-2").unwrap_err().to_string();
        assert!(e.contains("twice"), "{e}");
        // Outside YAML too, the check sees a change next to the artifact.
        let text = format!("artifacts:\n{}  - id: A-1\n    note: a: b\n", real("A-2"));
        for (from, to) in [("a: b", "a: c"), ("two", "2")] {
            let new = text.replace(from, to);
            assert!(check_edit(&text, &new, &["A-2"], &["status"]).is_err());
        }
    }

    /// `stamp` keeps who made an artifact in every layout of the block, and
    /// quotes what it writes.
    // rivet: verifies REQ-007
    #[test]
    fn a_stamp_keeps_the_provenance_that_is_there() {
        for (block, extra) in [
            (
                "provenance:\n      created-by: human\n      model: 5\n      timestamp: 2026-01-02T03:04:05Z",
                false,
            ),
            (
                "provenance:\n        created-by: human\n        model: 5\n        timestamp: 2026-01-02T03:04:05Z\n        x:\n          y: 1",
                true,
            ),
            (
                "provenance: {created-by: human, model: 5, timestamp: '2026-01-02T03:04:05Z', x: {y: 1}}",
                true,
            ),
            (
                "provenance: {created-by: human, model: 5,\n      timestamp: \"2026-01-02T03:04:05Z\"}",
                false,
            ),
            (
                "provenance:\n  # who\n      created-by: >-\n        human\n      model: 5\n      timestamp: 2026-01-02T03:04:05Z\n      x: {y: 1}",
                true,
            ),
        ] {
            for reviewer in ["QA: Bob", "Doe, Jane", "Bob #2", "bob"] {
                let text = format!(
                    "artifacts:\n  - id: A-1\n    title: one\n    {block}\n    status: draft\n\n  - id: A-2\n    title: two\n"
                );
                let mut editor = YamlEditor::parse(&text);
                editor
                    .merge_provenance("A-1", None, None, None, Some("now"), Some(reviewer))
                    .unwrap_or_else(|e| panic!("{block}: {e}"));
                let out = editor.to_string();
                check_edit(&text, &out, &["A-1"], &["provenance"])
                    .unwrap_or_else(|e| panic!("{e}\n{out}"));
                let v: rivet_yaml::Value = rivet_yaml::from_str(&out).unwrap();
                let p = &v["artifacts"][0]["provenance"];
                assert_eq!(p["created-by"].as_str(), Some("human"), "{out}");
                assert_eq!(p["timestamp"].as_str(), Some("2026-01-02T03:04:05Z"));
                assert_eq!(p["reviewed-by"].as_str(), Some(reviewer), "{out}");
                assert!(is_text(&p["model"], "5"), "{out}");
                assert_eq!(p["x"]["y"].as_i64(), extra.then_some(1), "{out}");
            }
        }
        // What the stamp does not set stays as it is written.
        let text = "artifacts:\n  - id: A-1\n    provenance:\n      model: 4.10 # keep\n      \
                    session-id: 1e5\n      federation:\n        org: |\n          a\n\n          b\n";
        let stamp = Stamp {
            created_by: None,
            model: None,
            session_id: None,
            timestamp: None,
            reviewed_by: Some("bob"),
        };
        let (out, done, _) = stamp_yaml(text, &["A-1"], &stamp);
        assert_eq!(done, ["A-1"]);
        let left = out.replacen("      created-by: ai-assisted\n", "", 1);
        assert_eq!(left.replacen("      reviewed-by: bob\n", "", 1), text);
        let flow = "artifacts:\n  - id: A-1\n    provenance: {created-by: ai, model: 4.10}\n";
        let (out, ..) = stamp_yaml(flow, &["A-1"], &stamp);
        assert!(out.contains("model: \"4.10\"\n"), "{out}");
        let hex = flow.replace("4.10", "a, federation: {anchor: 0x1F}");
        assert_eq!(stamp_yaml(&hex, &["A-1"], &stamp).0, hex);
        let num = flow.replace("4.10", "a, federation: {anchor: 31}");
        assert!(
            stamp_yaml(&num, &["A-1"], &stamp)
                .0
                .contains("anchor: 31\n")
        );
        // An anchor and comments stay, also next to a value that is the same.
        let noted = "artifacts:\n  - id: A-1\n  # odd\n    provenance: &p # who\n      # me\n      \
                     created-by: human # sure\n    status: draft\n";
        let human = Stamp {
            created_by: Some("human"),
            ..stamp
        };
        let (out, ..) = stamp_yaml(noted, &["A-1"], &human);
        assert_eq!(out.replacen("      reviewed-by: bob\n", "", 1), noted);
        // One entry that cannot be stamped does not cost the other its stamp.
        let two = "artifacts:\n  - id: A-1\n    provenance: {x: 1.10}\n  - id: A-2\n    title: t\n";
        let (out, done, skipped) = stamp_yaml(two, &["A-1", "A-2", "A-3"], &stamp);
        assert_eq!((done, skipped.len()), (vec!["A-2".to_string()], 2));
        assert!(out.starts_with(two), "{out}");
        // A list is not a name.
        let text = "artifacts:\n  - id: A-1\n    provenance: {created-by: [a]}\n";
        let mut editor = YamlEditor::parse(text);
        let e = editor.merge_provenance("A-1", None, None, None, None, None);
        assert!(e.unwrap_err().contains("created-by"));
    }

    /// A tag with a comma became two, also one that the command did not name.
    // rivet: verifies REQ-007
    #[test]
    fn changing_tags_keeps_the_text_of_each_tag() {
        let tags = ["a,b", "[c", "d]", "{e", "f}", "g: h", "i", "-1", "j k"];
        let quoted = tags.map(yaml_double_quote);
        for list in [
            format!(" [{}]", quoted.join(", ")),
            quoted.iter().map(|t| format!("\n      - {t}")).collect(),
            format!(" [{},\n      {}]", quoted[0], quoted[1..].join(",\n      ")),
        ] {
            let content = format!(
                "artifacts:\n  - id: REQ-001\n    type: requirement\n    title: T\n    \
                 tags:{list}\n    status: draft\n"
            );
            let read = |text: &str| -> Vec<String> {
                let v: rivet_yaml::Value = rivet_yaml::from_str(text).expect("parses");
                assert_eq!(v["artifacts"][0]["status"].as_str(), Some("draft"));
                let tags = v["artifacts"][0]["tags"].as_sequence().unwrap();
                tags.iter().map(|t| t.as_str().unwrap().into()).collect()
            };
            assert_eq!(read(&content), tags);
            let mut store = crate::store::Store::new();
            store.upsert(crate::model::Artifact {
                id: "REQ-001".into(),
                artifact_type: "requirement".into(),
                title: "T".into(),
                tags: read(&content),
                ..Default::default()
            });
            let params = crate::mutate::ModifyParams {
                add_tags: vec!["x,y".into()],
                remove_tags: vec!["i".into()],
                ..Default::default()
            };
            let schema = crate::schema::Schema::merge(&[]);
            let out = modify_artifact_yaml(&content, "REQ-001", &params, &store, &schema)
                .unwrap_or_else(|e| panic!("{list}: {e}"));
            let mut want: Vec<&str> = tags.into_iter().filter(|t| *t != "i").collect();
            want.push("x,y");
            assert_eq!(read(&out), want, "{out}");
        }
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
            msg.contains("does not read as YAML"),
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
