//! rivet's own YAML deserializer (REQ-346 S3).
//!
//! The input is parsed by rivet's lossless CST ([`crate::cst`]) into a small
//! owned tree of [`Node`]s, and a `serde::Deserializer` runs over that tree.
//! Scalar typing follows serde_yaml 0.9.34 (ported from its `de.rs`): a plain
//! scalar is typed by the YAML 1.2 core schema when the target accepts any
//! type, and read as its text when the target asks for a string, so
//! `title: 2024` still deserializes into a `String`. Errors carry
//! serde_yaml's path and position (`links[0]: … at line 7 column 9`).
//!
//! Anchors and aliases are expanded: an alias stands for the node its
//! anchor named, with a cap on the expanded total (a "billion laughs" document
//! fails instead of exhausting memory). Tags are refused, and a second
//! document is an error, as the CST reports it.

use std::fmt;
use std::rc::Rc;

use serde::de::{self, DeserializeSeed, Expected, IntoDeserializer, Unexpected, Visitor};

use crate::cst::{self, SyntaxKind, SyntaxNode};
use crate::cst_text;
use crate::error::{self, ErrorImpl, Pos};
use crate::scalar::{
    core_int_form, digits_but_not_number, parse_bool, parse_f64, parse_negative_int, parse_null,
    parse_signed_int, parse_unsigned_int, visit_int,
};
use crate::{Error, Result};

/// serde_yaml's nesting limit.
const RECURSION_LIMIT: usize = 128;

/// Most nodes alias expansion may copy, in total, for one document.
const ALIAS_EXPANSION_LIMIT: usize = 1_000_000;

/// Most bytes of text alias expansion may copy, in total, for one document.
const ALIAS_TEXT_LIMIT: usize = 16_000_000;

// ── Node tree ────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub(crate) struct Node {
    /// Shared: an anchor and its aliases hold one node, however deep anchors
    /// nest, so a document costs no more memory than its own text.
    kind: Rc<Kind>,
    /// Byte offset of the node's start in the input.
    offset: usize,
}

#[derive(Debug, Clone)]
enum Kind {
    /// `plain` is false for quoted and block scalars, which are always text.
    Scalar {
        text: String,
        plain: bool,
    },
    Seq(Vec<Node>),
    Map(Vec<(Node, Node)>),
}

/// Byte offset → 1-based line and column.
struct Lines {
    starts: Vec<usize>,
}

impl Lines {
    fn new(src: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(src.match_indices('\n').map(|(i, _)| i.saturating_add(1)));
        Lines { starts }
    }

    fn pos(&self, offset: usize, path: &Path<'_>) -> Pos {
        let line = match self.starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let start = self.starts.get(line).copied().unwrap_or(0);
        Pos {
            path: path.to_string(),
            line: line.saturating_add(1),
            column: offset.saturating_sub(start).saturating_add(1),
        }
    }
}

fn syntax_error(lines: &Lines, msg: impl Into<String>, offset: usize) -> Error {
    error::new(ErrorImpl::Syntax(
        msg.into(),
        lines.pos(offset, &Path::Root),
    ))
}

fn offset_of(node: &SyntaxNode) -> usize {
    usize::from(node.text_range().start())
}

/// Parse `src` into a node tree. `None` is an empty document.
fn build(src: &str, lines: &Lines) -> Result<Option<Node>> {
    let (green, errors) = cst::parse(src);
    if let Some(first) = errors.first() {
        return Err(syntax_error(lines, first.message.clone(), first.offset));
    }
    let root = SyntaxNode::new_root(green);
    let builder = Builder {
        lines,
        anchors: std::cell::RefCell::new(std::collections::HashMap::new()),
        anchors_seen: std::cell::Cell::new(0),
        expanded: std::cell::Cell::new(0),
        expanded_text: std::cell::Cell::new(0),
    };
    let node = builder.content(&root, 0)?;
    // An empty document (nothing but trivia and markers) is not a null value.
    let has_content = root.descendants_with_tokens().any(|el| {
        matches!(
            el.kind(),
            SyntaxKind::PlainScalar
                | SyntaxKind::SingleQuotedScalar
                | SyntaxKind::DoubleQuotedScalar
                | SyntaxKind::BlockScalar
                | SyntaxKind::Mapping
                | SyntaxKind::Sequence
                | SyntaxKind::FlowSequence
        )
    });
    Ok(has_content.then_some(node))
}

/// An anchor's place in the document and, once built, its node and height.
type AnchorSlot = (usize, Option<(Node, usize)>);

struct Builder<'a> {
    lines: &'a Lines,
    /// The last anchor of each name so far: its place among all anchors, and
    /// its node with that node's height (the collections on its deepest path
    /// once expanded). No node yet while the builder is inside it.
    anchors: std::cell::RefCell<std::collections::HashMap<String, AnchorSlot>>,
    anchors_seen: std::cell::Cell<usize>,
    /// Nodes copied by alias expansion so far.
    expanded: std::cell::Cell<usize>,
    /// Bytes of scalar text copied by alias expansion so far.
    expanded_text: std::cell::Cell<usize>,
}

impl Node {
    fn size(&self) -> usize {
        match &*self.kind {
            Kind::Scalar { .. } => 1,
            Kind::Seq(items) => items.iter().map(Node::size).fold(1, usize::saturating_add),
            Kind::Map(entries) => entries
                .iter()
                .map(|(k, v)| k.size().saturating_add(v.size()))
                .fold(1, usize::saturating_add),
        }
    }

    /// Bytes of scalar text in this node.
    fn text_len(&self) -> usize {
        match &*self.kind {
            Kind::Scalar { text, .. } => text.len(),
            Kind::Seq(items) => items
                .iter()
                .map(Node::text_len)
                .fold(0, usize::saturating_add),
            Kind::Map(entries) => entries
                .iter()
                .map(|(k, v)| k.text_len().saturating_add(v.text_len()))
                .fold(0, usize::saturating_add),
        }
    }

    /// Collections on the deepest path: 0 for a scalar. Every node the
    /// builder makes is bounded by `RECURSION_LIMIT`, so this recursion is.
    fn height(&self) -> usize {
        let below = match &*self.kind {
            Kind::Scalar { .. } => return 0,
            Kind::Seq(items) => items.iter().map(Node::height).max(),
            Kind::Map(entries) => entries
                .iter()
                .map(|(k, v)| k.height().max(v.height()))
                .max(),
        };
        below.unwrap_or(0).saturating_add(1)
    }
}

