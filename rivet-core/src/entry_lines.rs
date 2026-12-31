//! Changes to the artifacts of a file in the lines they are written in, and a
//! second way to read those lines (REQ-443).
//!
//! `schema migrate`, `shard` and `consolidate` replace or delete a file. What
//! the parser made of it is not enough to do that: where the parser reads a
//! text wrong, the wrong text would replace the right one. So the lines are
//! moved, and before anything is written [`places`] or [`same_lines`] compares
//! old and new. Both look at the lines only, and at where each one stands.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::yaml_edit::{column_of, flow_entries, scan_entries, yaml_quote_inline_scalar};

/// What a migration changes in one artifact.
#[derive(Debug, Default, Clone)]
pub(crate) struct Plan {
    /// The old and the new type.
    pub kind: Option<(String, String)>,
    /// Old and new link types.
    pub links: BTreeMap<String, String>,
    /// Old and new names of fields.
    pub renames: BTreeMap<String, String>,
    /// Fields to take away, and whether they go to `fields.legacy`.
    pub drops: BTreeMap<String, bool>,
}

impl Plan {
    pub(crate) fn is_empty(&self) -> bool {
        self.kind.is_none()
            && self.links.is_empty()
            && self.renames.is_empty()
            && self.drops.is_empty()
    }
}

const MARK: &str = "\u{feff}";

/// The lines of a file and which of them are the entries of `artifacts:`.
pub(crate) struct Entries {
    lines: Vec<String>,
    /// From the `- ` to the last line, without the comments that follow.
    ranges: Vec<Range<usize>>,
    dash: usize,
    byte_order_mark: bool,
    line_break_at_end: bool,
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with('#')
}

fn is_item(line: &str) -> bool {
    let text = line.trim();
    text == "-" || text.starts_with("- ")
}

/// Whether the line says something that is not a comment for a later line.
fn is_content(line: &str, column: usize) -> bool {
    let above_next = is_comment(line) && column_of(line) <= column;
    !is_blank(line) && !above_next
}

impl Entries {
    /// `None` if the entries are not written below each other.
    pub(crate) fn read(text: &str) -> Option<Self> {
        let marked = text.strip_prefix(MARK);
        let byte_order_mark = marked.is_some();
        let text = marked.unwrap_or(text);
        let lines: Vec<&str> = text.lines().collect();
        let scan = scan_entries(&lines)?;
        let ends = scan.starts.iter().skip(1).copied().chain([scan.end]);
        let ranges = scan.starts.iter().zip(ends).map(|(&start, next)| {
            let own = lines.get(start..next).unwrap_or_default();
            let last = own.iter().rposition(|line| is_content(line, scan.dash));
            start..start.saturating_add(last.unwrap_or(0)).saturating_add(1)
        });
        Some(Self {
            ranges: ranges.collect(),
            dash: scan.dash,
            byte_order_mark,
            line_break_at_end: text.ends_with('\n'),
            lines: lines.into_iter().map(String::from).collect(),
        })
    }

    pub(crate) fn len(&self) -> usize {
        self.ranges.len()
    }

    /// The number of the line that entry `n` starts at.
    pub(crate) fn line(&self, n: usize) -> usize {
        self.ranges
            .get(n)
            .map_or(1, |range| range.start.saturating_add(1))
    }

    /// The lines of entry `n`, with a space in place of its dash.
    fn get(&self, n: usize) -> Option<Vec<String>> {
        let mut own = self.lines.get(self.ranges.get(n)?.clone())?.to_vec();
        let first = own.first_mut()?;
        first.replace_range(self.dash..self.dash.checked_add(1)?, " ");
        Some(own)
    }

    /// Put `own` in place of entry `n`.
    fn set(&mut self, n: usize, mut own: Vec<String>) -> Option<()> {
        let after = self.dash.checked_add(1)?;
        own.first_mut()?.replace_range(self.dash..after, "-");
        let old = self.ranges.get(n)?.clone();
        let end = old.start.checked_add(own.len())?;
        self.lines.splice(old.clone(), own);
        for range in self.ranges.iter_mut().skip(n.checked_add(1)?) {
            range.start = range.start.checked_sub(old.end)?.checked_add(end)?;
            range.end = range.end.checked_sub(old.end)?.checked_add(end)?;
        }
        *self.ranges.get_mut(n)? = old.start..end;
        Some(())
    }

    pub(crate) fn text(&self) -> String {
        let mut out = String::from(if self.byte_order_mark { MARK } else { "" });
        out += &self.lines.join("\n");
        if self.line_break_at_end {
            out.push('\n');
        }
        out
    }

    /// Carry out `plan` in entry `n`. The error says what is in the way.
    pub(crate) fn migrate(&mut self, n: usize, plan: &Plan) -> Result<(), String> {
        let old = self.get(n).ok_or("its lines are not found")?;
        let mut new = old.clone();
        edit(&mut new, plan)?;
        same_places(&old, &new, plan)?;
        self.set(n, new).ok_or("its lines are not found")?;
        Ok(())
    }

    /// Put `block` in place of the field `field` of entry `n`. `block` gets the
    /// text that stands there, if it is on one line.
    pub(crate) fn replace_field(
        &mut self,
        n: usize,
        field: &str,
        block: impl FnOnce(Option<&str>) -> String,
    ) -> Result<(), String> {
        let mut own = self.get(n).ok_or("its lines are not found")?;
        fields_as_lines(&mut own)?;
        let of = |keys: &[Key]| keys.iter().find(|key| key.name == field).cloned();
        let top = keys(&own, 0..own.len());
        let below = top.iter().find(|key| key.name == "fields");
        let below = below.map(|fields| keys(&own, fields.below()));
        let key = below.and_then(|keys| of(&keys)).or_else(|| of(&top));
        let key = key.ok_or_else(|| format!("the field `{field}` is not found"))?;
        let line = own.get(key.line).ok_or("its lines are not found")?;
        let value = line.split_once(':').map(|(_, value)| value.trim());
        let one_line = key.end == key.line.saturating_add(1);
        let all = own.get(key.line..key.end).unwrap_or_default();
        if !one_line
            && all
                .iter()
                .any(|line| is_comment(line) || line.contains(" #"))
        {
            return Err(format!(
                "`{field}` goes on below its line, and it has a comment or a ` #` in its text. Take \
                 that away or put it somewhere else"
            ));
        }
        let text = block(value.filter(|_| one_line));
        let indent = " ".repeat(key.column);
        let lines: Vec<String> = text.lines().map(|l| format!("{indent}{l}")).collect();
        own.splice(key.line..key.end, lines);
        self.set(n, own).ok_or("its lines are not found")?;
        Ok(())
    }

    /// The only entry whose `id:` is `id`.
    pub(crate) fn find(&self, id: &str) -> Result<usize, String> {
        let is_it = |n: &usize| {
            let own = self.get(*n).unwrap_or_default();
            let key = keys(&own, 0..own.len())
                .into_iter()
                .find(|k| k.name == "id");
            let line = key.and_then(|key| own.get(key.line).cloned());
            let value = line.and_then(|line| Some(line.split_once(':')?.1.trim().to_string()));
            value.is_some_and(|value| bare(&value) == id)
        };
        let mut found = (0..self.len()).filter(is_it);
        match (found.next(), found.next()) {
            (Some(n), None) => Ok(n),
            (None, _) => Err(format!("no entry of `artifacts:` starts with the id {id}")),
            (Some(_), Some(_)) => Err(format!("{id} is there more than once")),
        }
    }

    /// Put the lines that `id` has in `other` in place of the ones here.
    pub(crate) fn take_over(&mut self, id: &str, other: &Self) -> Result<(), String> {
        let theirs = other
            .get(other.find(id)?)
            .ok_or("its lines are not found")?;
        if self.dash != other.dash {
            return Err("the list stands at another column than before".into());
        }
        self.set(self.find(id)?, theirs)
            .ok_or("its lines are not found".into())
    }
}

/// A value without its comment and its quotes.
fn bare(value: &str) -> &str {
    let value = value.trim();
    for quote in ['"', '\''] {
        if let Some((inside, _)) = value.strip_prefix(quote).and_then(|v| v.split_once(quote)) {
            return inside;
        }
    }
    value.split(" #").next().unwrap_or(value).trim_end()
}

/// A key of a block mapping and the lines that belong to it.
#[derive(Debug, Clone)]
struct Key {
    name: String,
    column: usize,
    /// The first of the comments above it, also with blank lines in between or
    /// at the left margin.
    heading: usize,
    /// The line of the key itself, and the bytes before its colon.
    line: usize,
    colon: usize,
    end: usize,
}

impl Key {
    /// The lines below the key.
    fn below(&self) -> Range<usize> {
        self.line.saturating_add(1)..self.end
    }
}

/// Whether the comment `line` is about what stands above it and not about the
/// line below it, which starts at `below`: it is deeper than that line, or it is
/// an item taken out of the list whose last item is at `item`. `goes_on` says
/// that the line above is such an item, and this can be more of it.
fn is_about_above(line: &str, below: usize, item: Option<usize>, goes_on: bool) -> bool {
    let at = column_of(line);
    let text = line.trim_start().trim_start_matches('#');
    let more = goes_on && text.starts_with("  ");
    let text = text.trim_start();
    at > below || (item == Some(at) && (more || text == "-" || text.starts_with("- ")))
}

/// The keys of the mapping that starts at the first line of `range`.
fn keys(lines: &[String], range: Range<usize>) -> Vec<Key> {
    let mut keys: Vec<Key> = Vec::new();
    let mut column = None;
    let mut heading = None;
    // The column of the list item above, when it is the last line at it.
    let mut item = None;
    let mut goes_on = false;
    for i in range {
        let Some(line) = lines.get(i) else { break };
        let at = column_of(line);
        let above = is_comment(line) && is_about_above(line, column.unwrap_or(at), item, goes_on);
        goes_on = above;
        if is_blank(line) || (is_comment(line) && !above) {
            heading = heading.or(is_comment(line).then_some(i));
            continue;
        }
        let column = *column.get_or_insert(at);
        let text = line.get(at..).unwrap_or_default();
        if !is_comment(line) {
            item = (at == column && is_item(line))
                .then_some(at)
                .or(item.filter(|_| at > column));
        }
        // Brackets may close at the column of their key.
        if at == column && !is_item(line) && !above && !text.starts_with([']', '}']) {
            let name = key_and_value(text).map_or(text, |(name, _, _)| name);
            keys.push(Key {
                name: name.trim().trim_matches(['"', '\'']).to_string(),
                column,
                heading: heading.unwrap_or(i),
                line: i,
                colon: at.saturating_add(name.len()),
                end: i.saturating_add(1),
            });
        } else if let Some(key) = keys.last_mut() {
            key.end = i.saturating_add(1);
        }
        heading = None;
    }
    keys
}

/// The key as it is written, the value behind it, and the colon between them.
fn key_and_value(text: &str) -> Option<(&str, &str, usize)> {
    let quote = text.chars().next().filter(|c| matches!(c, '"' | '\''));
    let from = match quote {
        Some(q) => text.get(1..)?.find(q)?.checked_add(2)?,
        None => 0,
    };
    // A colon in a comment is none.
    let rest = text.get(from..)?;
    let rest = rest.split(" #").next()?;
    let rest = rest.split("\t#").next()?;
    let colon = rest
        .find(": ")
        .or_else(|| rest.find(":\t"))
        .or_else(|| rest.len().checked_sub(1).filter(|_| rest.ends_with(':')))?;
    let colon = from.checked_add(colon)?;
    let value = text.get(colon.checked_add(1)?..)?.trim();
    Some((text.get(..colon)?, value, colon))
}

/// Write an entry `{id: A, type: b}` with one key on each line.
fn entry_as_lines(lines: &mut Vec<String>) -> Result<(), String> {
    let first = lines.first().cloned().unwrap_or_default();
    let column = column_of(&first);
    let text = first.trim();
    if !text.starts_with('{') {
        return Ok(());
    }
    let long = "it is in braces on several lines. Write one key on each line without braces";
    let (entries, end) = flow_entries(text)
        .filter(|_| lines.len() == 1)
        .ok_or(long)?;
    let after = text.get(end.saturating_add(1)..).unwrap_or_default().trim();
    let mut own: Vec<String> = Vec::new();
    for entry in entries {
        let entry = text.get(entry).unwrap_or_default().trim();
        if !entry.is_empty() {
            own.push(" ".repeat(column) + entry);
        }
    }
    let first = own.first_mut().ok_or("it is empty")?;
    if !after.is_empty() {
        *first = format!("{first}  {after}");
    }
    *lines = own;
    Ok(())
}