#[allow(
    clippy::wildcard_enum_match_arm,
    reason = "each match takes the CST kinds that carry content and skips the \
              rest (trivia, punctuation); a new content kind needs a deliberate arm \
              wherever it appears, which the CST's own tests exercise"
)]
impl Builder<'_> {
    /// The value held by `container`: a `Root`, `Value`, `Key` or
    /// `SequenceItem` node.
    fn content(&self, container: &SyntaxNode, depth: usize) -> Result<Node> {
        // In front of the node; past its first token, `&x` is text.
        let anchor = container
            .children_with_tokens()
            .find(|el| {
                !matches!(
                    el.kind(),
                    SyntaxKind::Whitespace
                        | SyntaxKind::Newline
                        | SyntaxKind::Comment
                        | SyntaxKind::Dash
                        | SyntaxKind::DirectiveMarker
                )
            })
            .and_then(|el| el.into_token())
            .filter(|t| t.kind() == SyntaxKind::Anchor);
        let place = anchor.as_ref().map(|a| self.open_anchor(a.text()));
        let node = self.content_unanchored(container, depth)?;
        if let (Some(anchor), Some(place)) = (anchor, place) {
            self.define(anchor.text(), place, &node);
        }
        Ok(node)
    }

    /// At an anchor, before its node is built. Returns its place.
    fn open_anchor(&self, anchor_text: &str) -> usize {
        let place = self.anchors_seen.get();
        self.anchors_seen.set(place.saturating_add(1));
        let name = anchor_text
            .strip_prefix('&')
            .unwrap_or(anchor_text)
            .to_string();
        self.anchors.borrow_mut().insert(name, (place, None));
        place
    }

    /// Records the node of the anchor at `place`, unless a node inside it
    /// took the name since: an alias means the last anchor before it.
    fn define(&self, anchor_text: &str, place: usize, node: &Node) {
        let name = anchor_text.strip_prefix('&').unwrap_or(anchor_text);
        if let Some((last, slot)) = self.anchors.borrow_mut().get_mut(name) {
            if *last == place {
                *slot = Some((node.clone(), node.height()));
            }
        }
    }

    /// The node an alias (`*name`) stands for, copied. `depth` counts the
    /// collections around the alias: the copy may not take the tree past
    /// `RECURSION_LIMIT`, or chained anchors that are each shallow would
    /// build a tree deep enough to overflow the stack (#1392).
    fn alias(&self, alias_text: &str, offset: usize, depth: usize) -> Result<Node> {
        let name = alias_text.strip_prefix('*').unwrap_or(alias_text);
        let anchors = self.anchors.borrow();
        let Some((_, slot)) = anchors.get(name) else {
            return Err(syntax_error(
                self.lines,
                format!("unknown anchor `{name}`"),
                offset,
            ));
        };
        let Some((node, height)) = slot else {
            return Err(syntax_error(
                self.lines,
                format!("alias `{name}` is inside the node it names, which would never end"),
                offset,
            ));
        };
        if depth.saturating_add(*height) > RECURSION_LIMIT {
            return Err(syntax_error(
                self.lines,
                format!(
                    "nesting depth limit exceeded: alias `{name}` expands past {RECURSION_LIMIT} nested collections"
                ),
                offset,
            ));
        }
        let node = node.clone();
        drop(anchors);
        let total = self.expanded.get().saturating_add(node.size());
        let text = self.expanded_text.get().saturating_add(node.text_len());
        if text > ALIAS_TEXT_LIMIT {
            return Err(syntax_error(
                self.lines,
                format!(
                    "repetition limit exceeded: the aliases up to `*{name}` repeat more than \
                     {ALIAS_TEXT_LIMIT} bytes of text in this document (rivet-yaml README, \
                     anchors and aliases): use fewer aliases, shorten the text they repeat, \
                     or split the file"
                ),
                offset,
            ));
        }
        if total > ALIAS_EXPANSION_LIMIT {
            return Err(syntax_error(
                self.lines,
                "repetition limit exceeded",
                offset,
            ));
        }
        self.expanded.set(total);
        self.expanded_text.set(text);
        Ok(Node { offset, ..node })
    }

    fn content_unanchored(&self, container: &SyntaxNode, depth: usize) -> Result<Node> {
        if depth > RECURSION_LIMIT {
            return Err(error::new(ErrorImpl::RecursionLimitExceeded));
        }
        for child in container.children() {
            match child.kind() {
                SyntaxKind::Mapping => return self.mapping(&child, depth.saturating_add(1)),
                SyntaxKind::Sequence => {
                    return self.block_sequence(&child, depth.saturating_add(1));
                }
                SyntaxKind::FlowSequence => {
                    return self.flow_sequence(&child, depth.saturating_add(1));
                }
                SyntaxKind::BlockScalar => {
                    let text = cst_text::block_scalar_text(container).unwrap_or_default();
                    return Ok(Node {
                        kind: Rc::new(Kind::Scalar { text, plain: false }),
                        offset: offset_of(&child),
                    });
                }
                SyntaxKind::Error => {
                    return Err(syntax_error(self.lines, "invalid YAML", offset_of(&child)));
                }
                _ => {}
            }
        }
        for token in container
            .children_with_tokens()
            .filter_map(|el| el.into_token())
        {
            let offset = usize::from(token.text_range().start());
            match token.kind() {
                SyntaxKind::SingleQuotedScalar | SyntaxKind::DoubleQuotedScalar => {
                    return Ok(Node {
                        kind: Rc::new(Kind::Scalar {
                            text: cst_text::unquote_scalar(token.kind(), token.text()),
                            plain: false,
                        }),
                        offset,
                    });
                }
                SyntaxKind::Alias => return self.alias(token.text(), offset, depth),
                SyntaxKind::PlainScalar => {
                    let text = cst_text::scalar_text(container)
                        .unwrap_or_else(|| token.text().to_string());
                    self.refuse_unsupported(&text, offset)?;
                    self.refuse_mapping_value(container, offset)?;
                    return Ok(Node {
                        kind: Rc::new(Kind::Scalar { text, plain: true }),
                        offset,
                    });
                }
                _ => {}
            }
        }
        // Nothing here: an empty value, which YAML reads as null.
        Ok(Node {
            kind: Rc::new(Kind::Scalar {
                text: String::new(),
                plain: true,
            }),
            offset: usize::from(container.text_range().end()),
        })
    }

    /// Tags (`!t`) are not supported. The CST lexes them as plain text, so
    /// they are caught here rather than read as strings that start with `!`.
    fn refuse_unsupported(&self, text: &str, offset: usize) -> Result<()> {
        // A value that starts with a quote is a quoted scalar in YAML; the
        // lexer hands back an unclosed one as plain text (it must, inside
        // block scalar bodies), so here it is an error, not a string that
        // happens to start with a quote.
        if text.starts_with(['\'', '"']) {
            return Err(syntax_error(
                self.lines,
                "found unterminated quoted scalar",
                offset,
            ));
        }
        if text.starts_with('!') {
            return Err(syntax_error(
                self.lines,
                "YAML tags are not supported; write the value out in full",
                offset,
            ));
        }
        // A `#` with no space before it is not a comment, and as an indicator
        // it starts no plain scalar (`[a,#c`). `%` starts a directive.
        if text.starts_with('#') {
            return Err(syntax_error(
                self.lines,
                "'#' cannot start a plain scalar, and a comment needs a space before it",
                offset,
            ));
        }
        if text.starts_with('%') {
            return Err(syntax_error(
                self.lines,
                "'%' starts a directive, which is not supported, and cannot start a plain \
                 scalar; quote the value",
                offset,
            ));
        }
        // Two files joined: the second one's mark would become part of a key.
        if text.starts_with('\u{feff}') {
            return Err(syntax_error(
                self.lines,
                "a byte order mark may only start the document (YAML 1.2 §5.2)",
                offset,
            ));
        }
        // `*` and `&` with no name after them: `glob: *` is a common slip.
        if let Some(c) = text.chars().next().filter(|c| matches!(c, '*' | '&')) {
            return Err(syntax_error(
                self.lines,
                format!(
                    "'{c}' starts an alias or anchor, needs a name after it, and cannot start \
                     a plain scalar; quote the value"
                ),
                offset,
            ));
        }
        // `@` and `` ` `` are reserved indicators (YAML 1.2 §5.3, c-reserved):
        // no plain scalar may start with one, so `[@x]` is an error, not the
        // text `@x` (#1258). Quote such a value. Inside a scalar (`x@y`) they
        // are ordinary characters.
        if let Some(c) = text.chars().next().filter(|c| matches!(c, '@' | '`')) {
            return Err(syntax_error(
                self.lines,
                format!(
                    "'{c}' is a reserved indicator and cannot start a plain scalar; \
                     quote the value"
                ),
                offset,
            ));
        }
        // `?` followed by white space is the explicit-key indicator (YAML 1.2
        // §6.9.2 c-mapping-key), never text. Explicit keys are refused in
        // block context; in a flow collection `{? a}` used to read as the key
        // `"? a"` (#1254). `?x` is ordinary text.
        if text
            .strip_prefix('?')
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(cst_text::BLANKS))
        {
            return Err(syntax_error(
                self.lines,
                "explicit keys (`? key`) are not supported; write `key: value`",
                offset,
            ));
        }
        Ok(())
    }

    /// A plain scalar in block context may not contain `: ` (YAML 1.2
    /// `ns-plain-char`): `title: a: b` is an error in YAML, in serde_yaml and
    /// in PyYAML. The CST accepts it so the edit path can still work on such a
    /// file, but reading it as the string `a: b` would accept YAML that every
    /// other tool rejects, so this reports it where serde_yaml did.
    fn refuse_mapping_value(&self, container: &SyntaxNode, offset: usize) -> Result<()> {
        // The scalar's own tokens, from its first one to a comment (where
        // `scalar_text` stops too): a `:` in a trailing comment is fine.
        for token in container
            .children_with_tokens()
            .filter_map(|el| el.into_token())
        {
            let start = usize::from(token.text_range().start());
            if start < offset {
                continue;
            }
            if token.kind() == SyntaxKind::Comment {
                break;
            }
            if token.kind() == SyntaxKind::Colon {
                return Err(syntax_error(
                    self.lines,
                    "mapping values are not allowed in this context",
                    start,
                ));
            }
            let text = token.text();
            let colon = text.match_indices(':').map(|(i, _)| i).find(|&i| {
                matches!(
                    text.as_bytes().get(i.saturating_add(1)),
                    None | Some(b' ' | b'\t' | b'\n' | b'\r')
                )
            });
            if let Some(i) = colon {
                return Err(syntax_error(
                    self.lines,
                    "mapping values are not allowed in this context",
                    start.saturating_add(i),
                ));
            }
        }
        Ok(())
    }

    fn mapping(&self, map: &SyntaxNode, depth: usize) -> Result<Node> {
        let mut entries = Vec::new();
        for entry in map
            .children()
            .filter(|c| c.kind() == SyntaxKind::MappingEntry)
        {
            let Some(key) = entry.children().find(|c| c.kind() == SyntaxKind::Key) else {
                continue;
            };
            let key = self.content(&key, depth)?;
            let value = match entry.children().find(|c| c.kind() == SyntaxKind::Value) {
                Some(v) => self.content(&v, depth)?,
                None => Node {
                    kind: Rc::new(Kind::Scalar {
                        text: String::new(),
                        plain: true,
                    }),
                    offset: usize::from(entry.text_range().end()),
                },
            };
            entries.push((key, value));
        }
        Ok(Node {
            kind: Rc::new(Kind::Map(entries)),
            offset: offset_of(map),
        })
    }

    fn block_sequence(&self, seq: &SyntaxNode, depth: usize) -> Result<Node> {
        let mut items = Vec::new();
        for item in seq
            .children()
            .filter(|c| c.kind() == SyntaxKind::SequenceItem)
        {
            items.push(self.content(&item, depth)?);
        }
        Ok(Node {
            kind: Rc::new(Kind::Seq(items)),
            offset: offset_of(seq),
        })
    }

    /// `[a, b c, 'd, e', {k: v}, [x]]`: items are separated by commas. A
    /// plain item can span several tokens (`b c`), so tokens are gathered up to
    /// the next comma rather than read one per item.
    fn flow_sequence(&self, seq: &SyntaxNode, depth: usize) -> Result<Node> {
        let mut items = Vec::new();
        let mut plain = String::new();
        let mut plain_at = None;
        // Line breaks since the last plain text of the current item. A plain
        // scalar folds across lines (YAML 1.2 §6.5): one break is a space,
        // each further blank line a `\n`. Every break and indent used to add
        // its own space, so `[a\n  b]` read as "a  b" (#1252).
        let mut breaks = 0usize;
        // An anchor names the item that follows it: (anchor text, that item's
        // index once pushed, the anchor's place).
        let mut pending_anchor: Option<(String, usize, usize)> = None;
        let flush = |plain: &mut String, plain_at: &mut Option<usize>, items: &mut Vec<Node>| {
            if let Some(offset) = plain_at.take() {
                let text = plain.trim_matches(cst_text::BLANKS).to_string();
                plain.clear();
                self.refuse_unsupported(&text, offset)?;
                items.push(Node {
                    kind: Rc::new(Kind::Scalar { text, plain: true }),
                    offset,
                });
            }
            Ok::<(), Error>(())
        };
        for el in seq.children_with_tokens() {
            if let Some((anchor, index, place)) = &pending_anchor {
                if let Some(item) = items.get(*index) {
                    self.define(anchor, *place, item);
                    pending_anchor = None;
                }
            }
            match el {
                rowan::NodeOrToken::Token(t) => match t.kind() {
                    SyntaxKind::PlainScalar => {
                        if plain_at.is_some() {
                            if breaks == 1 {
                                plain.push(' ');
                            } else {
                                plain.extend(std::iter::repeat_n('\n', breaks.saturating_sub(1)));
                            }
                        }
                        breaks = 0;
                        plain_at.get_or_insert(usize::from(t.text_range().start()));
                        plain.push_str(t.text());
                    }
                    // Counted before an item too; its first text resets it.
                    SyntaxKind::Newline => breaks = breaks.saturating_add(1),
                    SyntaxKind::SingleQuotedScalar | SyntaxKind::DoubleQuotedScalar => {
                        flush(&mut plain, &mut plain_at, &mut items)?;
                        items.push(Node {
                            kind: Rc::new(Kind::Scalar {
                                text: cst_text::unquote_scalar(t.kind(), t.text()),
                                plain: false,
                            }),
                            offset: usize::from(t.text_range().start()),
                        });
                    }
                    SyntaxKind::Comma | SyntaxKind::RBracket => {
                        flush(&mut plain, &mut plain_at, &mut items)?;
                    }
                    SyntaxKind::Anchor => {
                        flush(&mut plain, &mut plain_at, &mut items)?;
                        let place = self.open_anchor(t.text());
                        pending_anchor = Some((t.text().to_string(), items.len(), place));
                        continue;
                    }
                    SyntaxKind::Alias => {
                        flush(&mut plain, &mut plain_at, &mut items)?;
                        items.push(self.alias(
                            t.text(),
                            usize::from(t.text_range().start()),
                            depth,
                        )?);
                    }
                    _ => {}
                },
                rowan::NodeOrToken::Node(n) => {
                    flush(&mut plain, &mut plain_at, &mut items)?;
                    match n.kind() {
                        SyntaxKind::Mapping => {
                            items.push(self.mapping(&n, depth.saturating_add(1))?)
                        }
                        SyntaxKind::FlowSequence => {
                            items.push(self.flow_sequence(&n, depth.saturating_add(1))?)
                        }
                        SyntaxKind::Error => {
                            return Err(syntax_error(self.lines, "invalid YAML", offset_of(&n)));
                        }
                        _ => {}
                    }
                }
            }
        }
        flush(&mut plain, &mut plain_at, &mut items)?;
        if let Some((anchor, index, place)) = &pending_anchor {
            if let Some(item) = items.get(*index) {
                self.define(anchor, *place, item);
            }
        }
        Ok(Node {
            kind: Rc::new(Kind::Seq(items)),
            offset: offset_of(seq),
        })
    }
}

// ── Path (for error messages) ───────────────────────────────────────────

/// Path to the current value, rendered as serde_yaml renders it
/// (`artifacts[0].links[1]`, `.` at the root).
#[derive(Clone, Copy)]
enum Path<'a> {
    Root,
    Seq { parent: &'a Path<'a>, index: usize },
    Map { parent: &'a Path<'a>, key: &'a str },
    Unknown { parent: &'a Path<'a> },
}

#[allow(
    clippy::wildcard_enum_match_arm,
    reason = "serde_yaml's Path rendering: every non-root parent renders the same way"
)]
impl fmt::Display for Path<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        struct Parent<'a>(&'a Path<'a>);
        impl fmt::Display for Parent<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self.0 {
                    Path::Root => Ok(()),
                    path => write!(f, "{path}."),
                }
            }
        }
        match self {
            Path::Root => f.write_str("."),
            Path::Seq { parent, index } => write!(f, "{parent}[{index}]"),
            Path::Map { parent, key } => write!(f, "{}{key}", Parent(parent)),
            Path::Unknown { parent } => write!(f, "{}?", Parent(parent)),
        }
    }
}

// ── Deserializer ────────────────────────────────────────────────────────

/// Deserialize a `T` from YAML text with rivet's own parser.
pub(crate) fn from_str<T>(src: &str) -> Result<T>
where
    T: de::DeserializeOwned,
{
    let lines = Lines::new(src);
    match build(src, &lines)? {
        Some(node) => T::deserialize(NodeDe {
            node: &node,
            path: Path::Root,
            lines: &lines,
        }),
        // serde_yaml reads an empty document as a missing value: fine for an
        // Option or unit, "EOF while parsing a value" for anything else.
        None => T::deserialize(EmptyDe),
    }
}

struct NodeDe<'n, 'p> {
    node: &'n Node,
    path: Path<'p>,
    lines: &'n Lines,
}

impl NodeDe<'_, '_> {
    fn pos(&self) -> Pos {
        self.lines.pos(self.node.offset, &self.path)
    }

    fn fix(&self, err: Error) -> Error {
        err.fix_pos(|| self.pos())
    }

    fn invalid_type(&self, exp: &dyn Expected) -> Error {
        let err = match &*self.node.kind {
            Kind::Scalar { text, plain: true } => match visit_scalar(InvalidType { exp }, text) {
                Ok(void) => match void {},
                Err(err) => err,
            },
            Kind::Scalar { text, plain: false } => {
                de::Error::invalid_type(Unexpected::Str(text), exp)
            }
            Kind::Seq(_) => de::Error::invalid_type(Unexpected::Seq, exp),
            Kind::Map(_) => de::Error::invalid_type(Unexpected::Map, exp),
        };
        self.fix(err)
    }

    fn plain(&self) -> Option<&str> {
        match &*self.node.kind {
            Kind::Scalar { text, plain: true } => Some(text),
            Kind::Scalar { .. } | Kind::Seq(_) | Kind::Map(_) => None,
        }
    }

    fn is_null(&self) -> bool {
        self.plain()
            .is_some_and(|t| t.is_empty() || parse_null(t.as_bytes()).is_some())
    }
}