/// Write `fields: {a: 1, b: 2}` with one field on each line. The error is for
/// braces that do not close on the line.
fn fields_as_lines(lines: &mut Vec<String>) -> Result<(), String> {
    let top = keys(lines, 0..lines.len());
    let Some(fields) = top.iter().find(|key| key.name == "fields") else {
        return Ok(());
    };
    let line = lines.get(fields.line).cloned().unwrap_or_default();
    let (key, value) = line.split_once(':').unwrap_or((&line, ""));
    if !value.trim_start().starts_with('{') {
        return Ok(());
    }
    let long = "its `fields: {…}` is on several lines. Write one field on each line without braces";
    let below = lines.get(fields.below()).unwrap_or_default();
    if !below.iter().all(|line| is_blank(line) || is_comment(line)) {
        return Err(long.into());
    }
    let (entries, end) = flow_entries(value).ok_or(long)?;
    let after = value.get(end.saturating_add(1)..).unwrap_or_default();
    let mut block = vec![format!("{key}:{}", after.trim_end())];
    let indent = " ".repeat(fields.column.saturating_add(2));
    for entry in entries {
        let entry = value.get(entry).unwrap_or_default().trim();
        if !entry.is_empty() {
            block.push(format!("{indent}{entry}"));
        }
    }
    if block.len() > 1 {
        lines.splice(fields.line..=fields.line, block);
    }
    Ok(())
}

/// The line with each `type:` in it that `names` knows set to the new name.
fn with_types(line: &str, names: &BTreeMap<String, String>) -> String {
    const KEY: &str = "type";
    let text = line.split(" #").next().unwrap_or(line);
    let mut out = String::new();
    let mut done = 0;
    for (at, _) in text.match_indices(KEY) {
        let before = text.get(..at).unwrap_or_default();
        let before = before.strip_suffix(['"', '\'']).unwrap_or(before);
        let is_key = before.is_empty() || before.ends_with([' ', '{', ',']);
        let after = text.get(at.saturating_add(KEY.len())..).unwrap_or_default();
        let after = after.strip_prefix(['"', '\'']).unwrap_or(after);
        let Some(value) = after.trim_start().strip_prefix(':').filter(|_| is_key) else {
            continue;
        };
        let value = value.trim_start();
        let word = value.strip_prefix(['"', '\'']).unwrap_or(value);
        let end = word.find([' ', ',', '}', '"', '\'']).unwrap_or(word.len());
        let word = word.get(..end).unwrap_or_default();
        let start = text.len().saturating_sub(value.len());
        let start = start.saturating_add(value.find(word).unwrap_or(0));
        if let Some(new) = names.get(word).filter(|_| start >= done) {
            out += line.get(done..start).unwrap_or_default();
            out += &yaml_quote_inline_scalar(new);
            done = start.saturating_add(word.len());
        }
    }
    out + line.get(done..).unwrap_or_default()
}

/// Give keys of one mapping their new names.
fn rename(
    lines: &mut [String],
    keys: &[Key],
    names: &BTreeMap<String, String>,
) -> Result<(), String> {
    for key in keys {
        let Some(new) = names.get(&key.name) else {
            continue;
        };
        if keys.iter().any(|key| key.name == *new) {
            return Err(format!(
                "it has `{}` and `{new}`, and both would be `{new}`. Keep one of them",
                key.name
            ));
        }
        let line = lines.get_mut(key.line).ok_or("its lines are not found")?;
        line.replace_range(key.column..key.colon, &yaml_quote_inline_scalar(new));
    }
    Ok(())
}

/// Carry out `plan` in the lines of one entry.
fn edit(lines: &mut Vec<String>, plan: &Plan) -> Result<(), String> {
    entry_as_lines(lines)?;
    let top = keys(lines, 0..lines.len());
    let kind = plan.kind.iter().cloned().collect();
    for (name, names) in [("type", &kind), ("links", &plan.links)] {
        for key in top.iter().filter(|key| key.name == name) {
            for line in lines.iter_mut().take(key.end).skip(key.line) {
                *line = with_types(line, names);
            }
        }
    }
    if plan.renames.is_empty() && plan.drops.is_empty() {
        return Ok(());
    }
    fields_as_lines(lines)?;
    let top = keys(lines, 0..lines.len());
    rename(lines, &top, &plan.renames)?;
    let Some(fields) = top.iter().find(|key| key.name == "fields") else {
        return Ok(());
    };
    let own = keys(lines, fields.below());
    rename(lines, &own, &plan.renames)?;

    let kept = own
        .iter()
        .filter(|k| plan.drops.get(&k.name) == Some(&true));
    let mut legacy: Vec<String> = Vec::new();
    for key in kept {
        legacy.extend(lines.get(key.heading..key.end).unwrap_or_default().to_vec());
    }
    let gone = own.iter().filter(|k| plan.drops.contains_key(&k.name));
    let gone: Vec<&Key> = gone.collect();
    let none_left = gone.len() == own.len() && legacy.is_empty();
    let column = own.first().map_or(0, |key| key.column);
    // A `legacy` that is no field of the new type is moved like the others.
    let old = own.iter().find(|key| key.name == "legacy");
    let old = old.filter(|key| !plan.drops.contains_key(&key.name));
    let mut at = old.or(own.last()).map_or(0, |key| key.end);
    let last = own.last().filter(|key| !plan.drops.contains_key(&key.name));
    let rest = lines.get(at..fields.end).unwrap_or_default();
    if let Some(last) = last.filter(|_| old.is_none() && rest.iter().any(|line| is_comment(line))) {
        // The comment at the end stays below the field that it follows.
        at = last.heading;
    }
    if !legacy.is_empty() {
        let mut inside = column.saturating_add(2);
        let mut head = Some(" ".repeat(column) + "legacy:");
        if let Some(old) = old {
            let first = keys(lines, old.below()).into_iter().next();
            let first =
                first.ok_or("its `fields.legacy` is not written with one field on each line")?;
            inside = first.column;
            head = None;
        }
        let moves = |line: &&mut String| !is_blank(line) && column_of(line) >= column;
        for line in legacy.iter_mut().filter(moves) {
            *line = " ".repeat(inside.saturating_sub(column)) + line;
        }
        legacy.splice(0..0, head);
    }
    for key in gone.iter().rev() {
        let start = key.heading;
        if start < at {
            at = at.saturating_sub(key.end.saturating_sub(start));
        }
        lines.drain(start..key.end);
    }
    lines.splice(at..at, legacy);
    if none_left && !gone.is_empty() {
        if let Some(line) = lines.get_mut(fields.line) {
            let colon = line.find(':').ok_or("its lines are not found")?;
            line.insert_str(colon.saturating_add(1), " {}");
        }
    }
    Ok(())
}

/// Stands for a `/` in a key.
const SLASH: &str = "\u{1}";

/// Each text of an entry and the keys and list numbers that lead to it, as
/// `/fields/priority`. A comment stands at the key below it, with a `#`, or at
/// the one above it, with `##`.
fn places(lines: &[String]) -> Vec<(String, String)> {
    /// An open key or list entry, by where it stands.
    struct Open {
        order: usize,
        path: String,
    }
    /// A `/` in a key is no step to another key.
    fn step(parent: &str, key: &str) -> String {
        let key = key.trim_end().trim_matches(['"', '\'']);
        format!("{parent}/{}", key.replace('/', SLASH))
    }
    /// The place of a comment that is about what stands above it.
    fn below(open: &[Open], comment: &str) -> (String, String) {
        let order = column_of(comment).saturating_mul(2).saturating_add(1);
        let owner = open.iter().rev().find(|last| last.order <= order);
        let owner = owner.map_or("/", |last| last.path.as_str());
        (format!("{owner}##"), comment.trim().to_string())
    }
    fn add(out: &mut Vec<(String, String)>, path: String, value: &str) {
        if value.starts_with(['{', '[']) {
            if let Some((entries, end)) = flow_entries(value) {
                let after = value.get(end.saturating_add(1)..).unwrap_or_default();
                out.push((path.clone(), after.trim().to_string()));
                for (n, entry) in entries.into_iter().enumerate() {
                    let entry = value.get(entry).unwrap_or_default().trim();
                    let n = n.saturating_add(1);
                    match key_and_value(entry).filter(|_| !entry.starts_with(['{', '['])) {
                        Some((key, value, _)) => add(out, step(&path, key), value),
                        None if entry.is_empty() => {}
                        None => add(out, format!("{path}/{n}"), entry),
                    }
                }
                return;
            }
        }
        out.push((path, value.to_string()));
    }

    let mut out: Vec<(String, String)> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    let mut comments: Vec<&String> = Vec::new();
    // The column that the lines of the last text are deeper than, and whether
    // a `#` in them is a letter.
    let mut text_of: Option<(usize, bool)> = None;
    let mut rest = lines.iter().filter(|line| !is_blank(line)).peekable();
    while let Some(line) = rest.next() {
        let mut column = column_of(line);
        let mut text = line.trim();
        let mut joined: String;
        if text_of.is_some_and(|(key, hash)| column > key && (hash || !text.starts_with('#'))) {
            if let Some((_, last)) = out.last_mut() {
                if last.starts_with(['|', '>']) && !last.contains('\n') {
                    // A `#` that is not as deep as the first line is a comment.
                    text_of = Some((column.saturating_sub(1), true));
                }
                last.push('\n');
                last.push_str(text);
            }
            continue;
        }
        if text.starts_with('#') {
            comments.push(line);
            continue;
        }
        let item = open.iter().rev().find(|last| last.order % 2 == 1);
        let item = item.map(|last| last.order / 2);
        let (mut own, mut goes_on) = (0, false);
        for (n, line) in comments.iter().enumerate() {
            goes_on = is_about_above(line, column, item, goes_on);
            if goes_on {
                own = n.saturating_add(1);
            }
        }
        out.extend(comments.drain(..own).map(|line| below(&open, line)));
        // Braces that close on a later line are one text.
        let value = text.trim_start_matches("- ");
        let value = key_and_value(value)
            .filter(|_| !value.starts_with(['{', '[']))
            .map_or(value, |(_, value, _)| value);
        if value.starts_with(['{', '[']) && !value.contains('#') && flow_entries(value).is_none() {
            let mut ahead = rest.clone();
            joined = text.to_string();
            let from = text.len().saturating_sub(value.len());
            while let Some(line) = ahead.next().filter(|line| !line.contains('#')) {
                joined.push(' ');
                joined.push_str(line.trim());
                if joined.get(from..).and_then(flow_entries).is_some() {
                    rest = ahead;
                    text = &joined;
                    break;
                }
            }
        }
        // The column of the last dash, when a text follows it at once.
        let mut dash = None;
        loop {
            let item = text == "-" || text.starts_with("- ");
            // The entries of a list may stand at the column of its key.
            let order = column.saturating_mul(2).saturating_add(usize::from(item));
            while open.last().is_some_and(|last| last.order >= order) {
                open.pop();
            }
            let parent = open.last().map_or("", |last| last.path.as_str());
            let mut above = column;
            let (path, value) = if item {
                dash = Some(column);
                let n = count.entry(parent.to_string()).or_default();
                *n = n.saturating_add(1);
                (format!("{parent}/{n}"), None)
            } else {
                match key_and_value(text).filter(|_| !text.starts_with(['{', '['])) {
                    Some((key, value, _)) => (step(parent, key), Some(value)),
                    None => {
                        above = dash.unwrap_or(column);
                        (parent.to_string(), Some(text))
                    }
                }
            };
            if !comments.is_empty() {
                let texts: Vec<&str> = comments.drain(..).map(|line| line.trim()).collect();
                out.push((format!("{path}#"), texts.join("\n")));
            }
            open.push(Open {
                order,
                path: path.clone(),
            });
            if let Some(value) = value {
                add(&mut out, path, value);
                // An anchor or a tag alone is no text, and nothing goes on
                // after braces that are closed.
                let words = value.split(" #").next().unwrap_or(value);
                let mut words = words.split_whitespace();
                let closed = value.starts_with(['{', '[']) && flow_entries(value).is_some();
                let has_text = !value.starts_with('#')
                    && !closed
                    && words.any(|word| !word.starts_with(['&', '!']));
                let letters = value.starts_with(['|', '>', '"', '\'', '&', '!']);
                text_of = has_text.then_some((above, letters));
                break;
            }
            text_of = None;
            let rest = text.get(1..).unwrap_or_default().trim_start();
            if rest.is_empty() {
                break;
            }
            column = column.saturating_add(text.len().saturating_sub(rest.len()));
            text = rest;
        }
    }
    out.extend(comments.iter().map(|line| below(&open, line)));
    // An entry in braces has no text of its own.
    out.retain(|(path, text)| !path.is_empty() || !text.is_empty());
    out
}