/// Type a plain scalar by the YAML 1.2 core schema (serde_yaml's
/// `visit_untagged_scalar`).
fn visit_scalar<'de, V: Visitor<'de>>(visitor: V, v: &str) -> Result<V::Value> {
    if v.is_empty() || parse_null(v.as_bytes()).is_some() {
        return visitor.visit_unit();
    }
    if let Some(boolean) = parse_bool(v) {
        return visitor.visit_bool(boolean);
    }
    let visitor = match visit_int(visitor, v) {
        Ok(result) => return result,
        Err(visitor) => visitor,
    };
    // An integer too large for u128 or i128 fell through to the float parse
    // and read as `1e39`, or as text when hex (#1259). It is an integer by
    // the core schema; an untyped value holds i64 or u64, so say so.
    if int_syntax(v) {
        return Err(de::Error::custom(out_of_range(v)));
    }
    if !digits_but_not_number(v) {
        if let Some(float) = parse_f64(v) {
            return visitor.visit_f64(float);
        }
    }
    visitor.visit_str(v)
}

/// Whether a string must be quoted so it reads back as a string: it would
/// otherwise type as null, a bool or a number, or it is a digit string with a
/// leading zero (serde_yaml's `InferScalarStyle`, used by the emitter).
pub(crate) fn visit_hint(v: &str) -> bool {
    v.is_empty()
        || parse_null(v.as_bytes()).is_some()
        || parse_bool(v).is_some()
        || parse_unsigned_int(v, u128::from_str_radix).is_some()
        || parse_negative_int(v, i128::from_str_radix).is_some()
        || digits_but_not_number(v)
        || int_syntax(v)
        || parse_f64(v).is_some()
}

/// Whether `v` is a core-schema integer (YAML 1.2.2 10.3.2), whatever its
/// size: `[-+]?[0-9]+` without a leading zero, `0x[0-9a-fA-F]+` or
/// `0o[0-7]+`. The emitter quotes such a string, and reading one too large
/// for any integer type is an error instead of a float.
pub(crate) fn int_syntax(v: &str) -> bool {
    let digits = |s: &str, radix: u32| !s.is_empty() && s.chars().all(|c| c.is_digit(radix));
    if let Some(hex) = v.strip_prefix("0x") {
        return digits(hex, 16);
    }
    if let Some(oct) = v.strip_prefix("0o") {
        return digits(oct, 8);
    }
    digits(v.strip_prefix(['-', '+']).unwrap_or(v), 10) && !digits_but_not_number(v)
}

/// The error for an integer outside what an untyped YAML value holds.
pub(crate) fn out_of_range(v: &str) -> String {
    format!(
        "integer `{v}` is out of range: a YAML value holds -2^63 to 2^64-1; \
         quote it to read it as text"
    )
}

/// A visitor that accepts nothing, used to phrase an invalid-type error the
/// way the scalar's own type would (serde_yaml's `InvalidType`).
struct InvalidType<'a> {
    exp: &'a dyn Expected,
}

enum Void {}

impl<'de> Visitor<'de> for InvalidType<'_> {
    type Value = Void;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.exp.fmt(f)
    }
}

macro_rules! typed_scalar {
    ($name:ident, $parse:expr, $visit:ident) => {
        fn $name<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
            if let Some(text) = self.plain() {
                if let Some(v) = $parse(text) {
                    return visitor.$visit(v).map_err(|e| self.fix(e));
                }
            }
            Err(self.invalid_type(&visitor))
        }
    };
}

impl<'de> de::Deserializer<'de> for NodeDe<'_, '_> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        let result = match &*self.node.kind {
            Kind::Scalar { text, plain: true } => visit_scalar(visitor, text),
            Kind::Scalar { text, plain: false } => visitor.visit_str(text),
            Kind::Seq(items) => self.visit_seq(items, visitor),
            Kind::Map(entries) => self.visit_map(entries, visitor),
        };
        result.map_err(|e| self.fix(e))
    }

    typed_scalar!(deserialize_bool, parse_bool, visit_bool);
    typed_scalar!(
        deserialize_i64,
        |t| core_int_form(t)
            .then(|| parse_signed_int(t, i64::from_str_radix))
            .flatten(),
        visit_i64
    );
    typed_scalar!(
        deserialize_i128,
        |t| core_int_form(t)
            .then(|| parse_signed_int(t, i128::from_str_radix))
            .flatten(),
        visit_i128
    );
    typed_scalar!(
        deserialize_u64,
        |t| core_int_form(t)
            .then(|| parse_unsigned_int(t, u64::from_str_radix))
            .flatten(),
        visit_u64
    );
    typed_scalar!(
        deserialize_u128,
        |t| core_int_form(t)
            .then(|| parse_unsigned_int(t, u128::from_str_radix))
            .flatten(),
        visit_u128
    );
    typed_scalar!(deserialize_f64, parse_f64, visit_f64);

    fn deserialize_i8<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_i64(visitor)
    }
    fn deserialize_i16<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_i64(visitor)
    }
    fn deserialize_i32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_i64(visitor)
    }
    fn deserialize_u8<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_u64(visitor)
    }
    fn deserialize_u16<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_u64(visitor)
    }
    fn deserialize_u32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_u64(visitor)
    }
    fn deserialize_f32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_f64(visitor)
    }
    fn deserialize_char<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_str(visitor)
    }

    /// Any scalar is its own text when a string is asked for, plain or not
    /// (serde_yaml's `deserialize_str`).
    fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        match &*self.node.kind {
            Kind::Scalar { text, .. } => visitor.visit_str(text).map_err(|e| self.fix(e)),
            Kind::Seq(_) | Kind::Map(_) => Err(self.invalid_type(&visitor)),
        }
    }
    fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_str(visitor)
    }
    fn deserialize_identifier<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        self.deserialize_str(visitor)
    }

    fn deserialize_bytes<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value> {
        Err(error::new(ErrorImpl::BytesUnsupported))
    }
    fn deserialize_byte_buf<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value> {
        Err(error::new(ErrorImpl::BytesUnsupported))
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        if self.is_null() {
            visitor.visit_none()
        } else {
            visitor.visit_some(self)
        }
    }

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        if self.is_null() {
            return visitor.visit_unit();
        }
        match &*self.node.kind {
            Kind::Scalar { text, .. } => {
                Err(self.fix(de::Error::invalid_value(Unexpected::Str(text), &"null")))
            }
            Kind::Seq(_) | Kind::Map(_) => Err(self.invalid_type(&visitor)),
        }
    }
    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value> {
        self.deserialize_unit(visitor)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value> {
        visitor.visit_newtype_struct(self)
    }

    /// An empty plain scalar reads as an empty sequence, as in serde_yaml.
    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        match &*self.node.kind {
            Kind::Seq(items) => self.visit_seq(items, visitor).map_err(|e| self.fix(e)),
            Kind::Scalar { text, plain: true } if text.is_empty() => {
                self.visit_seq(&[], visitor).map_err(|e| self.fix(e))
            }
            Kind::Scalar { .. } | Kind::Map(_) => Err(self.invalid_type(&visitor)),
        }
    }
    fn deserialize_tuple<V: Visitor<'de>>(self, _len: usize, visitor: V) -> Result<V::Value> {
        self.deserialize_seq(visitor)
    }
    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value> {
        self.deserialize_seq(visitor)
    }

    /// An empty plain scalar reads as an empty mapping, as in serde_yaml.
    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        match &*self.node.kind {
            Kind::Map(entries) => self.visit_map(entries, visitor).map_err(|e| self.fix(e)),
            Kind::Scalar { text, plain: true } if text.is_empty() => {
                self.visit_map(&[], visitor).map_err(|e| self.fix(e))
            }
            Kind::Scalar { .. } | Kind::Seq(_) => Err(self.invalid_type(&visitor)),
        }
    }
    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value> {
        self.deserialize_map(visitor)
    }

    /// A unit variant is a scalar naming it. serde_yaml 0.9 writes any other
    /// variant with a YAML tag, which rivet does not support, so a mapping or
    /// sequence here gets serde_yaml's own message.
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value> {
        let unexpected = match &*self.node.kind {
            Kind::Scalar { text, .. } => {
                return visitor
                    .visit_enum(text.as_str().into_deserializer())
                    .map_err(|e: Error| self.fix(e));
            }
            Kind::Map(_) => Unexpected::Map,
            Kind::Seq(_) => Unexpected::Seq,
        };
        Err(self.fix(de::Error::invalid_type(
            unexpected,
            &"a YAML tag starting with '!'",
        )))
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        visitor.visit_unit()
    }
}

impl<'n, 'p> NodeDe<'n, 'p> {
    fn visit_seq<'de, V: Visitor<'de>>(&self, items: &'n [Node], visitor: V) -> Result<V::Value> {
        let mut access = SeqAccess {
            items: items.iter().enumerate(),
            parent: &self.path,
            lines: self.lines,
        };
        let value = visitor.visit_seq(&mut access)?;
        if access.items.len() != 0 {
            return Err(de::Error::invalid_length(items.len(), &"fewer elements"));
        }
        Ok(value)
    }

    fn visit_map<'de, V: Visitor<'de>>(
        &self,
        entries: &'n [(Node, Node)],
        visitor: V,
    ) -> Result<V::Value> {
        let mut access = MapAccess {
            entries: entries.iter(),
            value: None,
            parent: &self.path,
            lines: self.lines,
        };
        visitor.visit_map(&mut access)
    }
}

struct SeqAccess<'n, 'p> {
    items: std::iter::Enumerate<std::slice::Iter<'n, Node>>,
    parent: &'p Path<'p>,
    lines: &'n Lines,
}

impl<'de> de::SeqAccess<'de> for SeqAccess<'_, '_> {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>> {
        match self.items.next() {
            Some((index, node)) => seed
                .deserialize(NodeDe {
                    node,
                    path: Path::Seq {
                        parent: self.parent,
                        index,
                    },
                    lines: self.lines,
                })
                .map(Some),
            None => Ok(None),
        }
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.items.len())
    }
}

struct MapAccess<'n, 'p> {
    entries: std::slice::Iter<'n, (Node, Node)>,
    value: Option<&'n (Node, Node)>,
    parent: &'p Path<'p>,
    lines: &'n Lines,
}

impl<'de> de::MapAccess<'de> for MapAccess<'_, '_> {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>> {
        match self.entries.next() {
            Some(entry) => {
                self.value = Some(entry);
                seed.deserialize(NodeDe {
                    node: &entry.0,
                    path: Path::Unknown {
                        parent: self.parent,
                    },
                    lines: self.lines,
                })
                .map(Some)
            }
            None => Ok(None),
        }
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value> {
        let Some((key, value)) = self.value.take() else {
            return Err(de::Error::custom("value requested before key"));
        };
        let key_text = match &*key.kind {
            Kind::Scalar { text, .. } => Some(text.as_str()),
            Kind::Seq(_) | Kind::Map(_) => None,
        };
        let path = match key_text {
            Some(key) => Path::Map {
                parent: self.parent,
                key,
            },
            None => Path::Unknown {
                parent: self.parent,
            },
        };
        seed.deserialize(NodeDe {
            node: value,
            path,
            lines: self.lines,
        })
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.entries.len())
    }
}

/// The deserializer for an empty document (serde_yaml's `Event::Void`).
struct EmptyDe;

impl<'de> de::Deserializer<'de> for EmptyDe {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        visitor.visit_none()
    }
    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        visitor.visit_none()
    }
    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        visitor.visit_unit()
    }
    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        visitor.visit_seq(de::value::SeqDeserializer::<_, Error>::new(
            std::iter::empty::<()>(),
        ))
    }
    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value> {
        visitor.visit_map(de::value::MapDeserializer::<_, Error>::new(
            std::iter::empty::<((), ())>(),
        ))
    }
    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value> {
        self.deserialize_map(visitor)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit_struct newtype_struct tuple tuple_struct enum
        identifier ignored_any
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "test code: a failure should panic with a clear message"
)]
mod tests {
    use std::collections::BTreeMap;

    use crate::{Value, from_str};

    fn err(src: &str) -> String {
        from_str::<Value>(src).unwrap_err().to_string()
    }

    /// Plain scalars take their YAML 1.2 core type when the target accepts
    /// anything, and their text when it asks for a string.
    // rivet: verifies REQ-346
    #[test]
    fn plain_scalars_are_typed_by_the_target() {
        let v: Value =
            from_str("a: 1\nb: -2\nc: 1.5\nd: true\ne: ~\nf: x y\ng: '1'\nh: 012\n").unwrap();
        assert_eq!(v["a"], Value::from(1u64));
        assert_eq!(v["b"], Value::from(-2i64));
        assert_eq!(v["c"], Value::from(1.5f64));
        assert_eq!(v["d"], Value::Bool(true));
        assert_eq!(v["e"], Value::Null);
        assert_eq!(v["f"], Value::from("x y"));
        assert_eq!(v["g"], Value::from("1"), "a quoted number stays a string");
        assert_eq!(
            v["h"],
            Value::from("012"),
            "a leading zero keeps digits a string"
        );
        let m: BTreeMap<String, String> = from_str("year: 2024\nflag: true\n").unwrap();
        assert_eq!(m["year"], "2024");
        assert_eq!(m["flag"], "true");
    }