/// Whether there is a comment in a text of [`places`].
fn has_comment(text: &str) -> bool {
    let quote = text.chars().next().filter(|c| matches!(c, '"' | '\''));
    let rest = match quote {
        // The last quote closes it. In doubt it is a comment.
        Some(_) if text.contains(" #") || text.contains("\n#") => return true,
        Some(_) => return false,
        None if text.starts_with(['|', '>']) => text.lines().next().unwrap_or_default(),
        None => text,
    };
    rest.starts_with('#') || [" #", "\t#", "\n#"].iter().any(|mark| rest.contains(mark))
}

/// Whether `new` is `old` with `plan` carried out and nothing else. The error
/// names the first place that is not.
fn same_places(old: &[String], new: &[String], plan: &Plan) -> Result<(), String> {
    let known = |name: &str, names: &BTreeMap<String, String>| names.get(name).cloned();
    let mut want: Vec<(String, String)> = Vec::new();
    let mut to_legacy = false;
    let mut has_legacy = false;
    let mut behind_braces = None;
    for (path, mut text) in places(old) {
        if path.is_empty() {
            // `{id: A}  # why` becomes `id: A  # why`.
            behind_braces = Some(text);
            continue;
        }
        if let Some(comment) = behind_braces.take() {
            text = format!("{text}  {comment}").trim().to_string();
        }
        let own = path.trim_end_matches('#');
        let hash = path.get(own.len()..).unwrap_or_default();
        let parts = own.split('/').skip(1);
        let mut parts: Vec<String> = parts.map(|part| part.replace(SLASH, "/")).collect();
        let is_field = parts.len() > 1 && parts.first().is_some_and(|p| p == "fields");
        has_legacy |= own == "/fields/legacy" && !plan.drops.contains_key("legacy");
        let mut below_legacy = false;
        if let Some(name) = parts.get_mut(usize::from(is_field)) {
            if let Some(kept) = plan.drops.get(name.as_str()).filter(|_| is_field) {
                if !kept && (!hash.is_empty() || has_comment(&text)) {
                    return Err(format!(
                        "`{name}` is dropped, and it has a comment or a ` #` in its text. Take that \
                         away or put it somewhere else"
                    ));
                }
                if !kept {
                    continue;
                }
                to_legacy = true;
                below_legacy = true;
            } else if let Some(new) = known(name, &plan.renames) {
                *name = new;
            }
        }
        let is_type = hash.is_empty() && parts.last().is_some_and(|p| p == "type");
        let first = parts.first().map(String::as_str);
        let old_name = bare(&text).to_string();
        let new_name = match first {
            Some("type") if is_type && parts.len() == 1 => plan
                .kind
                .as_ref()
                .filter(|(from, _)| *from == old_name)
                .map(|(_, to)| to.clone()),
            Some("links") if is_type && parts.len() == 3 => known(&old_name, &plan.links),
            _ => None,
        };
        if let Some(new_name) = new_name {
            text = text.replacen(&old_name, &yaml_quote_inline_scalar(&new_name), 1);
        }
        if below_legacy {
            parts.insert(1, "legacy".into());
        }
        let parts: Vec<String> = parts.iter().map(|part| part.replace('/', SLASH)).collect();
        want.push((format!("/{}{hash}", parts.join("/")), text));
    }
    if to_legacy && !has_legacy {
        want.push(("/fields/legacy".into(), String::new()));
    }
    let mut have = places(new);
    want.sort();
    have.sort();
    if want == have {
        return Ok(());
    }
    let have_set: BTreeSet<_> = have.iter().collect();
    let want_set: BTreeSet<_> = want.iter().collect();
    let lost = want.iter().find(|place| !have_set.contains(place));
    let place = lost.or_else(|| have.iter().find(|place| !want_set.contains(place)));
    let place = place.map_or("a place", |(path, _)| path.trim_matches(['/', '#']));
    let place = match place.replace(SLASH, "/") {
        place if place.is_empty() => "id".to_string(),
        place => place,
    };
    Err(format!(
        "the text at `{place}` would not stay as it is. Write each value on the line of its key and \
         each comment right above its key, or change this artifact by hand"
    ))
}

/// The lines of each entry of `artifacts:`, without their indentation. This
/// goes by the column of the first dash alone. A comment that is not deeper
/// belongs to the entry below it.
fn lines_by_entry(text: &str) -> Vec<Vec<&str>> {
    let mut entries: Vec<Vec<&str>> = Vec::new();
    let mut above: Vec<&str> = Vec::new();
    let mut dash = None;
    let mut inside = false;
    for line in text.lines() {
        let (column, own) = (column_of(line), line.trim());
        if own.is_empty() {
            continue;
        }
        if !inside {
            inside = line.starts_with("artifacts:");
            continue;
        }
        let opens = own == "-" || own.starts_with("- ");
        if opens && column == *dash.get_or_insert(column) {
            above.push(own);
            entries.push(std::mem::take(&mut above));
        } else if own.starts_with('#') && dash.is_none_or(|dash| column <= dash) {
            above.push(own);
        } else if column == 0 {
            inside = false;
        } else if let Some(entry) = entries.last_mut() {
            entry.append(&mut above);
            entry.push(own);
        }
    }
    entries
}

/// Whether the entries of `new` are the ones of `old`, in this order and with
/// the same lines in each. `old` and `new` are the texts of whole files.
#[must_use]
pub fn same_lines(old: &[&str], new: &[&str]) -> bool {
    let all = |texts: &[&'_ str]| -> Vec<Vec<String>> {
        let entries = texts.iter().flat_map(|text| lines_by_entry(text));
        entries
            .map(|lines| lines.into_iter().map(String::from).collect())
            .collect()
    };
    let old = all(old);
    !old.is_empty() && old == all(new)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        let own = |(a, b): &(&str, &str)| (a.to_string(), b.to_string());
        pairs.iter().map(own).collect()
    }

    fn plan() -> Plan {
        Plan {
            kind: Some(("requirement".into(), "sw-req".into())),
            links: map(&[("satisfies", "derives-from")]),
            renames: map(&[("prio", "priority")]),
            drops: [("old".to_string(), true), ("gone".to_string(), false)].into(),
        }
    }

    /// Entry 0 of `text` migrated.
    fn migrate(text: &str, plan: &Plan) -> Result<String, String> {
        let mut entries = Entries::read(text).unwrap();
        entries.migrate(0, plan)?;
        Ok(entries.text())
    }

    const BEFORE: &str = "\
# head
artifacts:
  # about REQ-1
  - id: REQ-1   # the id
    type: requirement  # was agreed
    title: type: satisfies
    description: |
      type: requirement

      # no comment
      prio: 1
    links:
    # why
    - type: satisfies   # yes
      target: REQ-2
    - {type: 'satisfies', target: satisfies}
    fields:
      baseline: 1.10
      # how urgent
      prio: must  # agreed
      # from the old tool
      old: |2
          two

        lines
      gone: 1

      last: x
  # about REQ-2
  - id: REQ-2
    type: requirement