    /// #1354: a `String` target takes any scalar's text, null included, as
    /// serde_yaml 0.9.34 does (measured: `name: ~` gives `"~"` there too).
    /// Only `Option<String>` tells null apart.
    // rivet: verifies REQ-346
    #[test]
    fn string_target_takes_null_text_and_option_sees_null() {
        #[derive(serde::Deserialize)]
        struct P {
            name: String,
        }
        #[derive(serde::Deserialize)]
        struct O {
            name: Option<String>,
        }
        for (src, text) in [
            ("name: ~\n", "~"),
            ("name: null\n", "null"),
            ("name:\n", ""),
            ("name: 1\n", "1"),
            ("name: true\n", "true"),
        ] {
            assert_eq!(from_str::<P>(src).unwrap().name, text, "{src:?}");
        }
        for src in ["name: ~\n", "name: null\n", "name:\n"] {
            assert_eq!(from_str::<O>(src).unwrap().name, None, "{src:?}");
        }
        assert_eq!(
            from_str::<O>("name: '~'\n").unwrap().name.as_deref(),
            Some("~"),
            "a quoted tilde is a string, not null"
        );
        #[derive(Debug, serde::Deserialize)]
        struct B {
            #[allow(dead_code)]
            flag: bool,
        }
        let e = from_str::<B>("x: 1\nflag: yes\n").unwrap_err();
        let loc = e.location().expect("a typed refusal carries a location");
        assert_eq!((loc.line, loc.column), (2, 7), "{e}");
    }

    #[test]
    fn options_units_and_empty_collections() {
        let m: BTreeMap<String, Option<u32>> = from_str("a: 3\nb:\nc: null\n").unwrap();
        assert_eq!(m["a"], Some(3));
        assert_eq!(m["b"], None);
        assert_eq!(m["c"], None);
        let empty: BTreeMap<String, Vec<u8>> = from_str("a:\n").unwrap();
        assert!(
            empty["a"].is_empty(),
            "an empty value reads as an empty sequence"
        );
        let none: Option<u32> = from_str("").unwrap();
        assert_eq!(none, None, "an empty document reads as a missing value");
        assert_eq!(
            err("a: [1"),
            "expected ']' to close flow sequence at line 1 column 6"
        );
    }

    #[test]
    fn flow_items_span_tokens_and_keep_quotes() {
        let v: Value = from_str("a: [b c, 'd, e', {k: v}, [x], \"q\"]\n").unwrap();
        let items = v["a"].as_sequence().unwrap();
        assert_eq!(items.len(), 5);
        assert_eq!(items[0], Value::from("b c"));
        assert_eq!(items[1], Value::from("d, e"));
        assert_eq!(items[2]["k"], Value::from("v"));
        assert_eq!(items[3][0], Value::from("x"));
        assert_eq!(items[4], Value::from("q"));
    }

    #[test]
    fn anchors_and_aliases_expand() {
        let v: Value = from_str("a: &x one\nb: *x\nc: &l\n  - p\nd: *l\ne: [&i q, *i]\n").unwrap();
        assert_eq!(v["b"], Value::from("one"));
        assert_eq!(v["d"][0], Value::from("p"));
        assert_eq!(v["e"][1], Value::from("q"));
        assert_eq!(
            err("a: *missing\n"),
            "unknown anchor `missing` at line 1 column 4"
        );
    }

    // rivet: verifies REQ-432
    #[test]
    fn an_alias_may_not_expand_past_the_nesting_cap() {
        // `a` holds 127 nested sequences under the root mapping: 128 in all.
        let k = 127;
        let anchor = format!("a: &a {}1{}\n", "[".repeat(k), "]".repeat(k));
        // At the root mapping's level the copy reaches exactly 128.
        let ok: Value = from_str(&format!("{anchor}b: *a\n")).unwrap();
        assert_eq!(ok["b"], ok["a"]);
        // One sequence more around it is 129: refused at the alias, with its
        // position, before anything is copied.
        let line2 = format!("{anchor}c: [*a]\n");
        assert_eq!(
            err(&line2),
            "nesting depth limit exceeded: alias `a` expands past 128 nested collections \
             at line 2 column 5"
        );
        // Block form takes the same bound.
        assert!(err(&format!("{anchor}c:\n  - *a\n")).starts_with("nesting depth limit exceeded"));
        // A mapping counts as one level too: `{k: ...}` around 126
        // sequences is 127 high, so 128 at the root mapping, 129 one deeper.
        let map = format!("m: &m {{k: {}1{}}}\n", "[".repeat(126), "]".repeat(126));
        let ok: Value = from_str(&format!("{map}n: *m\n")).unwrap();
        assert_eq!(ok["n"], ok["m"]);
        assert_eq!(
            err(&format!("{map}o: [*m]\n")),
            "nesting depth limit exceeded: alias `m` expands past 128 nested collections \
             at line 2 column 5"
        );
    }

    // rivet: verifies REQ-432
    #[test]
    #[cfg_attr(miri, ignore)] // size-bound, safe code only: Miri times out; the 128/129 boundary tests run under it
    fn chained_shallow_anchors_cannot_build_a_deep_tree() {
        // Each anchor wraps the previous one in 126 sequences: every line is
        // under the parser's cap, the expansion would be thousands deep.
        let k = 126;
        let mut doc = String::from("a0: &a0 1\n");
        for i in 1..60 {
            doc.push_str(&format!(
                "a{i}: &a{i} {}*a{}{}\n",
                "[".repeat(k),
                i - 1,
                "]".repeat(k)
            ));
        }
        let e = err(&doc);
        assert!(
            e.starts_with("nesting depth limit exceeded: alias `a1` expands"),
            "{e}"
        );
        assert!(e.ends_with("at line 3 column 135"), "{e}");
    }

    #[test]
    fn alias_expansion_is_capped() {
        // Each level doubles: 2^21 leaves passes the cap of one million copies.
        let mut doc = String::from("a0: &a0 [x, x]\n");
        for i in 1..=21 {
            doc.push_str(&format!("a{i}: &a{i} [*a{}, *a{}]\n", i - 1, i - 1));
        }
        assert!(
            err(&doc).starts_with("repetition limit exceeded"),
            "{}",
            err(&doc)
        );
    }

    #[test]
    fn unsupported_and_invalid_yaml_is_reported_where_it_is() {
        assert_eq!(
            err("a: 1\nb: !tag x\n"),
            "YAML tags are not supported; write the value out in full at line 2 column 4"
        );
        assert_eq!(
            err("title: a: b\n"),
            "mapping values are not allowed in this context at line 1 column 9"
        );
        // A colon in a trailing comment is not part of the value.
        assert_eq!(
            from_str::<Value>("a: b # c: d\n").unwrap()["a"],
            Value::from("b")
        );
    }

    #[derive(serde::Deserialize, Debug)]
    #[allow(dead_code, reason = "fields are read through Debug in assertions")]
    struct Art {
        id: String,
        kind: Kind,
        links: Vec<String>,
    }

    #[derive(serde::Deserialize, Debug, PartialEq)]
    #[serde(rename_all = "lowercase")]
    enum Kind {
        Requirement,
    }

    // rivet: verifies REQ-346
    #[test]
    fn typed_errors_carry_the_path_and_position() {
        let a: Vec<Art> = from_str("- id: R-1\n  kind: requirement\n  links: [R-2]\n").unwrap();
        assert_eq!(a[0].kind, Kind::Requirement);
        assert_eq!(
            from_str::<Vec<Art>>(
                "- id: R-1\n  kind: requirement\n  links: []\n- id: R-2\n  links: []\n"
            )
            .unwrap_err()
            .to_string(),
            ".[1]: missing field `kind` at line 4 column 3"
        );
        assert_eq!(
            from_str::<Vec<Art>>("- id: R-1\n  kind: requirement\n  links: x\n")
                .unwrap_err()
                .to_string(),
            ".[0].links: invalid type: string \"x\", expected a sequence at line 3 column 10"
        );
        assert_eq!(
            from_str::<Vec<Art>>("- id: R-1\n  kind: {a: 1}\n  links: []\n")
                .unwrap_err()
                .to_string(),
            ".[0].kind: invalid type: map, expected a YAML tag starting with '!' at line 2 column 9"
        );
    }

    #[test]
    fn roots_may_be_any_node() {
        assert_eq!(from_str::<Value>("1.5\n").unwrap(), Value::from(1.5f64));
        assert_eq!(from_str::<Value>("'x'\n").unwrap(), Value::from("x"));
        assert_eq!(from_str::<Value>("[1, 2]\n").unwrap()[1], Value::from(2u64));
        assert_eq!(
            from_str::<Value>("{a: b}\n").unwrap()["a"],
            Value::from("b")
        );
        assert_eq!(
            from_str::<Value>("# c\n  - x\n").unwrap()[0],
            Value::from("x")
        );
        assert_eq!(
            from_str::<Value>("a: ...\nb: 1\n").unwrap()["b"],
            Value::from(1u64)
        );
    }