";

    // rivet: verifies REQ-443
    #[test]
    fn a_migration_changes_the_planned_words_and_keeps_every_line() {
        let after = BEFORE
            .replacen("type: requirement  # was", "type: sw-req  # was", 1)
            .replace("- type: satisfies ", "- type: derives-from ")
            .replace("{type: 'satisfies'", "{type: 'derives-from'")
            .replace("prio: must", "priority: must")
            .replace(
                "      # from the old tool\n      old: |2\n          two\n\n        lines\n      gone: 1\n\n      last: x\n",
                "\n      last: x\n      legacy:\n        # from the old tool\n        old: |2\n            two\n\n          lines\n",
            );
        // The title above is no YAML. For the lines that makes no difference.
        assert_eq!(migrate(BEFORE, &plan()).unwrap(), after);
    }

    // rivet: verifies REQ-443
    #[test]
    fn fields_in_braces_and_in_an_old_legacy_are_moved_too() {
        let text = |fields: &str| format!("artifacts:\n  - id: A\n    fields:{fields}\n");
        for (old, new) in [
            (
                " {old: 1.10, prio: [a, b], x: 'c, }'}  # why",
                "  # why\n      priority: [a, b]\n      x: 'c, }'\n      legacy:\n        old: 1.10",
            ),
            (
                "\n      legacy:\n         a: 1\n      x: 2\n      old: 3",
                "\n      legacy:\n         a: 1\n         old: 3\n      x: 2",
            ),
            (
                "\n      old: 3\n      legacy:\n        a: 1",
                "\n      legacy:\n        a: 1\n        old: 3",
            ),
            ("\n      gone: 3", " {}"),
            ("\n      old: 3", "\n      legacy:\n        old: 3"),
            // An item taken out of a list whose dashes stand at the key.
            (
                "\n      list:\n      - a\n      # - b\n      #   more\n      old: 1",
                "\n      list:\n      - a\n      # - b\n      #   more\n      legacy:\n        old: 1",
            ),
            (
                "\n      list:\n      - a\n      # - b\n      gone: 1",
                "\n      list:\n      - a\n      # - b",
            ),
            (
                "\n      old:\n      - a\n      # - b\n      list: []",
                "\n      list: []\n      legacy:\n        old:\n        - a\n        # - b",
            ),
            (
                "\n      old:\n        - a\n        # - b\n      x: 1",
                "\n      x: 1\n      legacy:\n        old:\n          - a\n          # - b",
            ),
            // A comment that goes on in the next line.
            (
                "\n      old: 1  # long\n              # more\n      x: 1",
                "\n      x: 1\n      legacy:\n        old: 1  # long\n                # more",
            ),
            // The comment below the last field stays there.
            (
                "\n      old: 1\n      # x\n      x: 1\n      # agreed\n    tags: []",
                "\n      legacy:\n        old: 1\n      # x\n      x: 1\n      # agreed\n    tags: []",
            ),
            // Brackets that close at the column of their key.
            (
                "\n      old: [\n        a\n      ]\n      x: {\n        b: 1\n      }",
                "\n      x: {\n        b: 1\n      }\n      legacy:\n        old: [\n          a\n        ]",
            ),
        ] {
            assert_eq!(migrate(&text(old), &plan()).unwrap(), text(new), "{old}");
        }
        for (old, why) in [
            // A field that is dropped takes no comment with it.
            ("\n      gone: 3  # c", "it has a comment"),
            ("\n      gone: 3\n      # below\n    links: []", "a comment"),
            ("\n      # c\n      gone: 3\n      x: 1", "it has a comment"),
            ("\n#     x: 1\n      gone: 3", "it has a comment"),
            ("\n      gone: '3'\n        # c\n      x: 1", "a comment"),
            ("\n      gone:\n        a: 1 # c\n      x: 1", "a comment"),
            (
                "\n      gone: [ # c\n        a: 1]\n      x: 1",
                "a comment",
            ),
            (
                "\n      gone: |\n          a\n        # c\n      x: 1",
                "a comment",
            ),
            ("\n      gone:\n      - a # c: d\n      x: 1", "a comment"),
            ("\n      gone: &a 'x'\n        # c\n      x: 1", "a comment"),
            ("\n      gone: | # c\n        a\n      x: 1", "a comment"),
            (" {old: 1,\n      x: 2}", "on several lines"),
            ("\n      old: 1\n      legacy: {a: 1}", "`fields.legacy`"),
            (
                "\n      prio: 1\n      priority: 2",
                "it has `prio` and `priority`",
            ),
        ] {
            let said = migrate(&text(old), &plan()).unwrap_err();
            assert!(said.contains(why), "{old}: {said}");
        }
    }

    // rivet: verifies REQ-443
    #[test]
    fn everyday_ways_to_write_an_entry_are_migrated() {
        let text = |own: &str| format!("artifacts:\n  - id: A\n{own}\n");
        for (old, new) in [
            (
                "    links: [{type: satisfies, target: B}, {type: x, target: satisfies}]  # c",
                "    links: [{type: derives-from, target: B}, {type: x, target: satisfies}]  # c",
            ),
            (
                "    links: [\n      {type: satisfies, target: B},\n      {type: satisfies,\n       target: C}\n    ]\n    x: 1",
                "    links: [\n      {type: derives-from, target: B},\n      {type: derives-from,\n       target: C}\n    ]\n    x: 1",
            ),
            (
                "    type: requirement\n      # deeper\n    x: 1",
                "    type: sw-req\n      # deeper\n    x: 1",
            ),
            (
                "    fields:\n      # group\n\n      # own\n      old: 1\n\n      x: 2",
                "    fields:\n\n      x: 2\n      legacy:\n        # group\n\n        # own\n        old: 1",
            ),
        ] {
            assert_eq!(migrate(&text(old), &plan()).unwrap(), text(new), "{old}");
        }
        // A script in a list, with a comment of its own.
        let steps =
            "steps:\n        - |\n          run: x\n          # no comment\n        - b # c";
        let deeper = steps.replace("\n", "\n  ");
        let mut odd = plan();
        odd.drops.insert("steps".into(), true);
        let old = format!("    fields:\n      {steps}\n      x: 1");
        let new = format!("    fields:\n      x: 1\n      legacy:\n        {deeper}");
        assert_eq!(migrate(&text(&old), &odd).unwrap(), text(&new));

        // One key on each line, where one line was not enough.
        let old = "artifacts:\n  - {id: A, type: requirement, links: [{type: satisfies, target: B}], fields: {old: 1.10}}  # c\n  - id: B\n";
        let new = "artifacts:\n  - id: A  # c\n    type: sw-req\n    links: [{type: derives-from, target: B}]\n    fields:\n      legacy:\n        old: 1.10\n  - id: B\n";
        assert_eq!(migrate(old, &plan()).unwrap(), new);

        let odd = Plan {
            drops: ["http://x", "a/b", "a: b"]
                .map(|k| (k.to_string(), true))
                .into(),
            renames: map(&[("c: d", "e")]),
            ..Plan::default()
        };
        let old =
            "    fields:\n      http://x: 1\n      a/b: 2\n      \"a: b\": 3\n      \"c: d\": 4";
        let new = "    fields:\n      e: 4\n      legacy:\n        http://x: 1\n        a/b: 2\n        \"a: b\": 3";
        assert_eq!(migrate(&text(old), &odd).unwrap(), text(new));

        // `legacy` is no field of the new type either.
        let mut again = plan();
        again.drops.insert("legacy".into(), true);
        for old in ["legacy:\n        a: 1", "legacy: {a: 1}"] {
            let deeper = old.replace("\n", "\n  ");
            let old = text(&format!("    fields:\n      old: 3\n      {old}"));
            let new = format!("    fields:\n      legacy:\n        old: 3\n        {deeper}");
            assert_eq!(migrate(&old, &again).unwrap(), text(&new));
        }
        let old =
            "\u{feff}artifacts:\n  - id: A\n    fields:\n      x: 1\n#      y: 2\n      old: 3\n";
        let new = "\u{feff}artifacts:\n  - id: A\n    fields:\n      x: 1\n      legacy:\n#      y: 2\n        old: 3\n";
        assert_eq!(migrate(old, &plan()).unwrap(), new);

        // The heading of a group stays when one field of it goes for good.
        let said = migrate(
            &text("    fields:\n      # group\n\n      gone: 1\n      x: 2"),
            &plan(),
        );
        assert!(said.is_err(), "{said:?}");
    }

    // rivet: verifies REQ-443
    #[test]
    fn the_second_reading_looks_into_brackets() {
        let lines = |text: &str| -> Vec<String> { text.lines().map(String::from).collect() };
        let script = lines("x:\n  - |\n    a\n    # b\ny: 1");
        let moved = lines("x:\n  - |\n    a\n# b\ny: 1");
        assert!(same_places(&script, &moved, &Plan::default()).is_err());
        let old = lines("links: [{type: a, target: B}, {type: a, target: C}]\nx: [1, [2, 3]]");
        for new in [
            "links: [{type: a, target: C}, {type: a, target: B}]\nx: [1, [2, 3]]",
            "links: [{type: a, target: B}]\nx: [1, [2, 3]]",
            "links: [{type: a, target: B}, {type: a, target: C}]\nx: [1, [3, 2]]",
            "links: [{type: a, target: B}, {type: a, target: C}]\nx: [[2, 3], 1]",
        ] {
            assert!(
                same_places(&old, &lines(new), &Plan::default()).is_err(),
                "{new}"
            );
        }
    }

    // rivet: verifies REQ-443
    #[test]
    fn a_comment_at_any_place_is_kept_or_the_entry_is_refused() {
        // Below the key at column 6; `$` is the place of an end comment.
        let values = [
            " 1.10$",
            " 'a # b'$",
            " &a x$",
            " [a, b]$",
            " {k: v}$",
            "\n      - a$\n      - b",
            "\n        - a: 1$\n          b: 2",
            "\n        k: v$",
            " |\n        text\n        # text",
            "\n        x$",
        ];
        let columns = [0, 4, 6, 8, 10];
        let names = ["base", "prio", "old", "gone"];
        let (mut migrated, mut refused) = (0, Vec::new());
        for value in values {
            for name in names {
                for first in [true, false] {
                    for end in ["", " # end"] {
                        for own in columns.map(Some).into_iter().chain([None]) {
                            let mut fields = format!("      {name}:{}\n", value.replace('$', end));
                            if let Some(column) = own {
                                fields += &format!("{}# own\n", " ".repeat(column));
                            }
                            let rest = names.iter().filter(|other| **other != name);
                            let rest: String = rest.map(|o| format!("      {o}: 1\n")).collect();
                            let fields = if first {
                                fields + &rest
                            } else {
                                rest + &fields
                            };
                            let text = format!(
                                "artifacts:\n  - id: REQ-1\n    type: requirement\n    fields:\n{fields}  - id: REQ-2\n"
                            );
                            match migrate(&text, &plan()) {
                                Err(_) => refused.push((name, text)),
                                Ok(new) => {
                                    migrated += 1;
                                    let all = |text: &str| {
                                        ["# end", "# own", "# text", "# b"]
                                            .map(|c| text.matches(c).count())
                                    };
                                    // The text of the dropped field goes, with each `#` in it.
                                    let mut old = all(&text);
                                    if name == "gone" {
                                        old[2] = 0;
                                        old[3] = 0;
                                        if value.contains('|') && own >= Some(8) {
                                            old[1] = 0;
                                        }
                                    }
                                    assert_eq!(all(&new), old, "{text}->\n{new}");
                                }
                            }
                        }
                    }
                }
            }
        }
        // 10 values, 4 fields, 2 places, 2 ends and 6 columns: 960. The 20 are
        // one layout, for each value and end: the last field goes to `legacy`,
        // and a comment at the column of its key follows. The others are the
        // dropped field: 108 with an end comment, 36 with a deeper one below,
        // 11 with one at its column at the end, and 7 for the ` #` in quotes.
        let other = refused.iter().filter(|(name, _)| *name != "gone").count();
        assert_eq!((migrated, refused.len(), other), (778, 182, 20));
    }

    // rivet: verifies REQ-443
    #[test]
    fn the_second_reading_sees_a_lost_a_changed_and_a_misplaced_text() {
        let old = Entries::read(BEFORE).unwrap().get(0).unwrap();
        let mut new = old.clone();
        edit(&mut new, &plan()).unwrap();
        same_places(&old, &new, &plan()).unwrap();
        // Nothing planned: only the same lines will do.
        same_places(&old, &old, &Plan::default()).unwrap();
        assert!(same_places(&old, &old, &plan()).is_err());
        let text = new.join("\n");
        for (from, to, place) in [
            // A word less, at the end of a text, too.
            ("baseline: 1.10", "baseline: 1.1", "fields/baseline"),
            ("prio: 1\n", "prio:\n", "description"),
            ("    # why\n", "", "links/1"),
            ("target: REQ-2", "target: REQ-3", "links/1/target"),
            // The same words at another place.
            (
                "baseline: 1.10\n      # how urgent\n      priority: must  # agreed",
                "baseline: must  # agreed\n      # how urgent\n      priority: 1.10",
                "fields/baseline",
            ),
            (
                "# how urgent\n      priority",
                "priority",
                "fields/priority",
            ),
            (
                "      last: x\n      legacy:\n",
                "      legacy:\n        last: x\n",
                "fields/last",
            ),
            // A word that was not to be changed.
            (
                "target: satisfies",
                "target: derives-from",
                "links/2/target",
            ),
            (
                "      type: requirement",
                "      type: sw-req",
                "description",
            ),
        ] {
            assert_eq!(text.matches(from).count(), 1, "{from}\n{text}");
            let bad: Vec<String> = text.replace(from, to).lines().map(String::from).collect();
            let said = same_places(&old, &bad, &plan()).unwrap_err();
            assert!(said.contains(&format!("`{place}`")), "{from}: {said}");
        }
    }

    // rivet: verifies REQ-443
    #[test]
    fn moved_entries_are_compared_line_by_line_and_in_order() {
        let file = |entries: &str| format!("artifacts:\n{entries}");
        let (a, b) = (
            "  # one\n  - id: A\n    x: |\n      - id: T\n    y: 1.10\n",
            "  - id: B\n    x: 2\n",
        );
        let both = file(&format!("{a}\n{b}"));
        let deeper = |text: &str| text.replace("\n  ", "\n      ");
        assert!(same_lines(&[&both], &[&file(a), &deeper(&file(b))]));
        assert!(same_lines(&[&file(a), &file(b)], &[&both]));
        for new in [
            vec![file(a)],
            vec![file(b), file(a)],
            vec![file(a), file(b), file(b)],
            vec![file(&a.replace("1.10", "1.1")), file(b)],
            vec![file(&a.replace("  # one\n", "")), file(b)],
            // The line `y` in the entry of the other.
            vec![
                file(&a.replace("    y: 1.10\n", "")),
                file(&format!("{b}    y: 1.10\n")),
            ],
            vec![],
        ] {
            let new: Vec<&str> = new.iter().map(String::as_str).collect();
            assert!(!same_lines(&[&both], &new), "{new:?}");
        }
        // Where no entry is found, nothing was shown to be the same.
        assert!(!same_lines(&["a: 1\n"], &["a: 1\n"]));
    }

    // rivet: verifies REQ-443
    #[test]
    fn an_artifact_goes_back_to_its_old_lines_and_the_others_stay() {
        let old = "artifacts:\n  - id: A\n    x: 1 # old\n  # b\n  - id: \"B\"\n    x: 1.10\n    y: 2\n  - id: C\n";
        let now = "artifacts:\n  - id: A\n    x: 9\n  # b, new\n  - id: B\n    x: <<<<<<< a\n      ...\n      >>>>>>>\n  - id: C\n    z: 3";
        let mut entries = Entries::read(now).unwrap();
        entries
            .take_over("B", &Entries::read(old).unwrap())
            .unwrap();
        assert_eq!(
            entries.text(),
            "artifacts:\n  - id: A\n    x: 9\n  # b, new\n  - id: \"B\"\n    x: 1.10\n    y: 2\n  - id: C\n    z: 3"
        );
        let old = Entries::read("artifacts:\n  - id: C\n    z: 1\n  - id: C\n").unwrap();
        for (id, why) in [("B", "no entry"), ("C", "more than once")] {
            let said = entries.take_over(id, &old).unwrap_err();
            assert!(said.contains(why), "{said}");
        }
        let moved = Entries::read("artifacts:\n- id: A\n").unwrap();
        let said = entries.take_over("A", &moved).unwrap_err();
        assert!(said.contains("another column"), "{said}");
    }
}