    /// A document marker ends a root scalar, and an empty explicit document is
    /// null (#1255). The scalar used to take `...` in as text, and `---` then
    /// `...` read as an empty mapping.
    #[test]
    fn a_document_marker_ends_the_root_value() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("--- finale\n...\n"), Value::from("finale"));
        assert_eq!(v("finale\n...\n"), Value::from("finale"));
        assert_eq!(v("one\n  two\n...\n"), Value::from("one two"));
        assert_eq!(v("--- ~\n...\n"), Value::Null);
        assert_eq!(v("---\n...\n"), Value::Null);
        assert_eq!(v("...\n"), Value::Null);
        assert_eq!(v("a: 1\n...\n")["a"], Value::from(1u64));
    }

    /// A line holding only spaces (or tabs) between block entries is blank,
    /// whatever its width (#1289): kiln's workflows have one at the entries'
    /// indentation, which read as a missing key.
    // rivet: verifies REQ-346
    #[test]
    fn a_whitespace_only_line_between_entries_is_blank() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        let ab = v("a: 1\nb: 2\n");
        assert_eq!(v("a: 1\n \nb: 2\n"), ab, "root");
        assert_eq!(v("a: 1\n  \t\nb: 2\n"), ab, "spaces and a tab");
        assert_eq!(v("a: 1\n   "), v("a: 1\n"), "at the end of the file");
        let jobs = v("jobs:\n  a: 1\n  b: 2\n");
        assert_eq!(
            v("jobs:\n  a: 1\n  \n  b: 2\n"),
            jobs,
            "at the entries' indent"
        );
        assert_eq!(v("jobs:\n  a: 1\n    \n  b: 2\n"), jobs, "deeper");
        assert_eq!(
            v("k:\n    x: 1\n  \n    y: 2\n")["k"]["y"],
            Value::from(2u64),
            "shallower"
        );
        assert_eq!(
            v("s:\n  - a\n  \n  - b\n")["s"][1],
            Value::from("b"),
            "in a sequence"
        );
        // Inside a multi-line plain scalar it is a folded blank line.
        assert_eq!(v("a: x\n  \n  y\n")["a"], Value::from("x\ny"));
        // A block scalar keeps it, and refuses a tab where its indent goes.
        assert_eq!(v("t: |\n  x\n  \n  y\n")["t"], Value::from("x\n\ny\n"));
        assert!(err("foo: |\n\t\nbar: 1\n").contains("a tab cannot indent"));
    }

    /// GitHub workflows key their triggers with `on:`. YAML 1.1 read `on`,
    /// `off`, `yes` and `no` as booleans; the 1.2 core schema this parser
    /// follows keeps them strings, and GitHub rejects a duplicate key, as
    /// this parser does.
    // rivet: verifies REQ-346
    #[test]
    fn yaml_1_1_booleans_stay_strings_and_duplicate_keys_fail() {
        let v: Value = from_str("on:\n  push: {}\nyes: y\noff: n\nno: [on]\n").unwrap();
        let keys: Vec<_> = v.as_mapping().unwrap().keys().cloned().collect();
        assert_eq!(
            keys,
            ["on", "yes", "off", "no"].map(Value::from).to_vec(),
            "1.1 boolean words are string keys"
        );
        assert_eq!(v["no"][0], Value::from("on"), "and string values");
        assert!(err("a: 1\nb: 2\na: 3\n").contains("duplicate entry with key \"a\""));
    }

    /// A plain scalar inside a flow collection folds across lines like any
    /// other (#1252): one break is a space, each further blank line a `\n`.
    /// In a flow mapping the next line used to start a new key.
    #[test]
    fn plain_scalars_in_flow_collections_fold_across_lines() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("[a\n  b]\n")[0], Value::from("a b"));
        assert_eq!(v("a: [x\n\n  y]\n")["a"][0], Value::from("x\ny"));
        assert_eq!(v("a: [x\n\n\n  y]\n")["a"][0], Value::from("x\n\ny"));
        let s = v("[a, b\n  c, d]\n");
        assert_eq!(s[1], Value::from("b c"));
        assert_eq!(s[2], Value::from("d"));
        assert_eq!(v("[a\n]\n")[0], Value::from("a"));
        assert_eq!(v("[a\nb]\n")[0], Value::from("a b"));
        assert_eq!(v("[\n  a\n  b,\n  c\n]\n")[0], Value::from("a b"));
        // Spaces inside a line and before a comma are kept as before.
        let s = v("k: [a b,  c ]\n");
        assert_eq!(s["k"][0], Value::from("a b"));
        assert_eq!(s["k"][1], Value::from("c"));

        let m = v("{ t: hello\n    world,\n  l: en }\n");
        assert_eq!(m["t"], Value::from("hello world"));
        assert_eq!(m["l"], Value::from("en"));
        assert_eq!(m.as_mapping().map(|m| m.len()), Some(2));
        assert_eq!(v("{a: x\n\n  y\n}\n")["a"], Value::from("x\ny"));
        // A next line that starts `key:` does not fold into the value, and
        // with no `,` before it it is an error, as in libyaml (#1380).
        for src in ["{a: b\n c: d}\n", "{a: b\n c : d}\n"] {
            let e = from_str::<Value>(src).unwrap_err().to_string();
            assert!(e.starts_with("expected ',' or '}'"), "{src:?}: {e}");
        }
        assert_eq!(v("{a: b,\n c: d}\n")["c"], Value::from("d"));
        // A quoted value does not take the next line in.
        assert_eq!(v("{a: \"q\",\n  b: 1}\n")["a"], Value::from("q"));
    }

    /// The core schema (YAML 1.2.2 10.3.2) has no `0b` form and no sign
    /// before `0x` or `0o`; those read as text, as `0o17` and `-5` stay
    /// integers (#1257).
    // rivet: verifies REQ-346
    #[test]
    fn integers_follow_the_core_schema() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        let s = v("[0b101, -0x1F, +0o7, +0x1F, -0o7, -0b1]\n");
        for (i, text) in ["0b101", "-0x1F", "+0o7", "+0x1F", "-0o7", "-0b1"]
            .into_iter()
            .enumerate()
        {
            assert_eq!(s[i], Value::from(text), "item {i}");
        }
        let s = v("[0o17, 0x1F, -5, +5, 0]\n");
        assert_eq!(s[0], Value::from(15u64));
        assert_eq!(s[1], Value::from(31u64));
        assert_eq!(s[2], Value::from(-5i64));
        assert_eq!(s[3], Value::from(5u64));
        assert_eq!(s[4], Value::from(0u64));
        // A typed target refuses the YAML 1.1 forms instead of reading them.
        assert!(from_str::<u64>("0b101\n").is_err());
        assert!(from_str::<i64>("-0x1F\n").is_err());
        assert_eq!(from_str::<u64>("0x1F\n").unwrap(), 31);
        assert!("0b101".parse::<crate::Number>().is_err());
        // The emitter still quotes them, so a YAML 1.1 reader sees text too.
        assert_eq!(
            crate::to_string(&Value::from("0b101")).unwrap(),
            "'0b101'\n"
        );
    }

    /// `@` and `` ` `` cannot start a plain scalar, and a block mapping's
    /// implicit key is on one line (#1258).
    // rivet: verifies REQ-346
    #[test]
    fn reserved_indicators_and_multi_line_implicit_keys_are_refused() {
        let err = |src: &str| from_str::<Value>(src).unwrap_err().to_string();
        let reserved = "is a reserved indicator and cannot start a plain scalar";
        for (src, at) in [
            ("a: [@x]\n", "line 1 column 5"),
            ("a: @x\n", "line 1 column 4"),
            ("a: `x\n", "line 1 column 4"),
            ("@x: 1\n", "line 1 column 1"),
            ("- @x\n", "line 1 column 3"),
            ("{@x: 1}\n", "line 1 column 2"),
        ] {
            let e = err(src);
            assert!(e.contains(reserved) && e.ends_with(at), "{src:?}: {e}");
        }
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("a: x@y\n")["a"], Value::from("x@y"));
        assert_eq!(v("a: \"@x\"\n")["a"], Value::from("@x"));
        assert_eq!(v("a: |\n  `x\n")["a"], Value::from("`x\n"));

        let one_line = "an implicit mapping key must be on a single line";
        for src in [
            "\"multi\n  key\": 2\n",
            "'multi\n  key': 2\n",
            "- \"a\n  b\": 1\n",
        ] {
            let e = err(src);
            assert!(e.contains(one_line), "{src:?}: {e}");
        }
        // A flow mapping's JSON-like key may span lines (§7.4.2 applies to
        // block keys and single-pair flow entries only).
        assert_eq!(v("{\"multi\n  key\": 2}\n")["multi key"], Value::from(2u64));
        assert_eq!(v("\"one line\": 2\n")["one line"], Value::from(2u64));
    }

    /// In a flow collection `,` `]` `}` are not plain-safe (YAML 1.2 §7.3.3),
    /// so a `:` right before one is the value indicator with an empty value.
    /// `[a:, b]` read as `["a:", "b"]` (#1379). In block context those
    /// characters are plain-safe, so `k: a:,b` is the text `a:,b` (#1420).
    // rivet: verifies REQ-346
    #[test]
    fn a_colon_before_a_flow_indicator_is_an_empty_value() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        let pair = |k: &str, val: Value| {
            let mut m = crate::Mapping::new();
            m.insert(Value::from(k), val);
            Value::Mapping(m)
        };
        // The reported input.
        let s = v("[a:, b]\n");
        assert_eq!(s[0], pair("a", Value::Null));
        assert_eq!(s[1], Value::from("b"));
        assert_eq!(v("[a:]\n")[0], pair("a", Value::Null));
        assert_eq!(v("[[a:], b]\n")[0][0], pair("a", Value::Null));
        // The flow-mapping form was refused; YAML reads it as a null value.
        let m = v("{a:, b: 1}\n");
        assert_eq!(m["a"], Value::Null);
        assert_eq!(m["b"], Value::from(1u64));
        assert_eq!(v("{a:}\n")["a"], Value::Null);
        // A scalar may start with `-` or `:` (§7.3.3, ns-plain-first).
        assert_eq!(v("[-a:, b]\n")[0], pair("-a", Value::Null));
        assert_eq!(v("[:a:, b]\n")[0], pair(":a", Value::Null));
        // A `:` before anything else stays part of the scalar.
        assert_eq!(v("[a:b, c]\n")[0], Value::from("a:b"));
        assert_eq!(v("[http://x, y]\n")[0], Value::from("http://x"));
        assert_eq!(v("k: a:b\n")["k"], Value::from("a:b"));
        // In block context `,` `]` `}` are ordinary characters, so the `:`
        // before them is too; these were refused (#1420). libyaml agrees.
        assert_eq!(v("k: a:,b\n")["k"], Value::from("a:,b"));
        assert_eq!(v("k: -a:,b\n")["k"], Value::from("-a:,b"));
        assert_eq!(v("k: a:]\n")["k"], Value::from("a:]"));
        assert_eq!(v("k: a:}x\n")["k"], Value::from("a:}x"));
        assert_eq!(v("- a:,b\n")[0], Value::from("a:,b"));
        assert_eq!(v("k: Hello, world\n")["k"], Value::from("Hello, world"));
    }

    /// A flow mapping's value may start on the line after its `:` (§6.7),
    /// and two flow entries with no `,` between them are an error, never a
    /// silent extra entry or a dropped value (#1380). Reference readings are
    /// libyaml's.
    // rivet: verifies REQ-346
    #[test]
    fn flow_values_cross_lines_and_entries_need_a_comma() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        let err = |src: &str| from_str::<Value>(src).unwrap_err().to_string();
        // The reported inputs.
        assert_eq!(v("{a:\n  c}\n")["a"], Value::from("c"));
        assert_eq!(
            err("{a: \"q\" b}\n"),
            "expected ',' or '}' between flow mapping entries at line 1 column 9"
        );
        assert_eq!(
            err("[\"q\"\n  b]\n"),
            "expected ',' or ']' between flow sequence entries at line 2 column 3"
        );
        assert_eq!(
            err("[&x a, b: *x\n  c]\n"),
            "expected ',' or ']' between flow sequence entries at line 2 column 3"
        );
        // A comment may sit between the `:` and the value.
        assert_eq!(v("{a: # note\n  c, d: 1}\n")["a"], Value::from("c"));
        // What still reads: values on later lines, a plain scalar folded
        // across lines, an empty value before `}`, entries split by commas.
        let m = v("{a:\n  [1, 2],\n b: x\n  y,\n c:\n}\n");
        assert_eq!(m["a"], v("[1, 2]\n"));
        assert_eq!(m["b"], Value::from("x y"));
        assert_eq!(m["c"], Value::Null);
        assert_eq!(v("[\"q\",\n  b]\n")[1], Value::from("b"));
        assert_eq!(v("{a: \"q\", b: 1}\n")["a"], Value::from("q"));
        assert_eq!(v("[a, b\n  c, d]\n")[1], Value::from("b c"));
        assert!(err("{t: a\n  b: 1}\n").starts_with("expected ',' or '}'"));
    }

    // The next tests hold the differences a comparison with two other parsers
    // found (saphyr-parser 0.4.1, YAML 1.2, and libyaml): 2038 YAML files of
    // the org read the same, generated input did not. Expected values are the
    // ones both parsers give, or the refusal both give.

    /// Only spaces and tabs are white space in YAML (§5.5). A no-break space
    /// at the end of a value was trimmed with them, so `42` plus one read as a
    /// number and text lost its last character.
    // rivet: verifies REQ-346
    #[test]
    fn unicode_spaces_are_content_of_a_plain_scalar() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        for c in ['\u{a0}', '\u{3000}', '\u{85}', '\u{2028}'] {
            let text = Value::from(format!("42{c}"));
            assert_eq!(v(&format!("id: 42{c}\n"))["id"], text, "{c:?}");
            assert_eq!(v(&format!("- 42{c}  \n"))[0], text, "{c:?}");
            assert_eq!(v(&format!("[42{c}, b]\n"))[0], text, "{c:?}");
            assert_eq!(v(&format!("{{a: 42{c}}}\n"))["a"], text, "{c:?}");
            assert_eq!(
                v(&format!("k: a{c}\n  b\n"))["k"],
                Value::from(format!("a{c} b")),
                "{c:?}"
            );
            assert_eq!(v(&format!("k: {c}\n"))["k"], Value::from(c.to_string()));
        }
        assert_eq!(v("id: 42 \t\n")["id"], Value::from(42u64));
    }

    /// A `#` starts a comment only after white space (§6.6). Directly after a
    /// bracket, comma or `>` on a wrapped line it was taken as one, and the
    /// rest of the text was dropped.
    // rivet: verifies REQ-346
    #[test]
    fn a_hash_without_space_before_it_is_not_a_comment() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        for (line, text) in [
            ("[note]#3 for more", "see [note]#3 for more"),
            ("}#tail", "see }#tail"),
            (",b#c", "see ,b#c"),
            (">#1", "see >#1"),
            ("|#1", "see |#1"),
            ("[note] #3 for more", "see [note]"),
        ] {
            assert_eq!(v(&format!("k: see\n  {line}\n"))["k"], Value::from(text));
        }
        // After a finished node it is neither comment nor text.
        for src in ["k: 'a'#c\n", "k: [a]#c\n", "k: {a: 1}#c\n", "- [a]#c\n"] {
            assert!(from_str::<Value>(src).is_err(), "{src:?}");
        }
        assert!(from_str::<Value>("{#c\na: 1}\n").is_err());
        assert!(err("[a,#c\nb]\n").starts_with("'#' "));
        assert_eq!(v("k: 'a' #c\n")["k"], Value::from("a"));
        assert_eq!(v("[a, #c\n b]\n")[1], Value::from("b"));
    }

    /// Text after a block scalar header's indicators belongs on the next
    /// line. `>- some text` read as an empty string; `> some text` was
    /// already refused.
    // rivet: verifies REQ-346
    #[test]
    fn text_on_a_block_scalar_header_line_is_refused() {
        for src in [
            "k: >- some text\n",
            "k: |- some text\n",
            "k: |+ a\n  b\n",
            "k: |2- a\n  b\n",
            "- >- some text\n",
            "k: > some text\n",
        ] {
            assert!(
                err(src).starts_with("invalid block scalar header"),
                "{src:?}: {}",
                err(src)
            );
        }
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("k: >- # note\n  text\n")["k"], Value::from("text"));
        assert_eq!(v("k: |2 # c\n   t\n")["k"], Value::from(" t\n"));
        assert_eq!(v("k: >3- #c\n    t\nj: 1\n")["k"], Value::from(" t"));
        assert_eq!(v("k: |1 # c\n   t\n")["k"], Value::from("  t\n"));
    }

    /// In a flow collection a value cannot start with a block indicator and
    /// ends at any bracket. `{a: >b}` read as `b`, `{a: - b}` as `b` and
    /// `{a: b{c}` as the text `b{c`.
    // rivet: verifies REQ-346
    #[test]
    fn flow_collections_refuse_what_is_not_flow() {
        for src in [
            "{a: >b}\n",
            "{a: |b}\n",
            "{a: - b}\n",
            "{a: : b}\n",
            "{a: ]}\n",
            "{a: b]}\n",
            "{a: b{c}\n",
            "{a{}\n",
            "{a b{c: 1}\n",
            "[n[]\n",
            "[a: >b]\n",
            "[a: - b]\n",
            "[a: b}]\n",
            "{,}\n",
            "{, a: 1}\n",
            "{a: 1,, b: 2}\n",
        ] {
            assert!(from_str::<Value>(src).is_err(), "{src:?} was read");
        }
        let v = |src: &str| from_str::<Value>(src).unwrap();
        let m = v("{a: 1, b: x > y | z - w, c: [], d: {},}\n");
        assert_eq!(m["b"], Value::from("x > y | z - w"));
        assert_eq!(m.as_mapping().unwrap().len(), 4);
        assert_eq!(v("{}\n"), Value::Mapping(crate::Mapping::new()));
        // Outside flow collections brackets stay text.
        assert_eq!(v("a{b: c\n")["a{b"], Value::from("c"));
        assert_eq!(v("k: a[b{c\n")["k"], Value::from("a[b{c"));
    }

    /// An alias is a whole node; text after it was dropped.
    // rivet: verifies REQ-346
    #[test]
    fn text_after_an_alias_is_refused() {
        for src in [
            "q: &x 1\nk: *x b\n",
            "q: &x 1\nk: *x\n  b\n",
            "q: &x 1\nk: {a: *x b}\n",
            "q: &x 1\nk: [a: *x b]\n",
            "- &x 1\n- *x b\n",
        ] {
            assert!(from_str::<Value>(src).is_err(), "{src:?} was read");
        }
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("q: &x 1\nk: *x # c\n")["k"], Value::from(1u64));
        assert_eq!(
            v("q: &x 1\nk: {a: *x , b: 2}\n")["k"]["a"],
            Value::from(1u64)
        );
    }

    /// A `- ` at a column where no open sequence has its dashes was taken as
    /// an item of the outer one.
    // rivet: verifies REQ-346
    #[test]
    fn a_dash_at_a_column_of_no_open_sequence_is_refused() {
        for src in ["- - a\n - b\n", "- - a\n  - b\n - c\n", "k:\n- - a\n - b\n"] {
            assert!(
                err(src).starts_with("this `-` starts at column 1, but"),
                "{src:?}: {}",
                err(src)
            );
        }
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("- - a\n  - b\n- c\n")[0][1], Value::from("b"));
        assert_eq!(v("- a\n - b\n")[0], Value::from("a - b"));
    }

    /// An anchor before a block key on the same line names the key (§6.9.2),
    /// not the mapping: `- &a b: 1` / `- *a` gave the mapping `{b: 1}`, and a
    /// second key of such an item was refused.
    // rivet: verifies REQ-346
    #[test]
    fn an_anchor_before_a_block_key_names_the_key() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        let b = Value::from("b");
        assert_eq!(v("- &a b: 1\n- *a\n")[1], b);
        let s = v("- &a b: 1\n  c: 2\n- *a\n");
        assert_eq!((&s[0]["b"], &s[0]["c"]), (&1u64.into(), &2u64.into()));
        assert_eq!(s[1], b);
        assert_eq!(v("&a b: 1\nc: *a\n")["c"], b);
        assert_eq!(v("x: 1\n&a b: 1\nc: *a\n")["c"], b);
        assert_eq!(v("k:\n  &a b: 1\nc: *a\n")["c"], b);
        assert_eq!(v("k:\n  &a \"b\" : 1\nc: *a\n")["c"], b);
        // On its own line it names the mapping.
        assert_eq!(v("- &a\n  b: 1\n- *a\n")[1]["b"], Value::from(1u64));
        assert_eq!(v("k: &a\n  b: 1\nc: *a\n")["c"]["b"], Value::from(1u64));
        // A key cannot follow a value's anchor on the value's line.
        assert!(from_str::<Value>("k: &a b: 1\n").is_err());
        // Two anchors on one node are one too many.
        assert!(from_str::<Value>("k:\n  &a\n  &b c\n").is_err());
    }

    /// A node may start on the line after its `-`, and after an anchor on a
    /// line of its own. Only mappings and sequences were read there.
    // rivet: verifies REQ-346
    #[test]
    fn any_node_may_start_on_the_line_after_its_indicator() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        for (node, inline) in [
            ("text\n    more", "text more"),
            ("\"te xt\"", "'te xt'"),
            ("{a: 1}", "{a: 1}"),
            ("[1, 2]", "[1, 2]"),
            ("a: 1\n  b: 2", "{a: 1, b: 2}"),
            ("- 1\n  - 2", "[1, 2]"),
            ("# c\n\n  text", "text"),
            ("|\n  text\n", "\"text\\n\""),
        ] {
            let want = v(&format!("{inline}\n"));
            assert_eq!(v(&format!("-\n  {node}\n- z\n"))[0], want, "- {node}");
            assert_eq!(v(&format!("k:\n  {node}\nz: 1\n"))["k"], want, "k {node}");
            let s = v(&format!("-\n  &n\n  {node}\n- *n\n"));
            assert_eq!((&s[0], &s[1]), (&want, &want), "anchored - {node}");
            let m = v(&format!("k:\n  &n\n  {node}\nz: *n\n"));
            assert_eq!((&m["k"], &m["z"]), (&want, &want), "anchored k {node}");
        }
        assert_eq!(v("-\n  &a t\n- *a\n")[1], Value::from("t"));
        assert_eq!(v("k:\n  &a t\nz: *a\n")["z"], Value::from("t"));
        assert_eq!(v("q: &x 1\nk:\n  *x\n")["k"], Value::from(1u64));
        assert_eq!(v("-\n- b\n")[0], Value::Null);
    }

    /// `%` starts a directive (§5.3) and no plain scalar. A byte order mark
    /// inside a document (two files joined) became part of the next key.
    // rivet: verifies REQ-346
    #[test]
    fn directives_and_inner_byte_order_marks_are_refused() {
        for (src, at) in [
            ("%a: 1\n", "line 1 column 1"),
            ("k: %a\n", "line 1 column 4"),
            ("[%a]\n", "line 1 column 2"),
        ] {
            let e = err(src);
            assert!(e.starts_with("'%' ") && e.ends_with(at), "{src:?}: {e}");
        }
        assert!(err("a: 1\n\u{feff}b: 2\n").starts_with("a byte order mark"));
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("k: 5%a\n")["k"], Value::from("5%a"));
        assert_eq!(v("k: a\u{feff}b\n")["k"], Value::from("a\u{feff}b"));
        assert_eq!(v("\u{feff}a: 1\n")["a"], Value::from(1u64));
    }

    /// Content after a leading `...` was read or dropped without a word, and a
    /// document of one indented comment read as `{}`, not as empty.
    // rivet: verifies REQ-346
    #[test]
    fn document_ends_and_comment_only_documents() {
        for src in ["...\n- x\n", "...\nx\n", "---\n...\nx\n"] {
            assert!(err(src).contains("after the document's value"), "{src:?}");
        }
        for src in [
            " # c",
            "  # c\n",
            "\t# c\n",
            "...\n",
            "  # c\n---\n",
            " # c\n...",
        ] {
            assert_eq!(from_str::<Value>(src).unwrap(), Value::Null, "{src:?}");
        }
        let v: Value = from_str("  # c\n---\na: 1\n").unwrap();
        assert_eq!(v["a"], Value::from(1u64));
    }

    /// A bracket in a block scalar's text is not an open flow collection: the
    /// lexer counted it, and keys below holding `,` or `}` were refused.
    // rivet: verifies REQ-346
    #[test]
    fn a_bracket_in_block_scalar_text_opens_nothing() {
        for head in [
            "k: |\n  [open\n",
            "k: >-\n  {a\n  [b\n",
            "- k: |\n    [open\n  ",
        ] {
            let v: Value = from_str(&format!("{head}x,y{{z}}: 1\n")).unwrap();
            let m = if v.is_sequence() { &v[0] } else { &v };
            assert_eq!(m["x,y{z}"], Value::from(1u64), "{head:?}");
        }
        let v: Value = from_str("- |\n  [open\n- a,b\n").unwrap();
        assert_eq!(v[1], Value::from("a,b"));
        // A header on its own line belongs to the key or dash above it; the
        // comparison found the next key's `[n]` taken for text.
        for src in [
            "o:\n  r: 1\n  s:\n   >\n  g: [n, m]\n",
            "o:\n  s: # c\n\n   # c\n   |\n  g: [n, m]\n",
            "o:\n  s:\n   &a\n   |\n  g: [n, m]\n",
            "o:\n  s: |\n  g: [n, m]\n",
        ] {
            let v: Value = from_str(src).unwrap();
            assert_eq!(v["o"]["s"], Value::from(""), "{src:?}");
            assert_eq!(v["o"]["g"][1], Value::from("m"), "{src:?}");
        }
        for src in ["- -\n   >\n  - [n, m]\n", "- - |\n  - [n, m]\n"] {
            let v: Value = from_str(src).unwrap();
            assert_eq!(v[0][1][1], Value::from("m"), "{src:?}");
        }
        let v: Value = from_str("- a: |\n    [x\n  b: [n, m]\n").unwrap();
        assert_eq!(v[0]["b"][1], Value::from("m"));
        // Real flow collections after one still count.
        let v: Value = from_str("k: |\n  ]}\nm: {a: b, c: [d, e]}\n").unwrap();
        assert_eq!(v["m"]["c"][1], Value::from("e"));
    }

    /// Continuation lines are indented with spaces (§6.1); a tab alone is not
    /// indentation, a tab after the spaces is separation.
    // rivet: verifies REQ-346
    #[test]
    fn a_tab_does_not_indent_a_continuation_line() {
        assert!(from_str::<Value>("a: b\n\tc\n").is_err());
        assert!(from_str::<Value>("- a\n\tb\n").is_err());
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("a: b\n \tc\n")["a"], Value::from("b c"));
        assert_eq!(v("a\n\tb\n"), Value::from("a b"));
    }

    /// An indented comment below a root value ended the read with an error.
    // rivet: verifies REQ-346
    #[test]
    fn a_comment_may_follow_the_root_value() {
        for (src, want) in [
            ("1\n  # c\n", "1"),
            ("[1]\n  # c\n\n # d\n", "[1]"),
            ("\"a\"\n # c", "a"),
            ("a: 1\n  # c\n...\n  # d\n", "{a: 1}"),
        ] {
            let got: Value = from_str(src).unwrap();
            assert_eq!(got, from_str::<Value>(want).unwrap(), "{src:?}");
        }
    }

    /// The root node may carry an anchor on a line before it, and an anchor
    /// with no node after it names an empty one: `&x` read as `{}`.
    // rivet: verifies REQ-346
    #[test]
    fn an_anchor_before_the_root_node() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("&x\n"), Value::Null);
        assert_eq!(v("--- &x # c\n...\n"), Value::Null);
        assert_eq!(v("--- &x\na: 1\nb: 2\n"), v("{a: 1, b: 2}\n"));
        assert_eq!(v("&x\n- 1\n- 2\n"), v("[1, 2]\n"));
        assert_eq!(v("&x\ntext\nmore\n"), Value::from("text more"));
        assert_eq!(v("&x\n[1]\n"), v("[1]\n"));
        assert_eq!(v("&x\n|\n t\n"), Value::from("t\n"));
        assert!(from_str::<Value>("&x\n a: 1\nb: 2\n").is_err());
    }

    /// `[e, &x]` lost its second item, and of two anchors on one node the
    /// second was dropped.
    // rivet: verifies REQ-346
    #[test]
    fn anchors_with_nothing_to_name_are_refused() {
        for src in ["[e, &x]\n", "[&x]\n", "[e, &x , f]\n"] {
            assert!(err(src).contains("anchor"), "{src:?}: {}", err(src));
        }
        for src in [
            "k: &o\n  &p 2\n",
            "- &o\n  &p 2\n",
            "&o\n&p 2\n",
            "k: &o &p 2\n",
        ] {
            assert!(from_str::<Value>(src).is_err(), "{src:?} was read");
        }
        // The second one names the key.
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("k: &o\n  &p a: 2\nz: *p\n")["z"], Value::from("a"));
        assert_eq!(v("k: &o\n  &p a: 2\nz: *o\n")["z"], v("{a: 2}\n"));
    }

    /// A quote inside a plain scalar is text, so ` #` after one starts a
    /// comment. On a wrapped line rivet kept it as if quoted, where every
    /// other parser cuts the value: refused, since neither can be meant.
    // rivet: verifies REQ-346
    #[test]
    fn a_quote_does_not_hide_a_comment_on_a_wrapped_line() {
        for src in [
            "k: see\n  \"issue #3\" now\n",
            "- see\n  'issue #3'\n",
            "see\n\"issue\t#3\"\n",
        ] {
            assert!(
                err(src).starts_with("a quote inside a plain scalar"),
                "{src:?}: {}",
                err(src)
            );
        }
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(
            v("k: see\n  \"issue#3\" now\n")["k"],
            Value::from("see \"issue#3\" now")
        );
        assert_eq!(v("k: a\n  \"x\n  y\" z\n")["k"], Value::from("a \"x y\" z"));
        assert_eq!(v("k: a\n  'x\n\n   y'\n")["k"], Value::from("a 'x\ny'"));
    }

    /// Indicators that start no plain scalar, alone or before white space.
    // rivet: verifies REQ-346
    #[test]
    fn lone_indicators_are_no_text() {
        for src in [
            "k: *\n", "k: &\n", "k: & b\n", "- * b\n", "[*]\n", "* a: 1\n",
        ] {
            assert!(err(src).contains("cannot start a plain scalar"), "{src:?}");
        }
        for src in ["?\n\n- a\n", "k: ?\n  b\n", "?\n\nb\n"] {
            assert!(
                err(src).starts_with("explicit keys"),
                "{src:?}: {}",
                err(src)
            );
        }
        for src in ["k: | -\n  t\n", "k: > -\n  t\n", "k: |\t2\n  t\n"] {
            assert!(
                err(src).starts_with("invalid block scalar header"),
                "{src:?}"
            );
        }
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("k: 2 * 3 & 4 ? 5\n")["k"], Value::from("2 * 3 & 4 ? 5"));
        assert_eq!(v("k: a\n  * b\n  & c\n")["k"], Value::from("a * b & c"));
        assert_eq!(v("k: |-  # c\n  t\n")["k"], Value::from("t"));
    }

    /// White space around flow entries: a comment ends a plain scalar, a key
    /// without a value may be followed by a line break.
    // rivet: verifies REQ-346
    #[test]
    fn flow_entries_and_line_breaks() {
        for src in ["[a # c\n b]\n", "[w\n#\n2]\n"] {
            assert!(
                err(src).starts_with("a comment ends a plain scalar"),
                "{src:?}: {}",
                err(src)
            );
        }
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("{a\n, b: 1}\n"), v("{a: null, b: 1}\n"));
        assert_eq!(v("{a # c\n}\n"), v("{a: null}\n"));
        assert_eq!(v("[a # c\n , b]\n"), v("[a, b]\n"));
        assert!(from_str::<Value>("{a\n b: 1}\n").is_err());
    }

    /// Tabs separate, they do not indent (§6.1, §6.2). `k:` then a tab was
    /// refused; a node indented by a tab only was read.
    // rivet: verifies REQ-346
    #[test]
    fn tabs_separate_and_do_not_indent() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("k:\tb\nj:\t'c'\n"), v("{k: b, j: c}\n"));
        assert_eq!(v("k:\t\n  a: 1\n")["k"], v("{a: 1}\n"));
        assert_eq!(v("{k:\tb}\n")["k"], Value::from("b"));
        assert_eq!(v("-\ta\n")[0], Value::from("a"));
        assert_eq!(v("k:\n \ta\n")["k"], Value::from("a"));
        assert!(from_str::<Value>("k: a:\tb\n").is_err());
        for src in ["k:\n\ta\n", "-\n\ta\n", "k:\n\t[a]\n", "-\t- a\n"] {
            assert!(err(src).starts_with("a tab in indentation"), "{src:?}");
        }
    }

    // The next five hold what an independent check of the comparison found.

    /// A bracket at the start of a wrapped line is text. The lexer took it
    /// for an open flow collection and read the rest of the file as inside
    /// one: quotes hid a ` #`, and keys holding brackets were refused.
    // rivet: verifies REQ-346
    #[test]
    fn a_bracket_in_wrapped_text_opens_nothing() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        for (src, want) in [
            ("k: a\n  [b\nj: c['d #e']\n", "c['d"),
            ("k: see\n  [note\nj: a, 'b #3'\n", "a, 'b"),
            ("k:\n  see\n  {note\nj: a, 'b #3'\n", "a, 'b"),
            ("k: a\n  - [b\nj: a, 'b #3'\n", "a, 'b"),
            ("k: a\n\n  [b\nj: a, 'b #3'\n", "a, 'b"),
        ] {
            assert_eq!(v(src)["j"], Value::from(want), "{src:?}");
        }
        assert_eq!(
            v("- # c\n  |\n  [x\n- a, 'b #3'\n")[1],
            Value::from("a, 'b")
        );
        assert_eq!(v("- a\n  [b\n- c, 'd #e'\n")[1], Value::from("c, 'd"));
        assert_eq!(v("a\n[b\nc, 'd #e'\n"), Value::from("a [b c, 'd"));
        assert_eq!(v("k: a\n  [b\nc{d: 1\n")["c{d"], Value::from(1u64));
        assert_eq!(
            v("t: in\n  [0, 1) x\nrun: a[\"b\":c]\n")["run"],
            Value::from("a[\"b\":c]")
        );
        assert_eq!(v("- &z |\n  [a\n- b,c: 1\n")[1]["b,c"], Value::from(1u64));
        // Real collections right after a plain value still open.
        for src in [
            "a: x\nb: [1, 2]\n",
            "b:\n  - x\n  - 2\na: 1\n",
            "- a: x\n  b: [1, 2]\n",
            "- x\n- b: [1, 2]\n",
            "k:\n- x\n- b: [1, 2]\n",
            "- - x\n  - b: [1, 2]\n",
        ] {
            let text = format!("{:?}", v(src));
            assert!(text.contains("Number(2)"), "{src:?}: {text}");
        }
    }

    /// An alias names the last anchor of that name before it (§7.1). An outer
    /// node was recorded after the nodes inside it and won over them; inside
    /// the node it names, an alias has no finite value.
    // rivet: verifies REQ-346
    #[test]
    fn a_reused_anchor_name_means_the_last_one_before_the_alias() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("a: &n\n  b: &n x\nc: *n\n")["c"], Value::from("x"));
        assert_eq!(v("a: &n [1, &n x]\nc: *n\n")["c"], Value::from("x"));
        assert_eq!(v("[&n [&n x], *n]\n")[1], Value::from("x"));
        assert_eq!(v("a: &n 1\nb: &n 2\nc: *n\n")["c"], Value::from(2u64));
        for src in [
            "a: &m x\nb: &m\n  c: *m\n",
            "b: &m\n  c: *m\n",
            "[&m x, &m [*m]]\n",
            "- &m [*m]\n",
        ] {
            assert!(
                err(src).contains("inside the node"),
                "{src:?}: {}",
                err(src)
            );
        }
    }

    /// An escape names a Unicode character; a surrogate half or a number past
    /// U+10FFFF names none, and was kept as its letters.
    // rivet: verifies REQ-346
    #[test]
    fn escapes_that_name_no_character_are_refused() {
        for src in [
            "a: \"\\ud83d\\ude00\"\n",
            "a: \"\\ud800\"\n",
            "a: \"\\U00110000\"\n",
        ] {
            let e = err(src);
            assert!(e.contains("names no Unicode character"), "{src:?}: {e}");
            assert!(e.ends_with("line 1 column 5"), "{src:?}: {e}");
        }
        let v: Value = from_str("a: \"\\U0001F600\\ue000\"\n").unwrap();
        assert_eq!(v["a"], Value::from("\u{1f600}\u{e000}"));
    }

    /// A carriage return with no line feed is a line break in YAML (§5.4).
    /// Block scalars did not see it and lost their text, so it is refused.
    // rivet: verifies REQ-346
    #[test]
    fn a_lone_carriage_return_is_refused() {
        for src in [
            "a: |\r  x\r",
            "a: |\r  t\r\n  u\n",
            "- a\r- b\r",
            "# c\ra: 1\n",
            "a: \"x\ry\"\n",
            "a: 1\r",
        ] {
            assert!(err(src).starts_with("a carriage return"), "{src:?}");
        }
        let v: Value = from_str("a: |\r\n  x\r\nb: \"p\r\n  q\"\r\n").unwrap();
        assert_eq!(v["a"], Value::from("x\n"));
        assert_eq!(v["b"], Value::from("p q"));
    }

    // The next five hold what a second independent check found.

    /// `&name` names a node only in front of it (§6.9.2). Inside wrapped text
    /// it is text, but it was recorded as an anchor, so a later alias read
    /// the text around it.
    // rivet: verifies REQ-346
    #[test]
    fn an_ampersand_inside_wrapped_text_names_nothing() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("a: &b 1\nk: x\n  &b c\nj: *b\n")["j"], Value::from(1u64));
        assert_eq!(
            v("a: &b 1\nk: x\n  &b c\nj: *b\n")["k"],
            Value::from("x &b c")
        );
        assert_eq!(
            v("a: &x\n  k: foo\n    &x bar\nb: *x\n")["b"]["k"],
            Value::from("foo &x bar")
        );
        assert_eq!(v("- &b 1\n- x\n  &b c\n- *b\n")[2], Value::from(1u64));
        assert_eq!(v("a:\n  &b\n  x\nj: *b\n")["j"], Value::from("x"));
        assert_eq!(v("- &b\n  - 1\n- *b\n")[1][0], Value::from(1u64));
        for src in ["k: x\n  &b c\nj: *b\n", "- x\n  &b c\n- *b\n"] {
            assert!(err(src).contains("unknown anchor"), "{src:?}: {}", err(src));
        }
        // In a flow collection a wrapped line cannot start with one here.
        for src in ["[x\n &b c, *b]\n", "{k: x\n &b c, j: *b}\n"] {
            assert!(from_str::<Value>(src).is_err(), "{src:?}");
        }
    }

    /// An anchor's name may itself hold `&` and `*` (§6.9.2): only the first
    /// one is the indicator.
    // rivet: verifies REQ-346
    #[test]
    fn an_anchor_name_keeps_its_own_indicators() {
        let v: Value = from_str("- &a 1\n- &&a 2\n- *a\n- *&a\n- &*b 3\n- **b\n").unwrap();
        assert_eq!(v[2], Value::from(1u64));
        assert_eq!(v[3], Value::from(2u64));
        assert_eq!(v[5], Value::from(3u64));
    }

    /// The text of a top-level block scalar may start at column 0 (§8.1.1.1).
    /// Such text is refused; a line starting with `#` was taken for a comment
    /// and dropped.
    // rivet: verifies REQ-346
    #[test]
    fn top_level_block_text_at_column_0_is_never_dropped() {
        for src in [
            "--- |\n# title\n",
            "--- >\n\n# title\n",
            "|\n# title\n",
            "--- |\n# title\nabc\n",
            "--- |\nabc\n",
        ] {
            assert!(from_str::<Value>(src).is_err(), "{src:?}");
        }
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("--- |\n  a\n# c\n"), Value::from("a\n"));
        assert_eq!(v("k: |\n# c\nj: 1\n")["k"], Value::from(""));
        assert_eq!(v("--- |\n"), Value::from(""));
    }

    /// The lines of a quoted scalar are indented deeper than the key or `-`
    /// it belongs to (§7.3.1), not deeper than its own first line.
    // rivet: verifies REQ-346
    #[test]
    fn a_quoted_value_on_its_own_line_continues_at_its_column() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("k:\n  \"b\n  c\"\nj: 1\n")["k"], Value::from("b c"));
        assert_eq!(v("k:\n  'b\n\n  c'\nj: 1\n")["k"], Value::from("b\nc"));
        assert_eq!(v("k:\n    \"b\n  c\"\n")["k"], Value::from("b c"));
        assert_eq!(v("-\n  \"b\n  c\"\n- 1\n")[0], Value::from("b c"));
        assert_eq!(
            v("a:\n  k: # c\n    \"b\n    c\"\n")["a"]["k"],
            Value::from("b c")
        );
        // Not deeper than the key: still open.
        for src in [
            "a:\n  k:\n    \"b\n  c\"\n",
            "k:\n  \"b\nc\"\n",
            "\"a\nb\"\n",
        ] {
            assert!(from_str::<Value>(src).is_err(), "{src:?}");
        }
        // Quotes in block text and in wrapped text are text.
        assert_eq!(
            v("k: |\n  \"b\n  c\nj: \"d\"\n")["k"],
            Value::from("\"b\nc\n")
        );
    }

    /// An anchor and its aliases hold one node. Each of up to 128 nested
    /// anchors kept a copy of everything below it, outside the caps.
    // rivet: verifies REQ-346
    #[test]
    fn anchors_and_aliases_share_their_node() {
        use super::{Lines, Node, build};
        use std::rc::Rc;
        let src = "- &a [&b [x]]\n- *a\n- *b\n";
        let node = build(src, &Lines::new(src)).unwrap().unwrap();
        let items = |n: &Node| {
            let super::Kind::Seq(items) = &*n.kind else {
                return Vec::new();
            };
            items.clone()
        };
        let top = items(&node);
        assert!(Rc::ptr_eq(&top[0].kind, &top[1].kind));
        assert!(Rc::ptr_eq(&items(&top[0])[0].kind, &top[2].kind));
    }

    /// Aliases may copy a bounded amount of text. Only nodes were counted.
    // rivet: verifies REQ-346
    #[test]
    #[cfg_attr(miri, ignore)] // size-bound, safe code only
    fn alias_expansion_is_bounded_in_bytes_too() {
        let text = "y".repeat(1_000_000);
        let copies = |n: usize| format!("a: &x {text}\nb: [{}]\n", vec!["*x"; n].join(", "));
        assert!(from_str::<Value>(&copies(16)).is_ok());
        let e = err(&copies(17));
        assert!(
            e.contains("`*x` repeat more than 16000000 bytes of text"),
            "{e}"
        );
        assert!(e.contains("split the file at line 2 column"), "{e}");
        let nested = format!(
            "a: &x {{k: [{text}]}}\nb: [{}]\n",
            vec!["*x"; 17].join(", ")
        );
        assert!(err(&nested).contains("repetition limit exceeded"));
    }

    /// A single-pair flow sequence entry is a one-entry mapping, and an
    /// integer outside i64/u64 is an error that says so (#1259).
    // rivet: verifies REQ-346
    #[test]
    fn flow_pairs_read_and_big_integers_are_out_of_range() {
        let v = |src: &str| from_str::<Value>(src).unwrap();
        let err = |src: &str| from_str::<Value>(src).unwrap_err().to_string();
        let pair = |k: &str, val: Value| {
            let mut m = crate::Mapping::new();
            m.insert(Value::from(k), val);
            Value::Mapping(m)
        };
        assert_eq!(v("- [ a: 1 ]\n")[0][0], pair("a", Value::from(1u64)));
        let s = v("[a: 1, b, c: [x]]\n");
        assert_eq!(s[0], pair("a", Value::from(1u64)));
        assert_eq!(s[1], Value::from("b"));
        assert_eq!(s[2], pair("c", v("[x]\n")));
        assert_eq!(v("[\"a\":1]\n")[0], pair("a", Value::from(1u64)));
        assert_eq!(v("[a: ]\n")[0], pair("a", Value::Null));
        assert_eq!(v("[a: x\n  y]\n")[0], pair("a", Value::from("x y")));
        // Spaces before the `:`, and a flow mapping as the value.
        assert_eq!(v("[a : 1]\n")[0], pair("a", Value::from(1u64)));
        assert_eq!(v("[a: {b: 1, c: 2}]\n")[0], pair("a", v("{b: 1, c: 2}\n")));
        // A quoted value ends at its closing quote, so the text after it is
        // never dropped; only a plain value folds onto the next line.
        // Text after the quote with no `,` is an error, as in libyaml; it
        // read as a second item before #1380.
        assert!(err("[a: \"q\"\n  b]\n").starts_with("expected ',' or ']'"));
        assert!(err("[a: 'q' b]\n").starts_with("expected ',' or ']'"));
        // The value may start on a later line, after a comment (§6.7);
        // libyaml reads these the same way.
        assert_eq!(v("[a:\n  c]\n")[0], pair("a", Value::from("c")));
        assert_eq!(v("[a: # note\n  c]\n")[0], pair("a", Value::from("c")));
        assert_eq!(v("[a:\n  , b]\n")[0], pair("a", Value::Null));
        // An alias value does not fold the next line into itself, and the
        // line after it needs a `,` (#1380).
        assert!(err("[&x a, b: *x\n  c]\n").starts_with("expected ',' or ']'"));
        assert_eq!(v("[&x a, b: *x,\n  c]\n")[2], Value::from("c"));
        assert_eq!(v("[a:1]\n")[0], Value::from("a:1"));
        assert_eq!(v("[http://x.y]\n")[0], Value::from("http://x.y"));
        // The key is implicit, so it is on one line (§7.4.2).
        for src in ["[a\n b: 1]\n", "[a, b\n c: 1]\n"] {
            let e = err(src);
            assert!(e.contains("must be on a single line"), "{src:?}: {e}");
        }

        let range = "is out of range: a YAML value holds -2^63 to 2^64-1";
        for (src, at) in [
            ("big: 18446744073709551616\n", "line 1 column 6"),
            ("big: -9223372036854775809\n", "line 1 column 6"),
            (
                "big: 1000000000000000000000000000000000000000\n",
                "line 1 column 6",
            ),
            (
                "big: 0x1FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF\n",
                "line 1 column 6",
            ),
        ] {
            let e = err(src);
            assert!(e.contains(range) && e.ends_with(at), "{src:?}: {e}");
        }
        assert_eq!(v("18446744073709551615\n"), Value::from(u64::MAX));
        assert_eq!(v("-9223372036854775808\n"), Value::from(i64::MIN));
        assert_eq!(v("1.0e39\n"), Value::from(1.0e39));
        // A typed 128-bit target still reads what fits it.
        assert_eq!(
            from_str::<u128>("18446744073709551616\n").unwrap(),
            1u128 << 64
        );
        // Such a string is written quoted, so it reads back as text.
        let big = Value::from("0x1FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF");
        assert_eq!(v(&crate::to_string(&big).unwrap()), big);
    }

    /// An explicit key (`? a`) in a flow collection is refused like the
    /// block form, not read as the text `? a` (#1254).
    // rivet: verifies REQ-346
    #[test]
    fn explicit_keys_in_flow_collections_are_refused() {
        let msg = "explicit keys (`? key`) are not supported";
        for (src, at) in [
            ("{? a}\n", "line 1 column 2"),
            ("{? a : b}\n", "line 1 column 2"),
            ("[? a]\n", "line 1 column 2"),
            ("k: {x: 1, ? a}\n", "line 1 column 11"),
        ] {
            let e = from_str::<Value>(src).unwrap_err().to_string();
            assert!(e.contains(msg) && e.ends_with(at), "{src:?}: {e}");
        }
        let v = |src: &str| from_str::<Value>(src).unwrap();
        assert_eq!(v("{?a: 1}\n")["?a"], Value::from(1u64));
        assert_eq!(v("k: ?x\n")["k"], Value::from("?x"));
        assert_eq!(v("k: '? a'\n")["k"], Value::from("? a"));
    }

    /// fable044 review reproducer: in `[&x a: 1, *x]` the anchor is on the
    /// key `a` (YAML 1.2 7.4.2, ns-flow-pair), so `*x` is `a`, not the
    /// one-pair mapping (libyaml reads `[{a: 1}, a]`).
    // rivet: verifies REQ-433
    #[test]
    fn fable044_an_anchor_before_a_flow_pair_names_its_key() {
        let seq: Value = from_str("[&x a: 1, *x]\n").unwrap();
        assert_eq!(seq[0]["a"], Value::from(1u64));
        assert_eq!(seq[1], Value::from("a"), "alias resolved to {:?}", seq[1]);
    }

    /// A comment needs white space or a line start before its `#` (YAML 1.2
    /// §6.6). On a wrapped line of plain text, a `#` right after one of these
    /// was read as a comment, so `[#12](url)` cut the value at the `[` without
    /// an error. The values are what libyaml reads.
    // rivet: verifies REQ-346
    #[test]
    fn a_hash_with_no_space_before_it_is_text_on_a_wrapped_line() {
        for before in ["[", "]", "{", "}", "|", ">", ",", "[1]", "\"q\"", "'q'"] {
            for tail in ["12 for more", "12:] more", "12](u) for more"] {
                let want = Value::from(format!("see {before}#{tail}"));
                let src = format!("a: see\n  {before}#{tail}\nb: c\n");
                let v: Value = from_str(&src).unwrap();
                assert_eq!((&v["a"], &v["b"]), (&want, &Value::from("c")), "{src:?}");
                let src = format!("a:\n  - see\n    {before}#{tail}\nb: c\n");
                let v: Value = from_str(&src).unwrap();
                assert_eq!((&v["a"][0], &v["b"]), (&want, &Value::from("c")), "{src:?}");
            }
            // After a space it stays a comment.
            let src = format!("a: see\n  {before} #12 for more\nb: c\n");
            let v: Value = from_str(&src).unwrap();
            let want = Value::from(format!("see {before}"));
            assert_eq!((&v["a"], &v["b"]), (&want, &Value::from("c")), "{src:?}");
        }
        // Not at the start of the line, in a value of one line or more. 0.44.0
        // cut these at the `#` as well.
        for text in [
            "x,#4 z",
            "x[b,#4] z",
            "x]#4 z",
            "x}#4 z",
            "ldr [ip],[ip,#4]",
        ] {
            let v: Value = from_str(&format!("a: {text}\nb: c\n")).unwrap();
            assert_eq!((&v["a"], &v["b"]), (&Value::from(text), &Value::from("c")));
            let v: Value = from_str(&format!("a: {text}\n  more\nb: c\n")).unwrap();
            let want = Value::from(format!("{text} more"));
            assert_eq!((&v["a"], &v["b"]), (&want, &Value::from("c")));
        }
        for src in [
            "a: b #c\n",
            "a: b\t#c\n",
            "#c\na: b\n",
            "a: b\n  #c\n",
            "a: 'b' #c\n",
        ] {
            let v: Value = from_str(src).unwrap();
            assert_eq!(v["a"], Value::from("b"), "{src:?}");
        }
    }

    /// A bracket in the text of one value does not reach the next value.
    // rivet: verifies REQ-346
    #[test]
    fn a_bracket_in_text_opens_no_collection() {
        for (src, a, b) in [
            ("a: |\n  ]#a: [b\nb: a:,b\n", "]#a: [b\n", "a:,b"),
            ("a: |\n  y: [b\nb: a:,b\n", "y: [b\n", "a:,b"),
            ("a: >\n  [#1\nb: see a:] x\n", "[#1\n", "see a:] x"),
            ("a: see\n  [#1\nb: a:,b\n", "see [#1", "a:,b"),
        ] {
            let v: Value = from_str(src).unwrap();
            assert_eq!(
                (&v["a"], &v["b"]),
                (&Value::from(a), &Value::from(b)),
                "{src:?}"
            );
        }
    }

    /// A comment after `|+` belongs to the header. In a nested mapping the text
    /// was lost without an error, or the next line was refused.
    // rivet: verifies REQ-346
    #[test]
    fn a_comment_after_a_block_scalar_indicator_ends_the_header() {
        for (head, text) in [("|+", "# x\n# y\n"), ("|-", "# x\n# y"), (">2-", "# x # y")] {
            let src = format!("k:\n  a: {head} # c\n    # x\n    # y\n  b: 1\n");
            let v: Value = from_str(&src).unwrap();
            assert_eq!(
                (&v["k"]["a"], &v["k"]["b"]),
                (&Value::from(text), &Value::from(1u64))
            );
        }
        // Trailing white space alone did the same.
        for (head, text) in [
            ("|-      ", "# x\n# y"),
            (">+\t", "# x # y\n"),
            ("|2-   ", "# x\n# y"),
        ] {
            for eol in ["\n", "\r\n"] {
                let src = format!("k:\n  a: {head}\n    # x\n    # y\n  b: 1\n").replace('\n', eol);
                let v: Value = from_str(&src).unwrap();
                assert_eq!(v["k"]["a"].as_str(), Some(text), "{src:?}");
            }
        }
        let v: Value = from_str("a: |-   \n  x\n").unwrap();
        assert_eq!(v["a"], Value::from("x"));
        let v: Value = from_str("a: |-  ").unwrap();
        assert_eq!(v["a"], Value::from(""));
        let v: Value = from_str("a: |- #c\n    #no\n  # {\nb: 1\n").unwrap();
        assert_eq!(
            (&v["a"], &v["b"]),
            (&Value::from("#no"), &Value::from(1u64))
        );
    }

    /// Where the text of a value ends: `---x` is no document marker, and a tab
    /// may follow the `-` of an entry.
    // rivet: verifies REQ-346
    #[test]
    fn the_end_of_a_wrapped_value_is_found() {
        for line in ["---x", "...x"] {
            let v: Value = from_str(&format!("see\n{line}\n[#12] y\n")).unwrap();
            assert_eq!(v, Value::from(format!("see {line} [#12] y")));
        }
        let v: Value = from_str("-\ta: x\n  b: [c, d]\n").unwrap();
        assert_eq!(
            (&v[0]["a"], &v[0]["b"][1]),
            (&Value::from("x"), &Value::from("d"))
        );
    }
}
