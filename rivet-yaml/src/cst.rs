//! Rowan-based lossless YAML CST parser.
//!
//! Parses the subset of YAML used by rivet artifact files: block mappings,
//! block sequences, flow sequences, flow mappings, scalars (plain, quoted, block), and
//! comments. Preserves all whitespace and comments for round-tripping.
//!
//! Does NOT handle: anchors/aliases, tags, complex keys,
//! multi-document streams, or merge keys. These produce Error nodes.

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

use rowan::GreenNodeBuilder;

// ── Syntax kinds ────────────────────────────────────────────────────────

/// Token and node kinds for the YAML CST.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum SyntaxKind {
    // ── Tokens ──────────────────────────────────────────────────────
    /// Spaces or tabs (never spans a newline).
    Whitespace = 0,
    /// A single `\n` or `\r\n`.
    Newline,
    /// `# comment text` through end of line.
    Comment,
    /// `-` (sequence item indicator).
    Dash,
    /// `:` (key-value separator).
    Colon,
    /// `,`
    Comma,
    /// `[`
    LBracket,
    /// `]`
    RBracket,
    /// `{`
    LBrace,
    /// `}`
    RBrace,
    /// `|` (literal block scalar indicator).
    Pipe,
    /// `>` (folded block scalar indicator).
    Gt,
    /// Unquoted scalar text (may contain spaces, stops at `:`, `#`, newline).
    PlainScalar,
    /// `'single quoted'` including the quotes.
    SingleQuotedScalar,
    /// `"double quoted"` including the quotes.
    DoubleQuotedScalar,
    /// A continuation line of a block scalar (indented text after `|` or `>`).
    BlockScalarLine,
    /// `---` document start marker.
    DirectiveMarker,
    /// `...` document end marker.
    DocumentEnd,

    // ── Composite nodes ─────────────────────────────────────────────
    /// Root of the tree.
    Root,
    /// A block mapping (sequence of key-value pairs at the same indent).
    Mapping,
    /// A single `key: value` pair.
    MappingEntry,
    /// The key portion of a mapping entry.
    Key,
    /// The value portion of a mapping entry.
    Value,
    /// A block sequence (`- item` lines at the same indent).
    Sequence,
    /// A single `- item`.
    SequenceItem,
    /// A flow sequence `[a, b, c]`.
    FlowSequence,
    /// A `|` or `>` block scalar with continuation lines.
    BlockScalar,

    /// `&name` before a node: the node is recorded under that name.
    Anchor,
    /// `*name`: the node recorded under that name, repeated here.
    Alias,

    // ── Error recovery ──────────────────────────────────────────────
    /// A span the parser could not interpret.
    Error,
}

impl From<SyntaxKind> for rowan::SyntaxKind {
    fn from(kind: SyntaxKind) -> Self {
        Self(kind as u16)
    }
}

/// Every `SyntaxKind`, indexed by its discriminant.
const SYNTAX_KINDS: [SyntaxKind; SyntaxKind::Error as usize + 1] = {
    use SyntaxKind::*;
    [
        Whitespace,
        Newline,
        Comment,
        Dash,
        Colon,
        Comma,
        LBracket,
        RBracket,
        LBrace,
        RBrace,
        Pipe,
        Gt,
        PlainScalar,
        SingleQuotedScalar,
        DoubleQuotedScalar,
        BlockScalarLine,
        DirectiveMarker,
        DocumentEnd,
        Root,
        Mapping,
        MappingEntry,
        Key,
        Value,
        Sequence,
        SequenceItem,
        FlowSequence,
        BlockScalar,
        Anchor,
        Alias,
        Error,
    ]
};

// ── Language definition ─────────────────────────────────────────────────

/// Rowan language tag for YAML.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum YamlLanguage {}

impl rowan::Language for YamlLanguage {
    type Kind = SyntaxKind;

    fn kind_from_raw(raw: rowan::SyntaxKind) -> SyntaxKind {
        // A table lookup rather than a transmute: rivet-yaml forbids unsafe
        // code. `syntax_kind_table_matches_discriminants` pins the table to
        // the enum, so a new variant out of place fails a test, not memory.
        match SYNTAX_KINDS.get(usize::from(raw.0)) {
            Some(kind) => *kind,
            None => panic!("raw syntax kind {} is out of range", raw.0),
        }
    }

    fn kind_to_raw(kind: SyntaxKind) -> rowan::SyntaxKind {
        kind.into()
    }
}

/// Convenience alias.
pub type SyntaxNode = rowan::SyntaxNode<YamlLanguage>;

// ── Lexer ───────────────────────────────────────────────────────────────

/// A single token produced by the lexer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token<'src> {
    pub kind: SyntaxKind,
    pub text: &'src str,
}

/// Lex a YAML source string into tokens.
///
/// Every byte of the input is accounted for (whitespace and comments are kept).
pub fn lex(source: &str) -> Vec<Token<'_>> {
    lex_with_hints(source).0
}

/// [`lex`], plus a precise diagnosis for each double-quoted scalar that did
/// not close because a continuation line was under-indented. The lexer itself
/// never fails: such a quote falls back to a plain scalar, and the parser then
/// trips over the left-over line with a message about mapping keys. These
/// hints are not errors on their own (see [`parse`]).
fn lex_with_hints(source: &str) -> (Vec<Token<'_>>, Vec<ParseError>) {
    let mut hints = Vec::new();
    let mut tokens = Vec::new();
    // Open `[`/`{` minus closed. Brackets are tokens only in node position
    // or as the bytes that end a plain scalar, so a `}` in `{{ x }}:y` text
    // can only lower it, never raise it.
    let mut flow_depth = 0usize;
    // End of the block scalar body or wrapped plain scalar the lexer is in: a
    // bracket there is text and opens no flow collection.
    let mut body_end = 0usize;
    let bytes = source.as_bytes();
    let mut line = QuoteLine::default();
    let mut pos = 0;

    while pos < bytes.len() {
        let start = pos;
        let b = bytes[pos];
        // Inside `[`/`{`: the flow indicators end a plain scalar there, and
        // only there (YAML 1.2 §7.3.3).
        let in_flow = flow_depth > 0;

        match b {
            // Newline
            b'\n' => {
                pos += 1;
                tokens.push(Token {
                    kind: SyntaxKind::Newline,
                    text: &source[start..pos],
                });
            }
            b'\r' => {
                pos += 1;
                if pos < bytes.len() && bytes[pos] == b'\n' {
                    pos += 1;
                }
                tokens.push(Token {
                    kind: SyntaxKind::Newline,
                    text: &source[start..pos],
                });
            }
            // Whitespace (spaces/tabs, not newlines)
            b' ' | b'\t' => {
                while pos < bytes.len() && (bytes[pos] == b' ' || bytes[pos] == b'\t') {
                    pos += 1;
                }
                tokens.push(Token {
                    kind: SyntaxKind::Whitespace,
                    text: &source[start..pos],
                });
            }
            // Comment. It needs white space (or a line start) before it
            // (YAML 1.2 §6.6): in `[note]#3` the `#` is text, and taking
            // it as a comment dropped the rest of a wrapped line.
            b'#' if pos == 0 || matches!(bytes[pos - 1], b' ' | b'\t' | b'\n' | b'\r') => {
                while pos < bytes.len() && bytes[pos] != b'\n' && bytes[pos] != b'\r' {
                    pos += 1;
                }
                tokens.push(Token {
                    kind: SyntaxKind::Comment,
                    text: &source[start..pos],
                });
            }
            // Dash: could be `---` (directive marker), `- ` (sequence item), or plain scalar
            b'-' => {
                if at_line_start(bytes, pos)
                    && pos + 2 < bytes.len()
                    && bytes[pos + 1] == b'-'
                    && bytes[pos + 2] == b'-'
                {
                    // Check it's `---` at start of line or followed by whitespace/newline/EOF
                    let after = pos + 3;
                    if after >= bytes.len()
                        || bytes[after] == b'\n'
                        || bytes[after] == b'\r'
                        || bytes[after] == b' '
                        || bytes[after] == b'\t'
                    {
                        pos += 3;
                        tokens.push(Token {
                            kind: SyntaxKind::DirectiveMarker,
                            text: &source[start..pos],
                        });
                        continue;
                    }
                }
                // `- ` or `-\n` = sequence indicator
                if pos + 1 >= bytes.len()
                    || bytes[pos + 1] == b' '
                    || bytes[pos + 1] == b'\t'
                    || bytes[pos + 1] == b'\n'
                    || bytes[pos + 1] == b'\r'
                {
                    pos += 1;
                    tokens.push(Token {
                        kind: SyntaxKind::Dash,
                        text: &source[start..pos],
                    });
                } else {
                    // Part of a plain scalar (e.g., `- ` is NOT this, but `-foo` is)
                    pos = lex_plain_scalar(source, bytes, pos, in_flow);
                    tokens.push(Token {
                        kind: SyntaxKind::PlainScalar,
                        text: &source[start..pos],
                    });
                }
            }
            // Colon: only a separator when followed by space, newline, or EOF
            b':' => {
                // Inside a flow collection, after a JSON-like node (a quoted
                // scalar, `]` or `}`), `:` is the value indicator even with no
                // space after it (YAML 1.2 §7.4, c-ns-flow-map-adjacent-value):
                // `{"a":1}` is a mapping. Lexed as text, `["a":1]` read as
                // `["a", ":1"]` and `{"a":1}` failed (#1259).
                // Spaces may separate the key from its `:` (`{"a" :1}`).
                let after_json_node = tokens
                    .iter()
                    .rev()
                    .find(|t| t.kind != SyntaxKind::Whitespace)
                    .is_some_and(|t: &Token| {
                        matches!(
                            t.kind,
                            SyntaxKind::SingleQuotedScalar
                                | SyntaxKind::DoubleQuotedScalar
                                | SyntaxKind::RBracket
                                | SyntaxKind::RBrace
                        )
                    });
                if (in_flow
                    && (after_json_node || matches!(bytes.get(pos + 1), Some(b',' | b']' | b'}'))))
                    || pos + 1 >= bytes.len()
                    || bytes[pos + 1] == b' '
                    || bytes[pos + 1] == b'\t'
                    || bytes[pos + 1] == b'\n'
                    || bytes[pos + 1] == b'\r'
                {
                    pos += 1;
                    tokens.push(Token {
                        kind: SyntaxKind::Colon,
                        text: &source[start..pos],
                    });
                } else {
                    // Part of plain scalar (e.g., `http://example.com`)
                    pos = lex_plain_scalar(source, bytes, pos, in_flow);
                    tokens.push(Token {
                        kind: SyntaxKind::PlainScalar,
                        text: &source[start..pos],
                    });
                }
            }
            b',' => {
                pos += 1;
                tokens.push(Token {
                    kind: SyntaxKind::Comma,
                    text: &source[start..pos],
                });
            }
            b'[' => {
                pos += 1;
                tokens.push(Token {
                    kind: SyntaxKind::LBracket,
                    text: &source[start..pos],
                });
                flow_depth += usize::from(start >= body_end);
            }
            b']' => {
                pos += 1;
                tokens.push(Token {
                    kind: SyntaxKind::RBracket,
                    text: &source[start..pos],
                });
                flow_depth = flow_depth.saturating_sub(1);
            }
            // `{` and `}` mirror `[` and `]` exactly: unconditional single-byte
            // tokens. `}` already terminated a plain scalar before this and so
            // arrived as a one-byte PlainScalar; giving it a kind changes its
            // label, not where it splits. `{` did not terminate one, so
            // `lex_plain_scalar` gains it as a break byte below — that is the
            // only lexing boundary this change moves.
            b'{' => {
                pos += 1;
                tokens.push(Token {
                    kind: SyntaxKind::LBrace,
                    text: &source[start..pos],
                });
                flow_depth += usize::from(start >= body_end);
            }
            b'}' => {
                pos += 1;
                tokens.push(Token {
                    kind: SyntaxKind::RBrace,
                    text: &source[start..pos],
                });
                flow_depth = flow_depth.saturating_sub(1);
            }
            b'|' => {
                pos += 1;
                if !in_flow && start >= body_end {
                    body_end = block_scalar_body_end(bytes, start);
                }
                tokens.push(Token {
                    kind: SyntaxKind::Pipe,
                    text: &source[start..pos],
                });
            }
            b'>' => {
                pos += 1;
                if !in_flow && start >= body_end {
                    body_end = block_scalar_body_end(bytes, start);
                }
                tokens.push(Token {
                    kind: SyntaxKind::Gt,
                    text: &source[start..pos],
                });
            }
            // Document end marker
            // Only at the start of a line and followed by a break, space or
            // the end: `title: ...` is a value, and reading it as the end of
            // the document dropped everything after it.
            b'.' if at_line_start(bytes, pos)
                && pos + 2 < bytes.len()
                && bytes[pos + 1] == b'.'
                && bytes[pos + 2] == b'.'
                && matches!(
                    bytes.get(pos + 3),
                    None | Some(b' ' | b'\t' | b'\n' | b'\r')
                ) =>
            {
                pos += 3;
                tokens.push(Token {
                    kind: SyntaxKind::DocumentEnd,
                    text: &source[start..pos],
                });
            }
            // Quoted scalars. They may span lines (REQ-364), under the
            // continuation rule in `scan_quoted_scalar`; one that does not
            // close under that rule is a plain scalar ending at the line, which
            // is what an apostrophe in prose (`Rivet's`, `don't`) needs.
            b'\'' | b'"' => {
                let kind = if b == b'\'' {
                    SyntaxKind::SingleQuotedScalar
                } else {
                    SyntaxKind::DoubleQuotedScalar
                };
                line.advance(bytes, start);
                // Deeper than the key or `-` it belongs to. That is the
                // line's own column unless the quote is first on its line; in
                // text and at the top level the line's column stays the bound.
                let open_indent = if line.in_indent && !in_flow && start >= body_end {
                    value_parent(bytes, start).unwrap_or(line.indent)
                } else {
                    line.indent
                };
                match scan_quoted_scalar(bytes, start, open_indent) {
                    Ok(end) => {
                        pos = end;
                        tokens.push(Token {
                            kind,
                            text: &source[start..pos],
                        });
                    }
                    Err(fail) => {
                        if let (
                            b'"',
                            QuoteFail::UnderIndented {
                                at,
                                indent,
                                open_indent,
                            },
                        ) = (b, fail)
                        {
                            hints.push(under_indented_hint(line.number, at, indent, open_indent));
                        }
                        pos = lex_plain_scalar(source, bytes, start, in_flow);
                        tokens.push(Token {
                            kind: SyntaxKind::PlainScalar,
                            text: &source[start..pos],
                        });
                    }
                }
            }
            // Anchor `&name` or alias `*name` at the start of a node (REQ-346).
            // The name runs to white space or a flow indicator. A lone `&` or
            // `*` is plain text, as is either one inside a scalar (`R&D`).
            b'&' | b'*' if bytes.get(pos + 1).is_some_and(|c| is_anchor_char(*c)) => {
                pos += 1;
                while bytes.get(pos).is_some_and(|c| is_anchor_char(*c)) {
                    pos += 1;
                }
                tokens.push(Token {
                    kind: if b == b'&' {
                        SyntaxKind::Anchor
                    } else {
                        SyntaxKind::Alias
                    },
                    text: &source[start..pos],
                });
            }
            // Plain scalar (anything else)
            _ => {
                pos = lex_plain_scalar(source, bytes, pos, in_flow);
                tokens.push(Token {
                    kind: SyntaxKind::PlainScalar,
                    text: &source[start..pos],
                });
            }
        }
        if !in_flow
            && start >= body_end
            && tokens.last().map(|t| t.kind) == Some(SyntaxKind::PlainScalar)
        {
            body_end = plain_text_end(bytes, start, pos);
        }
    }

    (tokens, hints)
}

/// The content indentation of the block scalar whose header (`|` or `>`) is
/// at `header` and whose body starts at `body`, inside a collection at column
/// `parent_indent` (see `Parser::parse_block_scalar`). Shared with
/// `cst_text::block_scalar_text`, so the tree and the text agree.
pub fn block_scalar_indent(src: &[u8], header: usize, body: usize, parent_indent: usize) -> usize {
    let header_line = src.get(header..body).unwrap_or(&[]);
    let explicit = header_line
        .iter()
        .skip(1)
        .take_while(|b| !matches!(b, b' ' | b'\t' | b'#' | b'\n' | b'\r'))
        .find(|b| b.is_ascii_digit() && **b != b'0')
        .map(|b| usize::from(b - b'0'));
    if let Some(n) = explicit {
        return parent_indent.saturating_add(n);
    }
    let mut indent = parent_indent.saturating_add(1);
    let mut pos = body;
    while pos < src.len() {
        let spaces = src[pos..].iter().take_while(|b| **b == b' ').count();
        indent = indent.max(spaces);
        let after = pos.saturating_add(spaces);
        match src.get(after) {
            Some(b'\n') => pos = after.saturating_add(1),
            Some(b'\r') if src.get(after.saturating_add(1)) == Some(&b'\n') => {
                pos = after.saturating_add(2);
            }
            _ => break,
        }
    }
    indent
}

/// Where the body of a block scalar whose `|` or `>` is at `at` ends, for the
/// lexer, which knows no enclosing collection: the body is every line that is
/// blank or indented deeper than the column of the header line's last key or
/// `- `. `at` itself when the rest of the line is not a header, so the `|` of
/// a wrapped line (`| a | b |`) starts none.
fn block_scalar_body_end(bytes: &[u8], at: usize) -> usize {
    let line_end = |from: usize| {
        bytes[from..]
            .iter()
            .position(|b| *b == b'\n')
            .map_or(bytes.len(), |i| from + i)
    };
    // Only as far as needed: many `|` on one line each looked at all of it.
    let header = &bytes[at + 1..];
    let indicators = header
        .iter()
        .take_while(|b| matches!(b, b'1'..=b'9' | b'+' | b'-'))
        .count();
    let rest = &header[indicators..];
    let blanks = rest
        .iter()
        .take_while(|b| matches!(b, b' ' | b'\t' | b'\r'))
        .count();
    if !(matches!(rest.get(blanks), None | Some(b'\n')) || blanks > 0 && rest[blanks] == b'#') {
        return at;
    }
    let mut end = line_end(at);
    let parent = value_parent(bytes, at).unwrap_or(0);
    while end < bytes.len() {
        let next = end + 1;
        let next_end = line_end(next);
        let line = &bytes[next..next_end];
        let spaces = line.iter().take_while(|b| **b == b' ').count();
        let blank = line[spaces..].iter().all(|b| *b == b'\r');
        if !blank && spaces <= parent {
            break;
        }
        end = next_end;
    }
    end
}

/// Where a plain scalar at `start..end` in block context ends, if it is a
/// value and not a key: the rest of its line and every line below that wraps
/// it, blank or indented deeper than the key or `-` it belongs to. A bracket
/// there is text.
fn plain_text_end(bytes: &[u8], start: usize, end: usize) -> usize {
    let after = bytes[end..]
        .iter()
        .position(|b| !matches!(b, b' ' | b'\t'))
        .map_or(bytes.len(), |i| end + i);
    if bytes.get(after) == Some(&b':')
        && matches!(
            bytes.get(after + 1),
            None | Some(b' ' | b'\t' | b'\n' | b'\r')
        )
    {
        return end;
    }
    let parent = value_parent(bytes, start);
    let line_end = |from: usize| {
        bytes[from..]
            .iter()
            .position(|b| *b == b'\n')
            .map_or(bytes.len(), |i| from + i)
    };
    let mut text_end = line_end(end);
    while text_end < bytes.len() {
        let next = text_end + 1;
        let next_end = line_end(next);
        let line = &bytes[next..next_end];
        let spaces = line.iter().take_while(|b| **b == b' ').count();
        let rest = line[spaces..].trim_ascii();
        let marker = (rest.starts_with(b"---") || rest.starts_with(b"..."))
            && matches!(rest.get(3), None | Some(b' ' | b'\t'));
        if rest.first() == Some(&b'#')
            || (!rest.is_empty() && parent.map_or(marker && spaces == 0, |column| spaces <= column))
        {
            break;
        }
        text_end = next_end;
    }
    text_end
}

/// The column of the key or `-` whose value the scalar at `at` is, as far as
/// the text above shows it; `None` for the root. A scalar alone on its line
/// belongs to the last line with content above it, past comments and lines of
/// one anchor.
fn value_parent(bytes: &[u8], at: usize) -> Option<usize> {
    let mut end = at;
    loop {
        let start = bytes[..end]
            .iter()
            .rposition(|b| matches!(b, b'\n' | b'\r'))
            .map_or(0, |i| i + 1);
        let line = bytes[start..end].trim_ascii_end();
        let marker = line.starts_with(b"---") && matches!(line.get(3), None | Some(b' ' | b'\t'));
        // Past the indentation, `---`, and each `- ` that something follows.
        let mut column = if marker { 3 } else { 0 };
        column += line[column..].iter().take_while(|b| **b == b' ').count();
        let mut dash = None;
        while let Some([b'-', b' ' | b'\t', rest @ ..]) = line.get(column..) {
            dash = Some(column);
            column += 2 + rest
                .iter()
                .take_while(|b| matches!(b, b' ' | b'\t'))
                .count();
        }
        let above = match line.get(column) {
            None | Some(b'#') => true,
            // Only the anchor, perhaps with a comment. A line such as `&a |`
            // ends the walk; past it, many of them made the lexer quadratic.
            Some(b'&') => {
                let name = line[column + 1..]
                    .iter()
                    .take_while(|b| is_anchor_char(**b))
                    .count();
                let rest = line[column + 1 + name..].trim_ascii_start();
                rest.is_empty() || rest[0] == b'#'
            }
            Some(_) => false,
        };
        if !above {
            return Some(column);
        }
        if dash.is_some() || start == 0 || marker {
            return dash;
        }
        end = start - 1;
    }
}

/// Whether `pos` is the first byte of a line: where `---` and `...` are
/// document markers. Elsewhere they are text.
fn at_line_start(bytes: &[u8], pos: usize) -> bool {
    pos == 0 || bytes.get(pos - 1) == Some(&b'\n')
}

/// A character of an anchor or alias name: anything but white space and the
/// flow indicators (YAML 1.2 `ns-anchor-char`).
fn is_anchor_char(c: u8) -> bool {
    !matches!(
        c,
        b' ' | b'\t' | b'\n' | b'\r' | b',' | b'[' | b']' | b'{' | b'}'
    )
}

/// The line of the last opening quote the lexer met, carried forward from
/// quote to quote.
struct QuoteLine {
    /// Bytes before this one are accounted for.
    seen: usize,
    /// 1-based, counting `\n`.
    number: usize,
    /// Leading spaces.
    indent: usize,
    /// Only spaces between the line's start and `seen`.
    in_indent: bool,
}

impl Default for QuoteLine {
    fn default() -> Self {
        Self {
            seen: 0,
            number: 1,
            indent: 0,
            in_indent: true,
        }
    }
}

impl QuoteLine {
    fn advance(&mut self, bytes: &[u8], start: usize) {
        for &c in &bytes[self.seen..start] {
            match c {
                b'\n' | b'\r' => {
                    self.number += usize::from(c == b'\n');
                    self.indent = 0;
                    self.in_indent = true;
                }
                b' ' if self.in_indent => self.indent += 1,
                _ => self.in_indent = false,
            }
        }
        self.seen = start;
    }
}

/// Scan a quoted scalar whose opening quote is at `start`, in a node whose
/// lines are indented deeper than `open_indent` spaces, returning the
/// position just past its closing quote, or `None` if it does not close.
///
/// A quoted scalar may continue onto later lines (YAML 1.2 §7.3.1, §7.3.2;
/// REQ-364) — PyYAML's `safe_dump` wraps long quoted strings at 80 columns.
/// This lexer is context-free and also tokenizes block scalar bodies, so an
/// unbounded scan would let an apostrophe in prose swallow the lines after it,
/// sibling keys included. The continuation rule bounds it: past a line break,
/// empty lines are skipped and the next non-empty line must be indented deeper
/// than the line the quote opened on. Anything at or left of that indentation
/// — a sibling key, the end of a block body, a document marker — ends the
/// attempt and the scalar is reported as unclosed, with the reason.
fn scan_quoted_scalar(bytes: &[u8], start: usize, open_indent: usize) -> Result<usize, QuoteFail> {
    let quote = *bytes.get(start).ok_or(QuoteFail::Eof)?;
    let mut pos = start + 1;
    while let Some(&c) = bytes.get(pos) {
        match c {
            b'\'' if quote == b'\'' => {
                if bytes.get(pos + 1) == Some(&b'\'') {
                    pos += 2;
                    continue;
                }
                return Ok(pos + 1);
            }
            b'"' if quote == b'"' => return Ok(pos + 1),
            // An escape. `\` + line break is an escaped line break and falls to
            // the continuation rule on the next iteration, like a plain break.
            b'\\' if quote == b'"' => {
                pos += match bytes.get(pos + 1) {
                    Some(b'\n' | b'\r') => 1,
                    Some(_) => 2,
                    None => return Err(QuoteFail::Eof),
                };
            }
            b'\n' | b'\r' => pos = quoted_continuation(bytes, pos, open_indent)?,
            _ => pos += 1,
        }
    }
    Err(QuoteFail::Eof)
}

/// Why a quoted scalar did not close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuoteFail {
    /// The input ended inside the scalar.
    Eof,
    /// The line starting at byte `at` (its first non-blank byte) is indented
    /// `indent` spaces, not deeper than the `open_indent` of the line the
    /// quote opened on. YAML 1.2 requires deeper (yaml-test-suite QB6E).
    UnderIndented {
        at: usize,
        indent: usize,
        open_indent: usize,
    },
}

/// The diagnosis for a double-quoted scalar that `QuoteFail::UnderIndented`
/// stopped, located at the offending line (#1209).
fn under_indented_hint(
    opened_line: usize,
    at: usize,
    indent: usize,
    open_indent: usize,
) -> ParseError {
    ParseError {
        offset: at,
        message: format!(
            "double-quoted scalar opened on line {opened_line} is not closed: this \
             continuation line is indented {indent} spaces, but a quoted scalar's \
             continuation lines must be indented deeper than the line it opened on \
             ({open_indent} spaces; YAML 1.2 \u{a7}7.3, yaml-test-suite QB6E). Indent \
             the continuation lines further, or join the scalar onto one line"
        ),
    }
}

/// From a line break inside a quoted scalar, skip empty lines and return the
/// position of the next line's first non-blank byte if that line is indented
/// deeper than `open_indent`; otherwise why not. See `scan_quoted_scalar`.
fn quoted_continuation(
    bytes: &[u8],
    mut pos: usize,
    open_indent: usize,
) -> Result<usize, QuoteFail> {
    loop {
        if bytes.get(pos) == Some(&b'\r') {
            pos += 1;
        }
        if bytes.get(pos) == Some(&b'\n') {
            pos += 1;
        }
        let line_start = pos;
        while matches!(bytes.get(pos), Some(b' ' | b'\t')) {
            pos += 1;
        }
        match bytes.get(pos) {
            None => return Err(QuoteFail::Eof),
            Some(b'\n' | b'\r') => continue,
            Some(_) => {
                let indent = bytes[line_start..pos]
                    .iter()
                    .take_while(|&&c| c == b' ')
                    .count();
                return if indent > open_indent {
                    Ok(pos)
                } else {
                    Err(QuoteFail::UnderIndented {
                        at: pos,
                        indent,
                        open_indent,
                    })
                };
            }
        }
    }
}

/// A block scalar header after `|` or `>`: at most one indentation digit 1-9
/// and at most one chomping indicator, in either order (YAML 1.2 §8.1.1).
/// `|0`, `|10` and `|++` were read without a diagnostic (#1258).
fn valid_block_header(header: &str) -> bool {
    let (mut digit, mut chomp) = (false, false);
    for c in header.chars() {
        match c {
            '1'..='9' if !digit => digit = true,
            '+' | '-' if !chomp => chomp = true,
            _ => return false,
        }
    }
    true
}

/// Advance past a plain (unquoted) scalar value.
///
/// Stops at: newline, `#` preceded by a space or tab, `: ` (colon+space), and
/// in a flow collection at `,` `[` `]` `{` `}` and at a `:` right before `,`
/// `]` or `}`.
/// The flow indicators are not plain-safe there (YAML 1.2 §7.3.3), so that
/// `:` is the value indicator: `[a:, b]` read its first item as the text
/// `a:` (#1379). In block context they are ordinary characters: breaking on
/// them refused `k: a:,b`, which is the text `a:,b` (#1420).
fn lex_plain_scalar(_source: &str, bytes: &[u8], start: usize, in_flow: bool) -> usize {
    let mut pos = start;
    while pos < bytes.len() {
        match bytes[pos] {
            b'\n' | b'\r' => break,
            // a comment needs white space before it, a space or a tab (#1256)
            b'#' if bytes[start..pos]
                .last()
                .is_some_and(|c| matches!(c, b' ' | b'\t')) =>
            {
                break;
            }
            b':' if pos + 1 < bytes.len()
                && (bytes[pos + 1] == b' '
                    || bytes[pos + 1] == b'\t'
                    || bytes[pos + 1] == b'\n'
                    || bytes[pos + 1] == b'\r') =>
            {
                break;
            }
            b':' if pos + 1 >= bytes.len() => break,
            b':' if in_flow && matches!(bytes[pos + 1], b',' | b']' | b'}') => break,
            // Only inside a flow collection. In block context `a{b: c}` is a
            // mapping whose KEY contains a brace; see
            // `braces_inside_a_key_do_not_create_structure`.
            b',' | b'[' | b']' | b'{' | b'}' if in_flow => break,
            _ => pos += 1,
        }
    }
    // Trim trailing whitespace from the scalar
    while pos > start && (bytes[pos - 1] == b' ' || bytes[pos - 1] == b'\t') {
        pos -= 1;
    }
    // If we trimmed everything, take at least one char
    if pos == start && start < bytes.len() {
        pos = start + 1;
    }
    pos
}

// ── Parser ──────────────────────────────────────────────────────────────

/// Parse errors with byte offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub offset: usize,
    pub message: String,
}

/// The deepest nesting of collections (flow or block mappings and
/// sequences) the parser accepts (#1392, REQ-432). The parser, the
/// deserializer and every CST walker recurse once per level, so without a cap
/// one crafted file aborts the process on a stack overflow instead of
/// failing with a parse error. 128 matches the deserializer's recursion
/// limit, so a document the parser accepts is never refused deeper in.
pub const MAX_NESTING_DEPTH: usize = 128;

/// Parse a YAML source string into a rowan green tree.
///
/// Returns the green node and any parse errors. The tree is lossless:
/// `SyntaxNode::new_root(green).text() == source`.
pub fn parse(source: &str) -> (rowan::GreenNode, Vec<ParseError>) {
    // A byte order mark is not content (YAML 1.2 §5.2). It stays in the tree,
    // as the first token, so the tree is still lossless, but the lexer and
    // the parser's column arithmetic never see it (#1253).
    let (bom, source) = match source.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", source),
    };
    let (tokens, hints) = lex_with_hints(source);
    let mut parser = Parser::new(&tokens, source);
    parser.bom = bom;
    parser.parse_root();
    let green = parser.builder.finish();
    let mut errors = parser.errors;
    let skipped = parser.skipped;
    // Past the nesting cap the parse stopped: every error after the cap's is
    // an unclosed collection unwinding. A hint past it then has no parser
    // error on its line, so the filter below drops it.
    if let Some(i) = parser.depth_error {
        errors.truncate(i + 1);
    }
    // An under-indented double-quoted scalar surfaces as a confusing parser
    // error on its continuation line ("expected ':' after mapping key",
    // #1209). Keep the precise diagnosis of each such scalar whose
    // continuation line also carries a parser error, ordered before it. A
    // hint with no parser error on its line is dropped: block-scalar prose
    // can hold an unclosed `"` that is not a scalar at all, and a document
    // that parses cleanly must stay clean.
    let line_end = |at: usize| {
        source.as_bytes()[at..]
            .iter()
            .position(|c| matches!(c, b'\n' | b'\r'))
            .map_or(source.len(), |i| at + i)
    };
    // Looked up by position. The parser only moves forward, so `skipped` is
    // in order.
    let mut offsets: Vec<usize> = errors.iter().map(|e| e.offset).collect();
    offsets.sort_unstable();
    let mut explained: Vec<ParseError> = hints
        .into_iter()
        .filter(|h| {
            let next = offsets.partition_point(|o| *o < h.offset);
            let last = skipped.partition_point(|&(a, _)| a <= h.offset);
            offsets.get(next).is_some_and(|o| *o <= line_end(h.offset))
                || (last > 0 && h.offset < skipped[last - 1].1)
        })
        .collect();
    if !explained.is_empty() {
        explained.extend(errors);
        errors = explained;
        // Stable, hints first: on a shared offset a hint precedes the parser's
        // error there, and the parser's own order is kept among its errors.
        errors.sort_by_key(|e| e.offset);
    }
    if let Some(offset) = lone_carriage_return(source) {
        errors.push(ParseError {
            offset,
            message: "a carriage return without a line feed: end lines with LF or CRLF".into(),
        });
        errors.sort_by_key(|e| e.offset);
    }
    for e in &mut errors {
        e.offset += bom.len();
    }
    check_double_quoted_escapes(&green, &mut errors);
    (green, errors)
}

/// YAML breaks a line at a carriage return alone (§5.4). The text of block
/// scalars and line numbers here do not, so such a document is an error.
fn lone_carriage_return(source: &str) -> Option<usize> {
    let bytes = source.as_bytes();
    (0..bytes.len()).find(|&i| bytes[i] == b'\r' && bytes.get(i + 1) != Some(&b'\n'))
}

/// Report each double-quoted scalar escape that YAML 1.2 does not define
/// (§5.7): an unknown letter (`\\q`), or `\\x`, `\\u`, `\\U` without 2, 4 or 8
/// hex digits. They used to be kept literally with no diagnostic (#1251).
/// Quote characters inside a block scalar or a comment are text, so only
/// scalars outside block scalars are checked.
fn check_double_quoted_escapes(green: &rowan::GreenNode, errors: &mut Vec<ParseError>) {
    let root = SyntaxNode::new_root(green.clone());
    let mut found = Vec::new();
    for token in root
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| t.kind() == SyntaxKind::DoubleQuotedScalar)
    {
        if token
            .parent_ancestors()
            .any(|n| n.kind() == SyntaxKind::BlockScalar)
            || !starts_scalar(&token)
        {
            continue;
        }
        let start = usize::from(token.text_range().start());
        if let Some((at, message)) = invalid_escape(token.text()) {
            found.push(ParseError {
                offset: start + at,
                message,
            });
        }
    }
    if !found.is_empty() {
        errors.extend(found);
        errors.sort_by_key(|e| e.offset);
    }
}

/// Whether a double-quoted token starts a scalar. The lexer also cuts a
/// quote out of a plain scalar (`k: a, "\\q"` is the plain scalar
/// `a, "\\q"`), and there the backslash is text.
fn starts_scalar(token: &rowan::SyntaxToken<YamlLanguage>) -> bool {
    let mut prev = token.prev_token();
    while let Some(t) = &prev {
        if !matches!(
            t.kind(),
            SyntaxKind::Newline | SyntaxKind::Whitespace | SyntaxKind::Comment | SyntaxKind::Anchor
        ) {
            break;
        }
        prev = t.prev_token();
    }
    let Some(prev) = prev else {
        return true;
    };
    match prev.kind() {
        SyntaxKind::Colon
        | SyntaxKind::Dash
        | SyntaxKind::LBracket
        | SyntaxKind::LBrace
        | SyntaxKind::DirectiveMarker => true,
        // a comma separates nodes only inside a flow collection
        SyntaxKind::Comma => token.parent_ancestors().any(|n| {
            n.kind() == SyntaxKind::FlowSequence
                || n.first_token()
                    .is_some_and(|f| f.kind() == SyntaxKind::LBrace)
        }),
        // after other content: a new node unless that content is part of the
        // same key, value or sequence item (a plain scalar the quote is in)
        _ => {
            let node = token.parent_ancestors().find(|n| {
                matches!(
                    n.kind(),
                    SyntaxKind::Key | SyntaxKind::Value | SyntaxKind::SequenceItem
                )
            });
            !node.is_some_and(|n| prev.parent_ancestors().any(|p| p == n))
        }
    }
}

/// The byte offset and diagnosis of the first escape in a double-quoted
/// scalar (quotes included) that YAML 1.2 does not define.
fn invalid_escape(raw: &str) -> Option<(usize, String)> {
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'\\' {
            i += 1;
            continue;
        }
        let Some(&c) = bytes.get(i + 1) else {
            return None; // an unclosed scalar is reported elsewhere
        };
        let digits = match c {
            b'0' | b'a' | b'b' | b't' | b'\t' | b'n' | b'v' | b'f' | b'r' | b'e' | b' ' | b'"'
            | b'/' | b'\\' | b'N' | b'_' | b'L' | b'P' | b'\n' | b'\r' => 0,
            b'x' => 2,
            b'u' => 4,
            b'U' => 8,
            _ => {
                let shown = raw[i + 1..].chars().next().unwrap_or(' ');
                return Some((
                    i,
                    format!(
                        "unknown escape `\\{shown}` in a double-quoted scalar (YAML 1.2 \
                         \u{a7}5.7): write `\\\\` for a backslash"
                    ),
                ));
            }
        };
        let hex = bytes.get(i + 2..i + 2 + digits);
        let code = raw
            .get(i + 2..i + 2 + digits)
            .and_then(|h| u32::from_str_radix(h, 16).ok());
        if code.is_some_and(|c| char::from_u32(c).is_none()) {
            return Some((
                i,
                format!(
                    "escape `{}` names no Unicode character: write the character itself, or \
                     `\\U` and its 8 hex digits",
                    &raw[i..i + 2 + digits]
                ),
            ));
        }
        if !hex.is_some_and(|h| h.iter().all(u8::is_ascii_hexdigit)) {
            return Some((
                i,
                format!(
                    "escape `\\{}` in a double-quoted scalar needs {digits} hex digits \
                     (YAML 1.2 \u{a7}5.7)",
                    c as char
                ),
            ));
        }
        i += 2 + digits;
    }
    None
}

struct Parser<'src> {
    tokens: &'src [Token<'src>],
    pos: usize,
    builder: GreenNodeBuilder<'static>,
    errors: Vec<ParseError>,
    /// Byte ranges error recovery skipped as part of an already-reported
    /// error, so a lexer hint inside one is still explained.
    skipped: Vec<(usize, usize)>,
    /// Cumulative byte offset for error reporting.
    byte_offset: usize,
    /// Source bytes for indent computation.
    source_bytes: &'src [u8],
    /// Where each line after the first starts, in order.
    line_starts: Vec<usize>,
    /// A byte order mark that preceded `source_bytes`, put back into the tree
    /// as the root's first token.
    bom: &'src str,
    /// Collections currently open around the parse position.
    depth: usize,
    /// Index in `errors` of the nesting-depth error, once reported. Parsing
    /// stops there: the rest of the input is kept as one error node, and
    /// errors reported while the open collections unwind are dropped.
    depth_error: Option<usize>,
    /// The document is a flow collection, so nothing sets a column inside it.
    flow_root: bool,
}

impl<'src> Parser<'src> {
    fn new(tokens: &'src [Token<'src>], source: &'src str) -> Self {
        Self {
            tokens,
            pos: 0,
            builder: GreenNodeBuilder::new(),
            errors: Vec::new(),
            skipped: Vec::new(),
            byte_offset: 0,
            depth: 0,
            depth_error: None,
            flow_root: false,
            source_bytes: source.as_bytes(),
            line_starts: source
                .match_indices(['\n', '\r'])
                .filter(|(i, c)| *c == "\n" || !source[i + 1..].starts_with('\n'))
                .map(|(i, _)| i + 1)
                .collect(),
            bom: "",
        }
    }

    // ── Token access ────────────────────────────────────────────────

    fn current(&self) -> Option<&Token<'src>> {
        self.tokens.get(self.pos)
    }

    fn current_kind(&self) -> Option<SyntaxKind> {
        self.current().map(|t| t.kind)
    }

    fn at(&self, kind: SyntaxKind) -> bool {
        self.current_kind() == Some(kind)
    }

    fn at_eof(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    /// Consume the current token, adding it to the builder.
    fn bump(&mut self) {
        if self.pos < self.tokens.len() {
            let kind = self.tokens[self.pos].kind;
            let text = self.tokens[self.pos].text;
            self.builder.token(kind.into(), text);
            self.byte_offset += text.len();
            self.pos += 1;
        }
    }

    /// Consume the current token, adding it with a different kind.
    fn bump_as(&mut self, kind: SyntaxKind) {
        if self.pos < self.tokens.len() {
            let text = self.tokens[self.pos].text;
            self.builder.token(kind.into(), text);
            self.byte_offset += text.len();
            self.pos += 1;
        }
    }

    /// Consume newlines and comments, but NOT leading whitespace on a new line
    /// (since whitespace determines YAML structure).
    /// Trivia inside `[...]` or `{...}`: indentation carries no structure in
    /// flow context, so line-leading whitespace is eaten too (`eat_trivia`
    /// stops there, because in block context it is the indent). Without this a
    /// flow collection could not continue on a second line.
    /// An anchor (`&name`) before a value: kept in the tree, ahead of the
    /// node it names, then parsing continues with the node itself.
    fn eat_anchor(&mut self) {
        if self.at(SyntaxKind::Anchor) {
            self.bump();
            self.eat_spaces();
            self.refuse_anchored_alias();
            // `- &x - a`: on its own line, the sequence may have the anchor.
            if self.at(SyntaxKind::Dash) {
                self.refuse_inline_block_collection();
            }
        }
    }

    fn refuse_inline_block_collection(&mut self) {
        self.errors.push(ParseError {
            offset: self.byte_offset,
            message: "a block mapping or sequence starts on a line of its own, not after `---` or \
                      an anchor (YAML 1.2 §8.2)"
                .into(),
        });
    }

    /// At a newline inside a plain scalar that goes on after it, in a flow
    /// collection within a block collection. A tab at the start of that line
    /// is no indentation (YAML 1.2 §6.1), and joining the lines made one item
    /// of two where a comma was missing: `[b` and, after a tab, `c]`.
    fn refuse_tab_before_continuation(&mut self, from: usize) {
        let mut offset = self.tokens[from..self.pos]
            .iter()
            .fold(self.byte_offset, |at, t| at - t.text.len());
        for i in from..self.pos {
            let text = self.tokens[i].text;
            let line_start = i > from && self.tokens[i - 1].kind == SyntaxKind::Newline;
            let last = i + 1 == self.pos;
            if line_start && last && text.starts_with('\t') && !self.flow_root {
                self.errors.push(ParseError {
                    offset,
                    message: "a tab cannot indent the next line of a value: use spaces, or put a \
                              ',' before it if this is a new entry (YAML 1.2 §6.1)"
                        .into(),
                });
            }
            offset += text.len();
        }
    }

    /// At the node an anchor names. An alias takes no anchor of its own
    /// (YAML 1.2 §7.1): `&b *a` read as `*a`.
    fn refuse_anchored_alias(&mut self) {
        if self.at(SyntaxKind::Alias) {
            self.errors.push(ParseError {
                offset: self.byte_offset,
                message: "an alias cannot have an anchor (YAML 1.2 §7.1)".into(),
            });
        }
    }

    /// At an anchor that a key follows on the same line. It names that key
    /// (YAML 1.2 §6.9.2), so the mapping keeps it inside the key's node:
    /// eaten before the mapping, `- &a b: 1` named the mapping.
    fn anchor_names_key(&self) -> bool {
        if !self.at(SyntaxKind::Anchor) {
            return false;
        }
        let mut kinds = self.tokens[self.pos + 1..]
            .iter()
            .map(|t| t.kind)
            .filter(|k| *k != SyntaxKind::Whitespace);
        matches!(
            kinds.next(),
            Some(
                SyntaxKind::PlainScalar
                    | SyntaxKind::SingleQuotedScalar
                    | SyntaxKind::DoubleQuotedScalar
            )
        ) && kinds.next() == Some(SyntaxKind::Colon)
    }

    fn newline_since(&self, start: usize) -> bool {
        self.tokens[start..self.pos]
            .iter()
            .any(|t| t.kind == SyntaxKind::Newline)
    }

    /// Blank and comment-only lines, indentation included, up to the first
    /// line with content.
    fn eat_leading_lines(&mut self) {
        loop {
            self.eat_trivia();
            if !(self.at(SyntaxKind::Whitespace)
                && matches!(
                    self.tokens.get(self.pos + 1).map(|t| t.kind),
                    Some(SyntaxKind::Comment | SyntaxKind::Newline) | None
                ))
            {
                return;
            }
            self.bump();
        }
    }

    /// At a node that already has an anchor, on an earlier line. Another one
    /// was dropped with its name. One that names the node's first key is fine.
    fn refuse_second_anchor(&mut self) {
        self.refuse_anchored_alias();
        if self.at(SyntaxKind::Anchor) && !self.anchor_names_key() {
            self.refuse_two_anchors();
        }
    }

    /// At the second of two anchors on one node (YAML 1.2 §6.9).
    fn refuse_two_anchors(&mut self) {
        self.errors.push(ParseError {
            offset: self.byte_offset,
            message: "a node takes one anchor, and this one already has an anchor".into(),
        });
    }

    /// At the first token of a node on its own line: it must be indented
    /// deeper than column `parent` by spaces; a tab does not count.
    fn refuse_tab_indent(&mut self, parent: usize) {
        let Some(indent) = self.pos.checked_sub(1).map(|p| self.tokens[p].text) else {
            return;
        };
        let spaces = indent.len() - indent.trim_start_matches(' ').len();
        if indent[spaces..].starts_with('\t') && spaces <= parent {
            self.errors.push(ParseError {
                offset: self.byte_offset,
                message: "a tab in indentation: YAML indents with spaces only (YAML 1.2 \u{a7}6.1)"
                    .into(),
            });
        }
    }

    /// A node on a line of its own, below the `-` or `key:` it belongs to and
    /// indented deeper than that collection's column `parent`. An anchor may
    /// come first, on the node's line or on one before it.
    fn parse_next_line_node(&mut self, parent: usize) {
        self.refuse_tab_indent(parent);
        if self.at(SyntaxKind::Anchor) && !self.anchor_names_key() {
            self.eat_anchor();
            if self.at(SyntaxKind::Newline) || self.at(SyntaxKind::Comment) {
                self.eat_leading_lines();
                self.bump_line_indent();
                if self.at_eof() || self.current_indent() <= parent {
                    return; // the anchor names an empty node
                }
                self.refuse_second_anchor();
            }
        }
        let column = self.current_indent();
        match self.current_kind() {
            None => {}
            Some(SyntaxKind::Dash) => self.parse_block_sequence(column),
            Some(SyntaxKind::LBracket) => self.parse_flow_sequence(),
            Some(SyntaxKind::LBrace) => self.parse_flow_mapping(),
            Some(SyntaxKind::Pipe | SyntaxKind::Gt) => self.parse_block_scalar(parent),
            Some(
                SyntaxKind::PlainScalar
                | SyntaxKind::SingleQuotedScalar
                | SyntaxKind::DoubleQuotedScalar
                | SyntaxKind::Alias,
            ) if !self.peek_colon_after_scalar() => self.parse_next_line_scalar(Some(parent)),
            _ => self.parse_block_mapping(column),
        }
    }

    fn eat_flow_trivia(&mut self) {
        while matches!(
            self.current_kind(),
            Some(SyntaxKind::Newline | SyntaxKind::Comment | SyntaxKind::Whitespace)
        ) {
            self.bump();
        }
    }

    fn eat_trivia(&mut self) {
        loop {
            match self.current_kind() {
                Some(SyntaxKind::Newline) => self.bump(),
                Some(SyntaxKind::Comment) => self.bump(),
                Some(SyntaxKind::Whitespace) => {
                    // Only eat whitespace if it's NOT at the start of a line
                    // (i.e., there's non-newline content before it on this line).
                    // If the previous token was a Newline, this whitespace is
                    // structurally significant (indent) — don't eat it here.
                    // A line holding only spaces is blank, whatever its width
                    // (#1289): eat it, so it neither sets an indent nor
                    // reads as an entry.
                    let blank_line = matches!(
                        self.tokens.get(self.pos + 1).map(|t| t.kind),
                        Some(SyntaxKind::Newline) | None
                    );
                    if (self.pos == 0 || self.tokens[self.pos - 1].kind == SyntaxKind::Newline)
                        && !blank_line
                    {
                        break; // This is line-leading indent — stop
                    }
                    self.bump();
                }
                _ => break,
            }
        }
    }

    /// Consume whitespace (not newlines or comments).
    fn eat_spaces(&mut self) {
        while self.at(SyntaxKind::Whitespace) {
            self.bump();
        }
    }

    /// The first token from the current one on that is not a comment, a
    /// line break or white space: its column and its index. `None` at end
    /// of input.
    fn next_content(&self) -> Option<(usize, usize)> {
        let mut offset = self.byte_offset;
        for (i, token) in self.tokens.iter().enumerate().skip(self.pos) {
            if !matches!(
                token.kind,
                SyntaxKind::Comment | SyntaxKind::Newline | SyntaxKind::Whitespace
            ) {
                return Some((self.column(offset), i));
            }
            offset += token.text.len();
        }
        None
    }

    /// Get the column (indent level) of the current token in the source text.
    ///
    /// 0 at the end of input.
    fn current_indent(&self) -> usize {
        if self.pos >= self.tokens.len() {
            return 0;
        }
        self.column(self.byte_offset)
    }

    /// The bytes between the start of `offset`'s line and `offset`.
    fn column(&self, offset: usize) -> usize {
        let line = self.line_starts.partition_point(|start| *start <= offset);
        offset - line.checked_sub(1).map_or(0, |i| self.line_starts[i])
    }

    // ── Parsing ─────────────────────────────────────────────────────

    fn parse_root(&mut self) {
        self.builder.start_node(SyntaxKind::Root.into());
        if !self.bom.is_empty() {
            self.builder.token(SyntaxKind::Whitespace.into(), self.bom);
        }
        self.eat_leading_lines();
        // Skip document start marker if present
        // Whether the root starts on the line of the `---`, where a block
        // collection cannot start.
        let mut inline = false;
        if self.at(SyntaxKind::DirectiveMarker) {
            self.bump();
            let after = self.pos;
            self.eat_leading_lines();
            inline = !self.newline_since(after);
        }
        // Root content: any node (REQ-346). A document may be a single scalar
        // (`1.5`, `"text"`) or a flow collection as well as a block mapping or
        // sequence; reading every document as a mapping failed with "expected
        // ':' after mapping key".
        // `---` then `...` is an empty document, which is null like an empty
        // file. Parsing a block mapping here read it as `{}` (#1255).
        if !self.at_eof() && !self.at(SyntaxKind::DocumentEnd) {
            // The root may be indented (`  - id: H-1` under a comment line);
            // its column is the first token's, not 0.
            self.bump_line_indent();
            if !self.anchor_names_key() {
                self.eat_anchor();
                // `&x` on a line of its own: the root node follows it.
                if self.at(SyntaxKind::Newline) || self.at(SyntaxKind::Comment) {
                    self.eat_leading_lines();
                    self.bump_line_indent();
                    self.refuse_second_anchor();
                    inline = false;
                }
            }
            let root_indent = self.current_indent();
            let is_key = self.anchor_names_key()
                || matches!(
                    self.current_kind(),
                    Some(
                        SyntaxKind::PlainScalar
                            | SyntaxKind::SingleQuotedScalar
                            | SyntaxKind::DoubleQuotedScalar
                    )
                ) && self.peek_colon_after_scalar();
            if inline && (is_key || self.at(SyntaxKind::Dash)) {
                self.refuse_inline_block_collection();
            }
            self.flow_root = self.at(SyntaxKind::LBracket) || self.at(SyntaxKind::LBrace);
            match self.current_kind() {
                Some(SyntaxKind::Dash) => self.parse_block_sequence(root_indent),
                Some(SyntaxKind::LBracket) => self.parse_flow_sequence(),
                Some(SyntaxKind::LBrace) => self.parse_flow_mapping(),
                Some(SyntaxKind::Alias) => self.bump(),
                // A root block scalar (`--- |`); it used to be read as a
                // mapping key and refused (#1259).
                Some(SyntaxKind::Pipe | SyntaxKind::Gt) => self.parse_root_block_scalar(),
                Some(
                    SyntaxKind::PlainScalar
                    | SyntaxKind::SingleQuotedScalar
                    | SyntaxKind::DoubleQuotedScalar,
                ) if !self.peek_colon_after_scalar() => self.parse_next_line_scalar(None),
                // An anchor that names an empty node: `&x`.
                None | Some(SyntaxKind::DocumentEnd | SyntaxKind::DirectiveMarker) => {}
                _ => self.parse_block_mapping(root_indent),
            }
        }
        if !self.at_eof() {
            // Anything left but trivia and markers is content the root node
            // did not take, and reading it as trivia would drop it silently.
            self.eat_leading_lines();
            if self.at(SyntaxKind::DocumentEnd) {
                self.bump();
                self.eat_leading_lines();
            }
            if !self.at_eof() && !self.at(SyntaxKind::DirectiveMarker) {
                self.errors.push(ParseError {
                    offset: self.byte_offset,
                    message: format!(
                        "unexpected {:?} after the document's value",
                        self.current_kind()
                    ),
                });
            }
        }
        // Consume any remaining tokens.
        //
        // A `DirectiveMarker` reached HERE is a document *separator*, not the
        // document *start* skipped above: the first document has already been
        // parsed. Everything past it used to be bumped into Root as trivia, so
        // a second document's `artifacts:` block vanished with no diagnostic
        // while the serde path rejected the same input. Report it once, and
        // keep consuming so the CST still covers the full source text.
        let mut reported_multi_doc = false;
        while !self.at_eof() {
            if !reported_multi_doc && self.at(SyntaxKind::DirectiveMarker) {
                reported_multi_doc = true;
                self.errors.push(ParseError {
                    offset: self.byte_offset,
                    message: "YAML containing more than one document is not supported; \
                              content after the `---` separator is ignored"
                        .to_string(),
                });
            }
            self.bump();
        }
        self.builder.finish_node();
    }

    /// Open one more collection level, or, past `MAX_NESTING_DEPTH`, report
    /// the error once and keep the rest of the input as an error node, so no
    /// deeper level is ever parsed (#1392).
    fn enter_collection(&mut self) -> bool {
        if self.depth_error.is_some() {
            return false;
        }
        if self.depth >= MAX_NESTING_DEPTH {
            self.depth_error = Some(self.errors.len());
            self.errors.push(ParseError {
                offset: self.byte_offset,
                message: format!(
                    "nesting depth limit exceeded: more than {MAX_NESTING_DEPTH} nested collections"
                ),
            });
            self.builder.start_node(SyntaxKind::Error.into());
            while !self.at_eof() {
                self.bump();
            }
            self.builder.finish_node();
            return false;
        }
        self.depth += 1;
        true
    }

    fn parse_block_mapping(&mut self, min_indent: usize) {
        if self.enter_collection() {
            self.parse_block_mapping_body(min_indent);
            self.depth -= 1;
        }
    }

    fn parse_block_mapping_body(&mut self, min_indent: usize) {
        self.builder.start_node(SyntaxKind::Mapping.into());
        // The first key may follow an anchor or a `- ` on its line, so its
        // token column can exceed `min_indent` (`&a a: b`, yaml-test-suite
        // ZH7C); every later key starts its own line at the mapping's column.
        let mut first_key = true;
        loop {
            self.eat_trivia();
            // Consume line-leading whitespace (indent)
            self.bump_line_indent();
            if self.at_eof() {
                break;
            }
            let indent = self.current_indent();
            if indent < min_indent {
                // A comment line carries no indentation (YAML 1.2 §6.6). If
                // the next content line still belongs to this mapping, the
                // comment is trivia inside it; a comment at the `- ` column
                // between two keys of an item's mapping ended the mapping
                // (#1372). Otherwise it stays with what follows.
                // One lookahead per run of comment lines, which is then
                // consumed whole: a lookahead per line made a long run of
                // shallow comments quadratic.
                if self.at(SyntaxKind::Comment)
                    && let Some((column, at)) = self.next_content()
                    && column >= min_indent
                {
                    // Up to the content line's own indent, which the next
                    // turn of the loop reads (and checks for tabs) as usual.
                    // The content sits at a column of at least 1, so the
                    // token before it is that indent.
                    while self.pos + 1 < at {
                        self.bump();
                    }
                    continue;
                }
                break;
            }
            // Must be at a key (plain scalar, quoted scalar)
            match self.current_kind() {
                Some(
                    SyntaxKind::PlainScalar
                    | SyntaxKind::SingleQuotedScalar
                    | SyntaxKind::DoubleQuotedScalar,
                ) if first_key || indent == min_indent => {
                    first_key = false;
                    self.parse_mapping_entry(indent);
                }
                Some(SyntaxKind::Anchor)
                    if (first_key || indent == min_indent) && self.anchor_names_key() =>
                {
                    first_key = false;
                    self.parse_mapping_entry(indent);
                }
                // A key indented past its mapping's column, at a column no
                // enclosing block uses: `a:` / `  b: 1` / ` c: 2`. It used to
                // end the inner mapping and join an outer one, so `c` moved
                // to another parent with no diagnostic (#1247).
                Some(
                    SyntaxKind::PlainScalar
                    | SyntaxKind::SingleQuotedScalar
                    | SyntaxKind::DoubleQuotedScalar,
                ) => {
                    self.builder.start_node(SyntaxKind::Error.into());
                    self.errors.push(ParseError {
                        offset: self.byte_offset,
                        message: format!(
                            "this key starts at column {indent}, but its mapping's keys \
                             start at column {min_indent}: indentation must match a key above it"
                        ),
                    });
                    self.skip_to_next_line();
                    // One error per misplaced block: the lines below it that
                    // are indented past this mapping belong to it, not to
                    // fresh errors of their own.
                    self.skip_lines_deeper_than(min_indent);
                    self.builder.finish_node();
                }
                Some(SyntaxKind::Comment) => {
                    // Indent-aligned comment line (e.g. `  # explanation`).
                    // Eat the comment and any trailing newline; do not flag
                    // as an error or interrupt the mapping.
                    self.bump();
                    if self.at(SyntaxKind::Newline) {
                        self.bump();
                    }
                }
                Some(SyntaxKind::Dash) if indent == min_indent => {
                    // Sequence at same indent — we're done with this mapping
                    break;
                }
                Some(SyntaxKind::DirectiveMarker | SyntaxKind::DocumentEnd) => break,
                _ => {
                    // Error recovery: skip this line
                    self.builder.start_node(SyntaxKind::Error.into());
                    self.errors.push(ParseError {
                        offset: self.byte_offset,
                        message: format!("expected mapping key, found {:?}", self.current_kind()),
                    });
                    self.skip_to_next_line();
                    self.builder.finish_node();
                }
            }
        }
        self.builder.finish_node();
    }

    fn parse_mapping_entry(&mut self, entry_indent: usize) {
        self.builder.start_node(SyntaxKind::MappingEntry.into());

        // Key. An implicit key in block context is on one line (YAML 1.2
        // §7.4.2, ns-s-implicit-yaml-key / c-s-implicit-json-key): a quoted
        // key that spans lines was read with its break folded (#1258). In a
        // flow mapping a JSON-like key may span lines; that parser is separate.
        self.builder.start_node(SyntaxKind::Key.into());
        self.eat_anchor();
        if let Some(t) = self.tokens.get(self.pos) {
            if t.text.contains(['\n', '\r']) {
                self.errors.push(ParseError {
                    offset: self.byte_offset,
                    message: "an implicit mapping key must be on a single line (YAML 1.2 §7.4.2)"
                        .into(),
                });
            }
        }
        self.bump(); // consume the key scalar
        self.builder.finish_node();

        // Expect colon
        self.eat_spaces();
        if self.at(SyntaxKind::Colon) {
            self.bump();
        } else {
            self.errors.push(ParseError {
                offset: self.byte_offset,
                message: "expected ':' after mapping key".into(),
            });
            self.builder.finish_node();
            return;
        }

        // Value
        self.eat_spaces();
        self.builder.start_node(SyntaxKind::Value.into());
        let anchored = self.at(SyntaxKind::Anchor);
        self.eat_anchor();

        match self.current_kind() {
            // Block scalar: | or >
            Some(SyntaxKind::Pipe | SyntaxKind::Gt) => {
                self.parse_block_scalar(entry_indent);
            }
            // Flow sequence: [...]
            Some(SyntaxKind::LBracket) => {
                self.parse_flow_sequence();
            }
            // Flow mapping: {...}
            Some(SyntaxKind::LBrace) => {
                self.parse_flow_mapping();
            }
            // Inline scalar value on the same line — consume everything until newline.
            // This handles values containing colons like "title: This is: complex"
            Some(
                SyntaxKind::PlainScalar
                | SyntaxKind::SingleQuotedScalar
                | SyntaxKind::DoubleQuotedScalar
                | SyntaxKind::Alias,
            ) => {
                let quoted = self.check_after_quoted();
                // Consume all tokens on this line as part of the value
                while !self.at_eof()
                    && !self.at(SyntaxKind::Newline)
                    && !self.at(SyntaxKind::Comment)
                {
                    self.bump();
                }
                // Eat trailing comment on the same line
                if self.at(SyntaxKind::Comment) {
                    self.bump();
                }
                // Multi-line plain scalars: consume continuation lines that
                // are indented deeper than the entry and don't start a new
                // mapping entry or sequence item.
                while self.at(SyntaxKind::Newline) {
                    if !self.is_plain_scalar_continuation(Some(entry_indent)) {
                        break;
                    }
                    self.check_comment_before_continuation();
                    self.check_quotes_on_continuation();
                    if quoted {
                        self.check_line_after_quoted();
                    }
                    self.bump_blank_run();
                    while !self.at_eof()
                        && !self.at(SyntaxKind::Newline)
                        && !self.at(SyntaxKind::Comment)
                    {
                        self.bump();
                    }
                    if self.at(SyntaxKind::Comment) {
                        self.bump();
                    }
                }
            }
            // Newline: value is on the next line (nested mapping or sequence)
            Some(SyntaxKind::Newline) | Some(SyntaxKind::Comment) => {
                // Eat newline + comments
                while matches!(
                    self.current_kind(),
                    Some(SyntaxKind::Newline | SyntaxKind::Comment | SyntaxKind::Whitespace)
                ) {
                    self.bump_line_indent();
                }
                if !self.at_eof() {
                    let child_indent = self.current_indent();
                    if self.at(SyntaxKind::Dash) && child_indent >= entry_indent {
                        // YAML "zero-indent" block sequence (flush-left under
                        // a mapping key): a `- item` line at the same column
                        // as the parent key is a child sequence of that key.
                        // Required for documents like
                        //     artifacts:
                        //     - id: A
                        // where `artifacts:` is at indent 0 and the sequence
                        // items cannot indent further. Without this branch
                        // the value silently becomes empty and the link graph
                        // disappears from the salsa validate path (REQ-091).
                        self.parse_block_sequence(child_indent);
                    } else if child_indent > entry_indent {
                        // A value on the line after its key can be any node,
                        // not only a nested mapping (REQ-346): rivet.yaml's own
                        // `trace-exempt-artifacts:` is a flow sequence written
                        // there, under comment lines.
                        if anchored {
                            self.refuse_second_anchor();
                        }
                        self.parse_next_line_node(entry_indent);
                    }
                    // Else: empty value.
                }
            }
            // Empty value or EOF
            _ => {}
        }

        self.builder.finish_node(); // Value
        self.builder.finish_node(); // MappingEntry
    }

    fn parse_block_sequence(&mut self, min_indent: usize) {
        if self.enter_collection() {
            self.parse_block_sequence_body(min_indent);
            self.depth -= 1;
        }
    }

    fn parse_block_sequence_body(&mut self, min_indent: usize) {
        self.builder.start_node(SyntaxKind::Sequence.into());
        loop {
            self.eat_trivia();
            self.bump_line_indent();
            // Comments at/above sequence indent are trivia — consume and retry
            if self.at(SyntaxKind::Comment) {
                self.bump();
                continue;
            }
            if self.at_eof() {
                break;
            }
            let indent = self.current_indent();
            if indent < min_indent {
                break;
            }
            if !self.at(SyntaxKind::Dash) {
                break;
            }
            // `- - a` / ` - b`: the dash is at no open sequence's column. It
            // was taken as an item of this one.
            if indent > min_indent {
                self.errors.push(ParseError {
                    offset: self.byte_offset,
                    message: format!(
                        "this `-` starts at column {indent}, but its sequence's items start at \
                         column {min_indent}: indentation must match an item above it"
                    ),
                });
            }

            self.builder.start_node(SyntaxKind::SequenceItem.into());
            self.bump(); // consume `-`
            // `-<tab>- a`: the inner item is indented, and a tab cannot.
            if self
                .current()
                .is_some_and(|t| t.kind == SyntaxKind::Whitespace && t.text.contains('\t'))
                && self.tokens.get(self.pos + 1).map(|t| t.kind) == Some(SyntaxKind::Dash)
            {
                self.errors.push(ParseError {
                    offset: self.byte_offset,
                    message:
                        "a tab in indentation: YAML indents with spaces only (YAML 1.2 \u{a7}6.1)"
                            .into(),
                });
            }
            self.eat_spaces();
            let mut anchored = false;
            if !self.anchor_names_key() {
                anchored = self.at(SyntaxKind::Anchor);
                self.eat_anchor();
            }

            // Item value
            match self.current_kind() {
                Some(SyntaxKind::LBracket) => {
                    self.parse_flow_sequence();
                }
                // `- {id: R-1, type: requirement}` — an artifact written as a
                // flow mapping. Before this arm existed the item fell through
                // to the scalar path and the artifact vanished with no error.
                Some(SyntaxKind::LBrace) => {
                    self.parse_flow_mapping();
                }
                Some(SyntaxKind::Pipe | SyntaxKind::Gt) => {
                    self.parse_block_scalar(indent);
                }
                Some(SyntaxKind::Alias) => {
                    self.bump();
                    self.eat_spaces();
                    if self.at(SyntaxKind::Comment) {
                        self.bump();
                    }
                }
                Some(SyntaxKind::Anchor) if self.anchor_names_key() => {
                    self.parse_block_mapping(self.current_indent());
                }
                // `- - p` then `  - q`: a sequence nested in the item, at the
                // inner dash's column. Without this arm the item read as null
                // and the nested items became siblings (REQ-346).
                Some(SyntaxKind::Dash) => {
                    let column = self.current_indent();
                    self.parse_block_sequence(column);
                }
                Some(
                    SyntaxKind::PlainScalar
                    | SyntaxKind::SingleQuotedScalar
                    | SyntaxKind::DoubleQuotedScalar,
                ) => {
                    // Could be a simple scalar OR the start of a mapping (key: value)
                    // Peek ahead for colon
                    let has_colon = self.peek_colon_after_scalar();
                    if has_colon {
                        // This is a nested mapping inside the sequence item
                        let item_indent = indent + 2; // items are indented past the `-`
                        self.parse_block_mapping(self.current_indent());
                        let _ = item_indent;
                    } else {
                        let quoted = self.check_after_quoted();
                        // Consume all tokens on this line (handles commas in values)
                        while !self.at_eof()
                            && !self.at(SyntaxKind::Newline)
                            && !self.at(SyntaxKind::Comment)
                        {
                            self.bump();
                        }
                        if self.at(SyntaxKind::Comment) {
                            self.bump();
                        }
                        // Multi-line plain scalars as sequence items: consume
                        // continuation lines indented deeper than the `-`, that
                        // don't start a new sequence item or mapping entry. This
                        // mirrors the mapping-value path in `parse_mapping_entry`
                        // — a plain scalar that folds across lines is valid YAML
                        // (e.g. a wrapped `causal-factors:` list item). Without
                        // it the continuation line was misread as a new mapping
                        // key ("expected ':' after mapping key"). The `indent`
                        // here is the dash column, so the shared helper's
                        // strictly-deeper test correctly excludes sibling items.
                        while self.at(SyntaxKind::Newline) {
                            if !self.is_plain_scalar_continuation(Some(indent)) {
                                break;
                            }
                            self.check_comment_before_continuation();
                            self.check_quotes_on_continuation();
                            if quoted {
                                self.check_line_after_quoted();
                            }
                            self.bump_blank_run();
                            while !self.at_eof()
                                && !self.at(SyntaxKind::Newline)
                                && !self.at(SyntaxKind::Comment)
                            {
                                self.bump();
                            }
                            if self.at(SyntaxKind::Comment) {
                                self.bump();
                            }
                        }
                    }
                }
                Some(SyntaxKind::Newline | SyntaxKind::Comment) => {
                    // Eat trivia, then check for nested content
                    while matches!(
                        self.current_kind(),
                        Some(SyntaxKind::Newline | SyntaxKind::Comment | SyntaxKind::Whitespace)
                    ) {
                        self.bump_line_indent();
                    }
                    if !self.at_eof() {
                        let child_indent = self.current_indent();
                        if child_indent > indent {
                            if anchored {
                                self.refuse_second_anchor();
                            }
                            self.parse_next_line_node(indent);
                        }
                    }
                }
                _ => {}
            }

            self.builder.finish_node(); // SequenceItem
        }
        self.builder.finish_node(); // Sequence
    }

    fn parse_flow_sequence(&mut self) {
        if self.enter_collection() {
            self.parse_flow_sequence_body();
            self.depth -= 1;
        }
    }

    fn parse_flow_sequence_body(&mut self) {
        self.builder.start_node(SyntaxKind::FlowSequence.into());
        self.bump(); // consume `[`

        // Whether the current item (since `[` or the last `,`) already has a
        // node: a plain scalar folds across lines, so `[a\n b: 1]` would make
        // the multi-line `a b` an implicit key, which YAML forbids.
        let mut item_started = false;
        // Taken before an anchor, so that a pair started at it puts the
        // anchor inside its key: in `[&x a: 1]` the anchor names the key `a`
        // (YAML 1.2 §7.4.2, ns-flow-pair), not the one-pair mapping.
        let mut anchored: Option<rowan::Checkpoint> = None;
        loop {
            self.eat_flow_trivia();
            if anchored.is_some()
                && matches!(
                    self.current_kind(),
                    Some(SyntaxKind::RBracket | SyntaxKind::Comma)
                )
            {
                // `[e, &x]` read as `[e]`.
                self.errors.push(ParseError {
                    offset: self.byte_offset,
                    message: "an anchor in a flow sequence must be followed by the item it names"
                        .into(),
                });
            }
            if self.at_eof() || self.at(SyntaxKind::RBracket) {
                break;
            }
            if anchored.is_some() {
                self.refuse_anchored_alias();
                if self.at(SyntaxKind::Anchor) {
                    self.refuse_two_anchors();
                }
            }
            let checkpoint = anchored.take().unwrap_or_else(|| self.builder.checkpoint());
            let (key_offset, earlier) = (self.byte_offset, item_started);
            // A bare plain scalar folds onto the next line (`[a\n  b]` is
            // `["a b"]`); anything else must be followed by `,` or `]`.
            let mut folds = self.at(SyntaxKind::PlainScalar);
            // Consume a value
            let node = match self.current_kind() {
                Some(
                    SyntaxKind::PlainScalar
                    | SyntaxKind::SingleQuotedScalar
                    | SyntaxKind::DoubleQuotedScalar
                    | SyntaxKind::Alias,
                ) => {
                    let multi_line = self.tokens[self.pos].text.contains(['\n', '\r']);
                    self.bump();
                    Some(multi_line)
                }
                // `[&a x, *a]`: the anchor names the item that follows it.
                Some(SyntaxKind::Anchor) => {
                    self.bump();
                    anchored = Some(checkpoint);
                    continue;
                }
                Some(SyntaxKind::LBracket) => {
                    self.parse_flow_sequence(); // nested
                    Some(false)
                }
                Some(SyntaxKind::LBrace) => {
                    self.parse_flow_mapping(); // `[a, {b: c}, d]`
                    Some(false)
                }
                _ => {
                    // Error: unexpected token in flow sequence
                    self.builder.start_node(SyntaxKind::Error.into());
                    self.errors.push(ParseError {
                        offset: self.byte_offset,
                        message: "unexpected token in flow sequence".into(),
                    });
                    self.bump();
                    self.builder.finish_node();
                    None
                }
            };
            if let Some(multi_line) = node {
                item_started = true;
                if self.colon_follows() {
                    self.parse_flow_pair(checkpoint, key_offset, earlier || multi_line);
                    folds = false;
                }
            }
            let after = self.pos;
            self.eat_flow_trivia();
            let closes = self.at_eof() || self.at(SyntaxKind::RBracket);
            let folded = folds && self.at(SyntaxKind::PlainScalar);
            if folded {
                self.refuse_tab_before_continuation(after);
            }
            if folded
                && self.tokens[after..self.pos]
                    .iter()
                    .any(|t| t.kind == SyntaxKind::Comment)
            {
                self.errors.push(ParseError {
                    offset: self.byte_offset,
                    message: "a comment ends a plain scalar, so this line cannot continue the \
                              item above it (YAML 1.2 §6.6)"
                        .into(),
                });
            }
            if self.at(SyntaxKind::Comma) {
                self.bump();
                item_started = false;
            } else if node.is_some() && !closes && !folded {
                // `["q"\n  b]`: two entries with nothing between them used to
                // read as two items (#1380).
                self.errors.push(ParseError {
                    offset: self.byte_offset,
                    message: "expected ',' or ']' between flow sequence entries".into(),
                });
            }
        }

        if self.at(SyntaxKind::RBracket) {
            self.bump();
        } else {
            self.errors.push(ParseError {
                offset: self.byte_offset,
                message: "expected ']' to close flow sequence".into(),
            });
        }
        self.builder.finish_node();
    }

    /// A `:` after the current node on the same line, spaces between allowed.
    fn colon_follows(&self) -> bool {
        let mut la = self.pos;
        while self
            .tokens
            .get(la)
            .is_some_and(|t| t.kind == SyntaxKind::Whitespace)
        {
            la += 1;
        }
        self.tokens.get(la).map(|t| t.kind) == Some(SyntaxKind::Colon)
    }

    /// A single-pair entry of a flow sequence, `[a: 1]`, which YAML reads as
    /// a one-entry mapping (§7.4.1, ns-flow-pair). The key, already consumed
    /// from `checkpoint`, is wrapped in the same `Mapping` / `MappingEntry` /
    /// `Key` nodes a flow mapping builds, so readers need nothing new. The
    /// key is implicit and must be on one line (§7.4.2). `[a: 1]` used to be
    /// refused with "unexpected token in flow sequence" (#1259).
    fn parse_flow_pair(&mut self, checkpoint: rowan::Checkpoint, key_offset: usize, multi: bool) {
        if multi {
            self.errors.push(ParseError {
                offset: key_offset,
                message: "an implicit mapping key must be on a single line (YAML 1.2 §7.4.2)"
                    .into(),
            });
        }
        self.builder
            .start_node_at(checkpoint, SyntaxKind::Mapping.into());
        self.builder
            .start_node_at(checkpoint, SyntaxKind::MappingEntry.into());
        self.builder
            .start_node_at(checkpoint, SyntaxKind::Key.into());
        self.builder.finish_node(); // Key
        self.eat_spaces();
        self.bump(); // `:`
        // In a flow collection the value may start on a later line, after
        // comments (s-separate, §6.7): `[a:\n  c]` is `[{a: c}]`.
        while self.at(SyntaxKind::Whitespace)
            || self.at(SyntaxKind::Newline)
            || self.at(SyntaxKind::Comment)
        {
            self.bump();
        }
        self.builder.start_node(SyntaxKind::Value.into());
        self.eat_anchor();
        match self.current_kind() {
            Some(SyntaxKind::LBrace) => self.parse_flow_mapping(),
            Some(SyntaxKind::LBracket) => self.parse_flow_sequence(),
            // A quoted value or an alias ends where it does: text after it is the
            // sequence's to judge, never silently part of this value.
            Some(
                SyntaxKind::SingleQuotedScalar | SyntaxKind::DoubleQuotedScalar | SyntaxKind::Alias,
            ) => self.bump(),
            _ => {
                let plain = self.check_flow_value_start();
                loop {
                    while !self.at_eof()
                        && !self.at(SyntaxKind::Comma)
                        && !self.at_flow_bracket()
                        && !self.at(SyntaxKind::Newline)
                        && !self.at(SyntaxKind::Comment)
                    {
                        self.bump();
                    }
                    if !(plain && self.at(SyntaxKind::Newline) && self.flow_plain_continues()) {
                        break;
                    }
                    let from = self.pos;
                    while self.at(SyntaxKind::Newline) || self.at(SyntaxKind::Whitespace) {
                        self.bump();
                    }
                    self.refuse_tab_before_continuation(from);
                }
            }
        }
        self.builder.finish_node(); // Value
        self.builder.finish_node(); // MappingEntry
        self.builder.finish_node(); // Mapping
    }

    /// Parse a flow mapping `{a: 1, b: 2}`.
    ///
    /// Deliberately emits a **`Mapping`** node — the same kind a block mapping
    /// produces — with `MappingEntry`/`Key`/`Value` children, rather than a
    /// distinct `FlowMapping` kind. Two reasons. Every HIR walker
    /// (`extract_provenance`, the generic and schema-driven extractors) already
    /// looks for `Mapping`, so they gain flow support without knowing flow
    /// exists; and a separate kind would mean each consumer that forgot to
    /// handle it silently reads nothing, which is exactly the failure this is
    /// fixing (REQ-348: rowan dropped flow-style provenance with no error).
    /// The tree stays lossless: `{`, `}` and `,` are kept as tokens, so the
    /// style is recoverable and the text round-trips.
    ///
    /// Values are wrapped in their own `Value` node so that `scalar_text`'s
    /// sibling-collection stops at the entry boundary instead of swallowing
    /// `, model: …}` into the first value.
    fn parse_flow_mapping(&mut self) {
        if self.enter_collection() {
            self.parse_flow_mapping_body();
            self.depth -= 1;
        }
    }

    fn parse_flow_mapping_body(&mut self) {
        self.builder.start_node(SyntaxKind::Mapping.into());
        self.bump(); // consume `{`

        loop {
            self.eat_flow_trivia();
            if self.at_eof() || self.at(SyntaxKind::RBrace) {
                break;
            }
            match self.current_kind() {
                Some(
                    SyntaxKind::PlainScalar
                    | SyntaxKind::SingleQuotedScalar
                    | SyntaxKind::DoubleQuotedScalar,
                ) => {
                    let before = self.errors.len();
                    self.parse_flow_mapping_entry();
                    self.eat_flow_trivia();
                    // `{a: "q" b}` dropped `b` (#1380). An entry that already
                    // failed has said what is wrong. One `,` ends an entry; a
                    // second one is an entry that is not there.
                    if self.at(SyntaxKind::Comma) {
                        self.bump();
                    } else if self.errors.len() == before
                        && !self.at_eof()
                        && !self.at(SyntaxKind::RBrace)
                    {
                        self.errors.push(ParseError {
                            offset: self.byte_offset,
                            message: "expected ',' or '}' between flow mapping entries".into(),
                        });
                    }
                }
                _ => {
                    self.builder.start_node(SyntaxKind::Error.into());
                    self.errors.push(ParseError {
                        offset: self.byte_offset,
                        message: "unexpected token in flow mapping".into(),
                    });
                    self.bump();
                    self.builder.finish_node();
                }
            }
        }

        if self.at(SyntaxKind::RBrace) {
            self.bump();
        } else {
            self.errors.push(ParseError {
                offset: self.byte_offset,
                message: "expected '}' to close flow mapping".into(),
            });
        }
        self.builder.finish_node();
    }

    /// One `key: value` pair inside a flow mapping. The value ends at the next
    /// `,` or the closing `}` rather than at end of line, which is the whole
    /// difference from the block form.
    fn parse_flow_mapping_entry(&mut self) {
        self.builder.start_node(SyntaxKind::MappingEntry.into());

        self.builder.start_node(SyntaxKind::Key.into());
        self.bump();
        self.builder.finish_node();

        self.eat_spaces();
        let ends = self.tokens[self.pos..]
            .iter()
            .map(|t| t.kind)
            .find(|k| {
                !matches!(
                    k,
                    SyntaxKind::Whitespace | SyntaxKind::Newline | SyntaxKind::Comment
                )
            })
            .is_some_and(|k| matches!(k, SyntaxKind::Comma | SyntaxKind::RBrace));
        if self.at(SyntaxKind::Colon) {
            self.bump();
        } else if ends {
            // `{a, b}`: a key with no value, which YAML reads as null.
            self.builder.finish_node();
            return;
        } else {
            self.errors.push(ParseError {
                offset: self.byte_offset,
                message: "expected ':' after flow mapping key".into(),
            });
            self.builder.finish_node();
            return;
        }
        // The value may start on a later line, after comments (s-separate,
        // §6.7): `{a:\n  c}` is `{a: c}`, not keys `a` and `c` (#1380).
        while self.at(SyntaxKind::Whitespace)
            || self.at(SyntaxKind::Newline)
            || self.at(SyntaxKind::Comment)
        {
            self.bump();
        }

        self.builder.start_node(SyntaxKind::Value.into());
        self.eat_anchor();
        match self.current_kind() {
            Some(SyntaxKind::LBrace) => self.parse_flow_mapping(),
            Some(SyntaxKind::LBracket) => self.parse_flow_sequence(),
            // A quoted value or an alias ends where it does: text after it is the
            // mapping's to judge, never silently part of this value.
            Some(
                SyntaxKind::SingleQuotedScalar | SyntaxKind::DoubleQuotedScalar | SyntaxKind::Alias,
            ) => self.bump(),
            _ => {
                let plain = self.check_flow_value_start();
                // Everything up to the entry boundary. Nested braces/brackets
                // are handled above, so a bare `}` or `,` here really does end
                // the entry.
                loop {
                    while !self.at_eof()
                        && !self.at(SyntaxKind::Comma)
                        && !self.at_flow_bracket()
                        && !self.at(SyntaxKind::Newline)
                        && !self.at(SyntaxKind::Comment)
                    {
                        self.bump();
                    }
                    // A plain value continues on the next line (YAML 1.2
                    // §7.3.3) unless that line starts an entry of its own.
                    // Ending it at the break read `{t: hello\n  world}` as
                    // keys `t` and `world` (#1252).
                    if !(plain && self.at(SyntaxKind::Newline) && self.flow_plain_continues()) {
                        break;
                    }
                    let from = self.pos;
                    while self.at(SyntaxKind::Newline) || self.at(SyntaxKind::Whitespace) {
                        self.bump();
                    }
                    self.refuse_tab_before_continuation(from);
                }
            }
        }
        self.builder.finish_node(); // Value

        self.builder.finish_node(); // MappingEntry
    }

    /// At one of `[` `]` `{` `}`, which end a plain scalar in a flow
    /// collection.
    fn at_flow_bracket(&self) -> bool {
        matches!(
            self.current_kind(),
            Some(
                SyntaxKind::LBracket
                    | SyntaxKind::RBracket
                    | SyntaxKind::LBrace
                    | SyntaxKind::RBrace
            )
        )
    }

    /// At the start of a flow value that is no collection, quoted scalar or
    /// alias. A block indicator cannot start one: `{a: >b}` and `{a: - b}`
    /// read as `b`. Returns whether a plain scalar starts here.
    fn check_flow_value_start(&mut self) -> bool {
        if matches!(
            self.current_kind(),
            Some(
                SyntaxKind::Pipe
                    | SyntaxKind::Gt
                    | SyntaxKind::Dash
                    | SyntaxKind::Colon
                    | SyntaxKind::DirectiveMarker
                    | SyntaxKind::DocumentEnd
            )
        ) {
            self.errors.push(ParseError {
                offset: self.byte_offset,
                message: "a value in a flow collection cannot start with a block indicator: \
                          quote it"
                    .into(),
            });
        }
        if self.at(SyntaxKind::Anchor) {
            self.refuse_two_anchors();
        }
        self.at(SyntaxKind::PlainScalar)
    }

    /// At a Newline inside a flow mapping value: is the next non-blank line
    /// more of the same plain scalar? Not when it closes the mapping, ends
    /// the entry, is a comment, or starts `key:`.
    fn flow_plain_continues(&self) -> bool {
        let mut la = self.pos;
        while self
            .tokens
            .get(la)
            .is_some_and(|t| matches!(t.kind, SyntaxKind::Newline | SyntaxKind::Whitespace))
        {
            la += 1;
        }
        if self.tokens.get(la).map(|t| t.kind) != Some(SyntaxKind::PlainScalar) {
            return false;
        }
        la += 1;
        while self
            .tokens
            .get(la)
            .is_some_and(|t| t.kind == SyntaxKind::Whitespace)
        {
            la += 1;
        }
        self.tokens.get(la).map(|t| t.kind) != Some(SyntaxKind::Colon)
    }

    /// A scalar that starts on the line after its key: the line, then any
    /// continuation lines indented deeper than the key.
    fn parse_next_line_scalar(&mut self, entry_indent: Option<usize>) {
        let quoted = self.check_after_quoted();
        loop {
            while !self.at_eof() && !self.at(SyntaxKind::Newline) && !self.at(SyntaxKind::Comment) {
                self.bump();
            }
            if self.at(SyntaxKind::Comment) {
                self.bump();
            }
            if !(self.at(SyntaxKind::Newline) && self.is_plain_scalar_continuation(entry_indent)) {
                break;
            }
            self.check_comment_before_continuation();
            self.check_quotes_on_continuation();
            if quoted {
                self.check_line_after_quoted();
            }
            self.bump_blank_run();
        }
    }

    /// At the Newline before a line that would continue a value which is a
    /// quoted scalar. A quoted scalar ends at its closing quote, so the line
    /// cannot belong to it, and the value builder took the quoted text and
    /// dropped the line: `k: "q"` then `  more` read as `"q"` (#1259).
    fn check_line_after_quoted(&mut self) {
        // From the Newline here, past it and any blank lines and indentation.
        let mut la = self.pos;
        while self
            .tokens
            .get(la)
            .is_some_and(|t| matches!(t.kind, SyntaxKind::Whitespace | SyntaxKind::Newline))
        {
            la += 1;
        }
        let offset = self.byte_offset
            + self.tokens[self.pos..la]
                .iter()
                .map(|t| t.text.len())
                .sum::<usize>();
        self.errors.push(ParseError {
            offset,
            message: "a quoted value ends at its closing quote, and an alias at its name, so this \
                      line cannot continue it: put the text inside the quotes"
                .into(),
        });
    }

    /// At the Newline before a plain-scalar continuation line. A quote in a
    /// plain scalar is text and quotes nothing, so a ` #` after it starts a
    /// comment and cuts the value there. The lexer takes the quotes for a
    /// scalar and kept the ` #`: other parsers read less, so refuse it.
    fn check_quotes_on_continuation(&mut self) {
        let mut offset = self.byte_offset;
        let mut content = false;
        for t in &self.tokens[self.pos..] {
            match t.kind {
                SyntaxKind::Newline if content => return,
                SyntaxKind::Newline | SyntaxKind::Whitespace => {}
                SyntaxKind::Comment => return,
                SyntaxKind::SingleQuotedScalar | SyntaxKind::DoubleQuotedScalar
                    if [" #", "\t#", "\n#"].iter().any(|h| t.text.contains(h)) =>
                {
                    self.errors.push(ParseError {
                        offset,
                        message: "a quote inside a plain scalar quotes nothing, so the `#` after \
                                  it starts a comment: quote the whole value"
                            .into(),
                    });
                    return;
                }
                _ => content = true,
            }
            offset += t.text.len();
        }
    }

    /// At the Newline before a continuation line: past every blank line, to
    /// the line's first character, so that the look-ahead for the line runs
    /// once.
    fn bump_blank_run(&mut self) {
        while self.at(SyntaxKind::Newline) || self.at(SyntaxKind::Whitespace) {
            self.bump();
        }
    }

    /// At the Newline before a plain-scalar continuation line: a comment
    /// ends a plain scalar (YAML 1.2 §6.6), so a line after `one #c` cannot
    /// continue it. The CST took the line in while the value stopped at the
    /// comment, so `text: one #c\n  three` read as `one` and dropped `three`
    /// without a diagnostic (#1249).
    fn check_comment_before_continuation(&mut self) {
        if self.pos == 0 || self.tokens[self.pos - 1].kind != SyntaxKind::Comment {
            return;
        }
        self.errors.push(ParseError {
            offset: self.byte_offset + self.tokens[self.pos].text.len(),
            message: "a comment ends a plain scalar, so this line cannot continue the value \
                      above it (YAML 1.2 §6.6): move the comment below the value, or join \
                      the lines"
                .into(),
        });
    }

    /// The document is one block scalar. YAML lets its text start at column 0
    /// (§8.1.1.1); this parser wants it indented, and reports such text. A
    /// line starting with `#` was taken for a comment, and the text dropped.
    fn parse_root_block_scalar(&mut self) {
        let start = self.byte_offset;
        self.parse_block_scalar(0);
        let body = self.source_bytes[start..self.byte_offset]
            .iter()
            .position(|b| *b == b'\n')
            .map_or(self.byte_offset, |i| start + i);
        let empty = self.source_bytes[body..self.byte_offset]
            .iter()
            .all(u8::is_ascii_whitespace);
        if empty && self.at(SyntaxKind::Comment) {
            self.errors.push(ParseError {
                offset: self.byte_offset,
                message: "indent the text of a top-level block scalar: at column 0 this line \
                          reads as a comment here and as text in YAML (§8.1.1.1)"
                    .into(),
            });
        }
    }

    /// Without an indentation digit, the first line of text sets a block
    /// scalar's column, and a blank line before it may not hold more spaces
    /// (YAML 1.2 §8.1.1.1). The text was dropped, or read as a comment.
    fn refuse_deeper_leading_blank(&mut self, header: usize, parent: usize, column: usize) {
        let body = self.byte_offset;
        if self.source_bytes[header..body]
            .iter()
            .skip(1)
            .take_while(|b| !b.is_ascii_whitespace())
            .any(u8::is_ascii_digit)
        {
            return;
        }
        let mut at = body;
        for line in self.source_bytes[body..].split_inclusive(|b| *b == b'\n') {
            let spaces = line.iter().take_while(|b| **b == b' ').count();
            if !matches!(line.get(spaces), None | Some(b'\n' | b'\r')) {
                if spaces > parent && spaces < column {
                    self.errors.push(ParseError {
                        offset: at + spaces,
                        message:
                            "a blank line above this one is indented deeper, so the column of \
                                  the block scalar's text is unclear: remove its spaces (YAML 1.2 \
                                  §8.1.1.1)"
                                .into(),
                    });
                }
                return;
            }
            at += line.len();
        }
    }

    /// A block scalar (`|` or `>`). Its content indentation is the explicit
    /// indicator added to `parent_indent` (the enclosing collection's column),
    /// or else, as libyaml scans it, the largest of: the spaces on leading
    /// blank lines, the first content line's spaces, and `parent_indent + 1`.
    /// Only spaces indent; a tab is content. The scalar ends at the first
    /// non-blank line indented less than that (REQ-346): ending only at the
    /// parent's column took in lower-indented comment lines as content.
    fn parse_block_scalar(&mut self, parent_indent: usize) {
        self.builder.start_node(SyntaxKind::BlockScalar.into());
        let header_offset = self.byte_offset;
        self.bump(); // consume `|` or `>`

        // Optional chomp/keep indicator and width, directly after it
        if matches!(
            self.current_kind(),
            Some(SyntaxKind::PlainScalar | SyntaxKind::Dash)
        ) {
            let header = self.tokens[self.pos].text;
            if header.starts_with('#') {
                // `|#c` is not a comment: one needs white space before it (#1258).
                self.errors.push(ParseError {
                    offset: self.byte_offset,
                    message: "a comment after a block scalar header needs a space before it \
                              (YAML 1.2 §6.6)"
                        .into(),
                });
            } else if !valid_block_header(header) {
                self.errors.push(ParseError {
                    offset: self.byte_offset,
                    message: format!(
                        "invalid block scalar header `{header}`: it takes at most one \
                         indentation digit 1-9 and one chomping indicator `+` or `-` \
                         (YAML 1.2 §8.1.1)"
                    ),
                });
            }
            self.bump_as(SyntaxKind::PlainScalar); // chomp indicator like `|+`, `|-`, `|2`
        }
        self.eat_spaces();
        if self.at(SyntaxKind::Comment) {
            self.bump();
        } else if !self.at_eof() && !self.at(SyntaxKind::Newline) {
            // `>- some text` read as an empty scalar.
            self.errors.push(ParseError {
                offset: self.byte_offset,
                message: "invalid block scalar header: the text starts on the line after \
                          `|` or `>` (YAML 1.2 §8.1.1)"
                    .into(),
            });
            while !self.at_eof() && !self.at(SyntaxKind::Newline) {
                self.bump();
            }
        }

        // Consume newline after header
        if self.at(SyntaxKind::Newline) {
            self.bump();
        }

        let content_indent = block_scalar_indent(
            self.source_bytes,
            header_offset,
            self.byte_offset,
            parent_indent,
        );
        self.refuse_deeper_leading_blank(header_offset, parent_indent, content_indent);

        loop {
            if self.at_eof() {
                break;
            }
            let line_start = self.byte_offset;
            let line_end = self.source_bytes[line_start..]
                .iter()
                .position(|b| matches!(b, b'\n' | b'\r'))
                .map_or(self.source_bytes.len(), |i| line_start + i);
            let line = &self.source_bytes[line_start..line_end];
            let spaces = line.iter().take_while(|b| **b == b' ').count();
            let blank = line[spaces..].iter().all(|b| *b == b'\r');
            if !blank && spaces < content_indent {
                // An empty line in a block scalar is spaces only before the
                // content indent (§8.1.1.2); a tab there indents nothing. Now
                // that a blank line between entries is skipped (#1289), this
                // must be refused here or `foo: |` + a tab line passes.
                if line[spaces..]
                    .iter()
                    .all(|b| matches!(b, b'\t' | b' ' | b'\r'))
                {
                    self.errors.push(ParseError {
                        offset: line_start,
                        message: "a tab cannot indent a block scalar's lines (YAML 1.2 §8.1.1.2)"
                            .into(),
                    });
                }
                break;
            }
            // Consume the whole line, its break included.
            while !self.at_eof() && !self.at(SyntaxKind::Newline) {
                self.bump_as(SyntaxKind::BlockScalarLine);
            }
            if self.at(SyntaxKind::Newline) {
                self.bump_as(SyntaxKind::BlockScalarLine);
            }
        }

        self.builder.finish_node();
    }

    // ── Helpers ─────────────────────────────────────────────────────

    /// Check if the next NON-BLANK line after the current Newline is a plain
    /// scalar continuation (indented deeper than `entry_indent`, and not a new
    /// mapping entry, sequence item or comment).
    ///
    /// Blank lines are skipped rather than ending the scalar (REQ-363). YAML
    /// folds a plain scalar across blank lines — each blank line becomes a
    /// `\n` in the value — and PyYAML and serde_yaml both read
    /// `k: para one\n  continues\n\n  para two` as `para one continues\npara
    /// two`. This used to return `false` on a blank line, so `para two` was
    /// re-parsed as a mapping key and failed with "expected ':' after mapping
    /// key". That was loud rather than silent, but it refused valid YAML the
    /// external parser accepted — a regression in waiting for the read-path
    /// migration. Only previously-erroring input changes: a deeper-indented
    /// bare line after a blank line has no other valid reading.
    fn is_plain_scalar_continuation(&self, entry_indent: Option<usize>) -> bool {
        // self.pos should be at a Newline token
        let mut la = self.pos + 1;
        // Skip blank lines: a Newline, optionally preceded by whitespace.
        loop {
            let mut p = la;
            if p < self.tokens.len() && self.tokens[p].kind == SyntaxKind::Whitespace {
                p += 1;
            }
            if p < self.tokens.len() && self.tokens[p].kind == SyntaxKind::Newline {
                la = p + 1;
                continue;
            }
            break;
        }
        let mut line_indent = 0;

        // Measure indent
        if la < self.tokens.len() && self.tokens[la].kind == SyntaxKind::Whitespace {
            let indent = self.tokens[la].text;
            line_indent = indent.len() - indent.trim_start_matches(' ').len();
            la += 1;
        }

        // Must be indented deeper than the mapping entry. A root scalar has
        // no entry (its parent indent is -1), so a line at column 0 continues
        // it: `plain\nspans` is "plain spans" (#1259).
        if entry_indent.is_some_and(|e| line_indent <= e) {
            return false;
        }

        // Must have content (not blank)
        if la >= self.tokens.len() {
            return false;
        }
        match self.tokens[la].kind {
            SyntaxKind::Newline => false, // blank line
            // A more-indented `- …` line inside a plain scalar is text, not a
            // sequence: YAML (and libyaml) fold it into the scalar
            // (yaml-test-suite AB8U). Reading it as a nested sequence split
            // one value into two, silently.
            SyntaxKind::Dash => true,
            SyntaxKind::Comment => false, // comment-only line
            // `...` or `---` at column 0 ends the document, and the root
            // scalar with it.
            SyntaxKind::DocumentEnd | SyntaxKind::DirectiveMarker => false,
            SyntaxKind::PlainScalar
            | SyntaxKind::SingleQuotedScalar
            | SyntaxKind::DoubleQuotedScalar => {
                // Check if it looks like a mapping entry (key followed by colon)
                let mut peek = la + 1;
                while peek < self.tokens.len() && self.tokens[peek].kind == SyntaxKind::Whitespace {
                    peek += 1;
                }
                if peek < self.tokens.len() && self.tokens[peek].kind == SyntaxKind::Colon {
                    return false; // it's a mapping entry, not a continuation
                }
                true
            }
            _ => true, // other content tokens are continuations
        }
    }

    /// Consume a line's leading whitespace. A tab in it, before a block
    /// entry (`- ` or `key:`), is reported: YAML indents with spaces only (§6.1), and rivet
    /// used to count the tab as one column, so the structure it built could
    /// differ from what an editor shows (#1248). Blank and comment-only lines
    /// may hold tabs.
    fn bump_line_indent(&mut self) {
        let Some(tok) = self.current() else { return };
        if tok.kind != SyntaxKind::Whitespace {
            if !matches!(tok.kind, SyntaxKind::Newline | SyntaxKind::Comment) {
                return;
            }
            self.bump();
            return;
        }
        let has_tab = tok.text.contains('\t');
        let at_start = at_line_start(self.source_bytes, self.byte_offset);
        if has_tab && at_start && self.block_entry_at(self.pos + 1) {
            self.errors.push(ParseError {
                offset: self.byte_offset,
                message: "a tab in indentation: YAML indents with spaces only (YAML 1.2 \u{a7}6.1)"
                    .into(),
            });
        }
        self.bump();
    }

    /// Whether the token at `i` starts a block collection entry: a `-` item or
    /// a `key:`. A tab before anything else on the line (a flow collection, a
    /// scalar continuing a value) is separation, which YAML allows
    /// (yaml-test-suite 6CA3, Q5MG, DK95/00).
    fn block_entry_at(&self, i: usize) -> bool {
        match self.tokens.get(i).map(|t| t.kind) {
            Some(SyntaxKind::Dash) => true,
            Some(
                SyntaxKind::PlainScalar
                | SyntaxKind::SingleQuotedScalar
                | SyntaxKind::DoubleQuotedScalar,
            ) => {
                let mut j = i + 1;
                while self.tokens.get(j).map(|t| t.kind) == Some(SyntaxKind::Whitespace) {
                    j += 1;
                }
                self.tokens.get(j).map(|t| t.kind) == Some(SyntaxKind::Colon)
            }
            _ => false,
        }
    }

    /// At the first token of a block scalar value: a quoted scalar or an
    /// alias must end the value, so only spaces, a comment or the line end may
    /// follow it. `k: 'abc' def` used to read as `abc` and drop the rest
    /// (#1246), and so did `k: *x def`. Returns whether it was such a value.
    fn check_after_quoted(&mut self) -> bool {
        let message = match self.current_kind() {
            Some(SyntaxKind::SingleQuotedScalar | SyntaxKind::DoubleQuotedScalar) => {
                "text after a closing quote: a quoted value must end the line \
                 (quote the whole value, or use '' for a quote inside single quotes)"
            }
            Some(SyntaxKind::Alias) => {
                "text after an alias: an alias is the whole value and must end the line"
            }
            _ => return false,
        };
        self.bump();
        self.eat_spaces();
        if !self.at_eof() && !self.at(SyntaxKind::Newline) && !self.at(SyntaxKind::Comment) {
            self.errors.push(ParseError {
                offset: self.byte_offset,
                message: message.into(),
            });
        }
        true
    }

    /// Look ahead to see if there's a colon after the current scalar on the same line.
    fn peek_colon_after_scalar(&self) -> bool {
        let mut i = self.pos + 1;
        while i < self.tokens.len() {
            match self.tokens[i].kind {
                SyntaxKind::Whitespace => i += 1,
                SyntaxKind::Colon => return true,
                SyntaxKind::Newline | SyntaxKind::Comment => return false,
                _ => return false,
            }
        }
        false
    }

    /// At a line start: skip blank lines and every line indented more than
    /// `indent`, stopping before the first line at or left of it (error
    /// recovery).
    fn skip_lines_deeper_than(&mut self, indent: usize) {
        let start = self.byte_offset;
        self.skip_deeper_lines(indent);
        if self.byte_offset > start {
            self.skipped.push((start, self.byte_offset));
        }
    }

    fn skip_deeper_lines(&mut self, indent: usize) {
        loop {
            let mut p = self.pos;
            let mut width = 0;
            if let Some(t) = self.tokens.get(p) {
                if t.kind == SyntaxKind::Whitespace {
                    width = t.text.len();
                    p += 1;
                }
            }
            match self.tokens.get(p).map(|t| t.kind) {
                None => return,
                Some(SyntaxKind::Newline) => self.skip_to_next_line(),
                Some(_) if width > indent => self.skip_to_next_line(),
                Some(_) => return,
            }
        }
    }

    /// Skip tokens until the next newline (for error recovery).
    fn skip_to_next_line(&mut self) {
        while !self.at_eof() {
            if self.at(SyntaxKind::Newline) {
                self.bump();
                return;
            }
            self.bump();
        }
    }
}

// ── Public API ──────────────────────────────────────────────────────────

/// Compute a line-start offset table from source text.
///
/// Returns a `Vec<u32>` where `line_starts[i]` is the byte offset of line `i`.
/// Line 0 starts at offset 0.
pub fn line_starts(source: &str) -> Vec<u32> {
    let mut starts = vec![0u32];
    for (i, b) in source.bytes().enumerate() {
        if b == b'\n' {
            starts.push((i + 1) as u32);
        }
    }
    starts
}

/// Convert a byte offset to (line, column) using a line-starts table.
///
/// Both line and column are 0-based.
pub fn offset_to_line_col(line_starts: &[u32], offset: u32) -> (u32, u32) {
    let line = line_starts
        .partition_point(|&s| s <= offset)
        .saturating_sub(1);
    let col = offset - line_starts[line];
    (line as u32, col)
}

// ── Tests ───────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn syntax_kind_table_matches_discriminants() {
        for (i, kind) in SYNTAX_KINDS.iter().enumerate() {
            assert_eq!(
                *kind as usize, i,
                "{kind:?} is out of place in SYNTAX_KINDS"
            );
            let raw = rowan::SyntaxKind(u16::try_from(i).unwrap());
            assert_eq!(<YamlLanguage as rowan::Language>::kind_from_raw(raw), *kind);
        }
    }

    fn parse_and_check(source: &str) -> SyntaxNode {
        let (green, errors) = parse(source);
        let root = SyntaxNode::new_root(green);
        // Lossless round-trip
        assert_eq!(
            root.text().to_string(),
            source,
            "round-trip failed for:\n{source}"
        );
        if !errors.is_empty() {
            panic!("unexpected parse errors: {errors:?}");
        }
        root
    }

    /// The `...` document-end marker is one token of exactly three dots; two
    /// dots, or dots with something between them, are not a marker, and input
    /// that ends in `..` must not read past its end. The nightly mutation sweep
    /// found every mutant of this lexer arm alive: nothing tested it.
    // rivet: verifies REQ-028
    #[test]
    fn lexes_the_document_end_marker_and_only_it() {
        let kinds = |src: &str| -> Vec<(SyntaxKind, String)> {
            lex(src)
                .into_iter()
                .map(|t| (t.kind, t.text.to_string()))
                .collect()
        };
        let ends = |src: &str| {
            kinds(src)
                .into_iter()
                .filter(|(k, _)| *k == SyntaxKind::DocumentEnd)
                .map(|(_, t)| t)
                .collect::<Vec<_>>()
        };
        assert_eq!(ends("a: 1\n...\n"), vec!["..."]);
        // The marker is followed by exactly what came after it.
        let after: Vec<SyntaxKind> = kinds("a: 1\n...\nb")
            .into_iter()
            .skip_while(|(k, _)| *k != SyntaxKind::DocumentEnd)
            .map(|(k, _)| k)
            .collect();
        assert_eq!(after.len(), 3, "{after:?}");
        assert_eq!(after[0], SyntaxKind::DocumentEnd);
        for not_a_marker in ["a: 1\n.x.\n", "a: 1\n..x\n", "a: 1\nx.. \n", "a: 1\n.."] {
            assert!(ends(not_a_marker).is_empty(), "{not_a_marker:?}");
        }
    }

    /// A document SEPARATOR must be diagnosed; a document START must not be.
    ///
    /// `parse_root` skips one leading `---` and then consumes the rest of the
    /// token stream, so a second document used to be swallowed in silence.
    /// Lives here rather than only in tests/yaml_edge_cases.rs because the
    /// mutation gate runs `-- --lib`: an integration-only test leaves this
    /// guard invisible to it.
    ///
    /// rivet: verifies REQ-321
    #[test]
    fn document_separator_is_reported_once() {
        let (_g, errors) = parse("a: 1\n---\nb: 2\n");
        // Exactly one, not merely at least one. Reporting per remaining token
        // would bury the real diagnostic under a wall of duplicates.
        assert_eq!(
            errors.len(),
            1,
            "expected exactly one multi-doc error, got {errors:?}"
        );
        assert!(
            errors[0].message.contains("more than one document"),
            "wrong error: {:?}",
            errors[0].message
        );
    }

    /// Two separators are still one report, and the offset points at the FIRST
    /// one — the place a reader has to edit.
    ///
    /// rivet: verifies REQ-321
    #[test]
    fn repeated_separators_report_once_at_the_first() {
        let src = "a: 1\n---\nb: 2\n---\nc: 3\n";
        let (_g, errors) = parse(src);
        assert_eq!(errors.len(), 1, "expected one report, got {errors:?}");
        assert_eq!(
            errors[0].offset,
            src.find("---").expect("separator present"),
            "offset should point at the first separator"
        );
    }

    /// A LEADING `---` is ordinary single-document YAML.
    ///
    /// rivet: verifies REQ-321
    #[test]
    fn leading_document_start_is_not_an_error() {
        parse_and_check("---\na: 1\n");
    }

    #[test]
    fn simple_mapping() {
        parse_and_check("key: value\n");
    }

    /// Regression: a comment-only line inside a mapping must not produce
    /// "expected mapping key, found Some(Comment)". The LSP YAML parser
    /// surfaced a false-positive diagnostic on every CI workflow file
    /// (.github/workflows/*.yml) where line-leading comments are common.
    #[test]
    fn mapping_with_comment_only_line() {
        parse_and_check("key1: value1\n# leading comment line\nkey2: value2\n");
    }

    #[test]
    fn mapping_with_indented_comment_line() {
        parse_and_check("parent:\n  child1: 1\n  # mid comment\n  child2: 2\n");
    }

    #[test]
    fn mapping_with_inline_trailing_comment_on_value() {
        parse_and_check("key: value # trailing\n");
    }

    #[test]
    fn nested_mapping() {
        parse_and_check("parent:\n  child: value\n  other: stuff\n");
    }

    #[test]
    fn sequence() {
        parse_and_check("items:\n  - one\n  - two\n  - three\n");
    }

    #[test]
    fn mapping_in_sequence() {
        parse_and_check(
            "artifacts:\n  - id: REQ-001\n    title: First\n  - id: REQ-002\n    title: Second\n",
        );
    }

    #[test]
    fn flow_sequence() {
        parse_and_check("tags: [foo, bar, baz]\n");
    }

    #[test]
    fn block_scalar_literal() {
        parse_and_check("description: |\n  Line one\n  Line two\n");
    }

    #[test]
    fn block_scalar_folded() {
        parse_and_check("description: >\n  Folded line one\n  Folded line two\n");
    }

    #[test]
    fn comments_preserved() {
        let source = "# Top comment\nkey: value # inline\n";
        parse_and_check(source);
    }

    #[test]
    fn quoted_strings() {
        parse_and_check("single: 'hello world'\ndouble: \"hello world\"\n");
    }

    #[test]
    fn empty_value() {
        parse_and_check("key:\n");
    }

    #[test]
    fn document_start_marker() {
        parse_and_check("---\nkey: value\n");
    }

    #[test]
    fn complex_stpa_structure() {
        let source = "\
losses:
  - id: L-001
    title: Loss of vehicle control
    description: >
      Driver loses ability to control vehicle trajectory.
    stakeholders: [driver, passengers]

hazards:
  - id: H-001
    title: Unintended acceleration
    losses: [L-001]
";
        parse_and_check(source);
    }

    #[test]
    fn generic_artifacts() {
        let source = "\
artifacts:
  - id: REQ-001
    type: requirement
    title: First requirement
    status: draft
    tags: [core, safety]
    links:
      - type: satisfies
        target: FEAT-001
    fields:
      priority: must
";
        parse_and_check(source);
    }

    #[test]
    fn line_starts_computation() {
        let source = "line0\nline1\nline2\n";
        let starts = line_starts(source);
        assert_eq!(starts, vec![0, 6, 12, 18]);
    }

    #[test]
    fn offset_to_line_col_basic() {
        let source = "abc\ndef\nghi\n";
        let starts = line_starts(source);
        assert_eq!(offset_to_line_col(&starts, 0), (0, 0)); // 'a'
        assert_eq!(offset_to_line_col(&starts, 4), (1, 0)); // 'd'
        assert_eq!(offset_to_line_col(&starts, 5), (1, 1)); // 'e'
        assert_eq!(offset_to_line_col(&starts, 8), (2, 0)); // 'g'
    }

    #[test]
    fn url_in_value_not_split() {
        // Colon inside URL should not be treated as mapping separator
        parse_and_check("homepage: http://example.com\n");
    }

    #[test]
    fn colon_in_value() {
        parse_and_check("title: This is a title: with colon\n");
    }

    #[test]
    fn comma_in_sequence_item() {
        parse_and_check(
            "process-model:\n  - Current state of local files\n  - Pending changes, unresolved conflicts\n  - Coverage completeness\n",
        );
    }

    #[test]
    fn comment_between_sequence_items() {
        parse_and_check("items:\n  - one\n  # comment\n  - two\n");
    }

    #[test]
    fn comment_between_mapping_items_in_sequence() {
        parse_and_check(
            "controllers:\n  # first\n  - id: CTRL-1\n    name: First\n  # second\n  - id: CTRL-2\n    name: Second\n",
        );
    }

    #[test]
    fn multiline_plain_scalar() {
        parse_and_check("fields:\n  alt: Rejected because it\n    requires separate deploy.\n");
    }

    #[test]
    fn multiline_plain_scalar_nested() {
        parse_and_check(
            "items:\n  - id: X\n    fields:\n      alt: Rejected because it\n        requires separate deploy.\n\n  - id: Y\n    title: Next\n",
        );
    }

    /// Regression (#570): a plain (unquoted) multi-line scalar used as a
    /// *sequence item* that wraps onto an indented continuation line. The
    /// continuation was misread as a new mapping key
    /// ("expected ':' after mapping key" / "expected mapping key, found
    /// Some(Dash)"). This is the dominant shape in STPA `causal-factors:` /
    /// wrapped `scenario` lists. Valid YAML — PyYAML/serde_yaml accept it.
    #[test]
    fn multiline_plain_scalar_sequence_item() {
        parse_and_check(
            "causal-factors:\n  - Base offset calculation uses defined_function_count instead of\n    total_function_count (imports plus defined)\n",
        );
    }

    /// The continuation absorb must not swallow a following sibling item or a
    /// deeper nested mapping: a wrapped item, then a single-line sibling, then
    /// a `- id:`-style mapping item must all parse cleanly.
    #[test]
    fn multiline_plain_scalar_sequence_item_then_siblings() {
        parse_and_check(
            "items:\n  - first item that wraps onto\n    a second line\n  - second single-line item\n  - id: X\n    title: a mapping item\n",
        );
    }

    #[test]
    fn mermaid_in_block_scalar() {
        parse_and_check(
            "diagram: |\n  graph LR\n    A[Rivet] -->|OSLC| B[Polar]\n    style A fill:#e8f4fd\n",
        );
    }

    #[test]
    fn parse_actual_hazards_file() {
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../safety/stpa/hazards.yaml"),
        )
        .unwrap();
        let (green, errors) = parse(&source);
        let root = SyntaxNode::new_root(green);
        assert_eq!(root.text().to_string(), source, "round-trip broken");

        fn count_kind(node: &SyntaxNode, kind: SyntaxKind) -> usize {
            let mut n = if node.kind() == kind { 1 } else { 0 };
            for c in node.children() {
                n += count_kind(&c, kind);
            }
            n
        }
        assert_eq!(
            count_kind(&root, SyntaxKind::Error),
            0,
            "should have no Error nodes"
        );
        assert!(errors.is_empty(), "should have no parse errors: {errors:?}");
        assert_eq!(
            count_kind(&root, SyntaxKind::SequenceItem),
            36,
            "should have 36 sequence items (24 hazards + 12 sub-hazards)"
        );
    }

    #[test]
    fn stpa_hazard_sequence() {
        // Exact pattern from hazards.yaml: folded block scalar + flow seq value
        parse_and_check(
            "hazards:\n\
             \x20\x20- id: H-4\n\
             \x20\x20\x20\x20title: Rivet imports mismatched data\n\
             \x20\x20\x20\x20description: >\n\
             \x20\x20\x20\x20\x20\x20Artifact types from external tools are\n\
             \x20\x20\x20\x20\x20\x20mapped incorrectly to Rivet's schema.\n\
             \x20\x20\x20\x20losses: [L-1, L-3]\n\
             \n\
             \x20\x20- id: H-5\n\
             \x20\x20\x20\x20title: Concurrent modification\n\
             \x20\x20\x20\x20losses: [L-1, L-3, L-6]\n",
        );
    }

    // ── Flow mappings (REQ-346) ─────────────────────────────────────
    //
    // `yaml_cst` had a `FlowSequence` node and no `FlowMapping`, so a flow
    // mapping produced neither a mapping nor an error — the data simply was
    // not there. On rivet's own corpus that silently cost the provenance of
    // eighteen artifacts (REQ-348's differential gate found it). These live in
    // the module rather than in `tests/` because the mutation gate runs
    // `--lib` and cannot see integration tests.

    /// Walk `node` and collect every `Key: Value` pair, so a test can assert
    /// the SHAPE the parser built rather than only that it round-tripped.
    /// Round-tripping proves nothing here: the pre-fix parser round-tripped
    /// flow mappings perfectly while extracting nothing from them.
    fn collect_entries(node: &SyntaxNode) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for d in node.descendants() {
            if d.kind() != SyntaxKind::MappingEntry {
                continue;
            }
            let key = d
                .children()
                .find(|c| c.kind() == SyntaxKind::Key)
                .map(|k| k.text().to_string().trim().to_string());
            let value = d
                .children()
                .find(|c| c.kind() == SyntaxKind::Value)
                .map(|v| v.text().to_string().trim().to_string());
            if let (Some(k), Some(v)) = (key, value) {
                out.push((k, v));
            }
        }
        out
    }

    // rivet: verifies REQ-353
    /// A plain scalar folds across a blank line instead of ending there
    /// (REQ-363). Before, `para two` was re-parsed as a key with no colon.
    // ── REQ-364: quoted scalars spanning lines ──────────────────────────

    // rivet: verifies REQ-364
    #[test]
    fn a_multi_line_quoted_scalar_is_one_token() {
        for (src, kind, text) in [
            (
                "k: 'alpha\n  gamma'\nafter: sentinel\n",
                SyntaxKind::SingleQuotedScalar,
                "'alpha\n  gamma'",
            ),
            (
                "k: \"alpha\\\n\n  gamma\"\nafter: sentinel\n",
                SyntaxKind::DoubleQuotedScalar,
                "\"alpha\\\n\n  gamma\"",
            ),
        ] {
            let tokens = lex(src);
            assert!(
                tokens.iter().any(|t| t.kind == kind && t.text == text),
                "expected one {kind:?} token {text:?}, got {:?}",
                tokens.iter().map(|t| (t.kind, t.text)).collect::<Vec<_>>()
            );
            let root = parse_and_check(src);
            assert!(
                collect_entries(&root)
                    .iter()
                    .any(|(k, v)| k == "after" && v == "sentinel"),
                "the key after a multi-line quoted scalar must parse as its own entry"
            );
        }
    }

    /// The OTHER quote character is ordinary content, and `\` escapes only
    /// inside double quotes. Dropping either guard in `scan_quoted_scalar`
    /// ends the token early or runs it past its closing quote; PR-diff
    /// mutation testing on #976 reported all four as survivors, because the
    /// integration gate that covers them is not a `--lib` test.
    // rivet: verifies REQ-364
    #[test]
    fn a_quote_of_the_other_kind_stays_inside_the_scalar() {
        for (src, kind, text) in [
            // An apostrophe inside a double-quoted scalar.
            (
                "k: \"it's here\"\n",
                SyntaxKind::DoubleQuotedScalar,
                "\"it's here\"",
            ),
            // A double quote inside a single-quoted scalar.
            (
                "k: 'say \"hi\" now'\n",
                SyntaxKind::SingleQuotedScalar,
                "'say \"hi\" now'",
            ),
            // `\"` is an escape: the token ends at the LAST quote.
            (
                "k: \"a\\\"b\"\n",
                SyntaxKind::DoubleQuotedScalar,
                "\"a\\\"b\"",
            ),
            // `\` is NOT an escape in single quotes, so this closes.
            ("k: 'C:\\'\n", SyntaxKind::SingleQuotedScalar, "'C:\\'"),
        ] {
            let tokens = lex(src);
            assert!(
                tokens.iter().any(|t| t.kind == kind && t.text == text),
                "expected one {kind:?} token {text:?}, got {:?}",
                tokens.iter().map(|t| (t.kind, t.text)).collect::<Vec<_>>()
            );
        }
    }

    /// An escaped line break obeys the same continuation rule as a plain one.
    /// Reading the byte AFTER the backslash is what distinguishes them: read
    /// the wrong byte and `\` + break is consumed as an ordinary escape, the
    /// rule never runs, and the scan runs on into the following lines.
    ///
    /// The swallowed line must itself carry a quote for that to show: with the
    /// rule skipped, the scan closes on THAT quote. Without one, the scan hits
    /// the next break, the rule refuses there instead, and the damage is
    /// masked — which is why the first version of this test could not kill the
    /// mutants #976 reported.
    // rivet: verifies REQ-364
    #[test]
    fn an_escaped_break_does_not_consume_the_line_after_it() {
        let src = "fields:\n  k: \"alpha\\\nafter: \"sentinel\"\n";
        let (green, _errors) = parse(src);
        let root = SyntaxNode::new_root(green);
        assert_eq!(root.text().to_string(), src, "round-trip failed");
        let entries = collect_entries(&root);
        assert!(
            entries.iter().any(|(k, _)| k == "after"),
            "the key on the line after an escaped break must stay a key: {entries:?}"
        );
    }

    // rivet: verifies REQ-364
    #[test]
    fn an_escaped_break_before_a_shallower_line_does_not_continue() {
        let src = "fields:\n  k: \"alpha\\\nafter: sentinel\n  z: \"q\"\n";
        let (green, _errors) = parse(src);
        let root = SyntaxNode::new_root(green);
        assert_eq!(root.text().to_string(), src, "round-trip failed");
        assert!(
            collect_entries(&root)
                .iter()
                .any(|(k, v)| k == "after" && v == "sentinel"),
            "a line at column 0 cannot continue a scalar opened at indent 2: {:?}",
            collect_entries(&root)
        );
    }

    /// The continuation line must be indented STRICTLY deeper, so a line one
    /// space deeper continues. Measuring the indent from one byte past the
    /// break undercounts it by one and refuses exactly this case.
    // rivet: verifies REQ-364
    #[test]
    fn a_continuation_one_space_deeper_still_continues() {
        let src = "fields:\n  k: 'alpha\n   gamma'\n  after: sentinel\n";
        let root = parse_and_check(src);
        let entries = collect_entries(&root);
        assert!(
            entries.iter().any(|(k, v)| k == "k" && v.contains("gamma")),
            "indent 3 is deeper than the opening line's 2: {entries:?}"
        );
        assert!(entries.iter().any(|(k, v)| k == "after" && v == "sentinel"));
    }

    /// CRLF input reaches the `\r` half of the break handling, which no
    /// LF-only test executes at all.
    // rivet: verifies REQ-364
    #[test]
    fn a_multi_line_quoted_scalar_folds_a_crlf_break() {
        let src = "fields:\r\n  k: 'alpha\r\n    gamma'\r\n  after: sentinel\r\n";
        let tokens = lex(src);
        assert!(
            tokens
                .iter()
                .any(|t| t.kind == SyntaxKind::SingleQuotedScalar
                    && t.text == "'alpha\r\n    gamma'"),
            "expected one CRLF-spanning quoted token, got {:?}",
            tokens.iter().map(|t| (t.kind, t.text)).collect::<Vec<_>>()
        );
        let root = parse_and_check(src);
        assert!(
            collect_entries(&root)
                .iter()
                .any(|(k, v)| k == "after" && v == "sentinel")
        );
    }

    /// The continuation rule is STRICTLY deeper than the opening line. With
    /// `>=`, the unclosed `'it` below continues onto `after:` (same
    /// indentation) and closes on the quote in `z: 'q'`, swallowing a key.
    // rivet: verifies REQ-364
    #[test]
    fn an_unclosed_quote_does_not_swallow_a_sibling_key() {
        for src in [
            "fields:\n  k: 'it\n  after: sentinel\n  z: 'q'\n",
            "fields:\n  k: \"C:\\\"\n  after: sentinel\n  z: \"q\"\n",
        ] {
            // An unclosed quote is not valid YAML, so errors are allowed here;
            // the tree must still be lossless and keep the sibling key.
            let (green, _errors) = parse(src);
            let root = SyntaxNode::new_root(green);
            assert_eq!(root.text().to_string(), src, "round-trip failed");
            assert!(
                collect_entries(&root)
                    .iter()
                    .any(|(k, v)| k == "after" && v == "sentinel"),
                "an unclosed quote must not run into the sibling key: {src:?} -> {:?}",
                collect_entries(&root)
            );
        }
    }

    /// The lexer also tokenizes block scalar bodies, so a quote in prose is
    /// where a multi-line scan could run away. The body is deeper than the
    /// key after it, so the rule stops the scan at the end of the body.
    // rivet: verifies REQ-364
    #[test]
    fn a_quote_in_a_block_body_does_not_swallow_the_next_key() {
        let src = "fields:\n  k: |\n    Rivet's rule\n    don't 'x\n  after: sentinel\n  z: 'q'\n";
        let (_green, errors) = parse(src);
        assert!(errors.is_empty(), "valid YAML: {errors:?}");
        let root = parse_and_check(src);
        assert!(
            collect_entries(&root)
                .iter()
                .any(|(k, v)| k == "after" && v == "sentinel"),
            "a quote inside a block body must not swallow the key after the block: {:?}",
            collect_entries(&root)
        );
    }

    // rivet: verifies REQ-363
    #[test]
    fn plain_scalar_continues_across_a_blank_line() {
        let src = "fields:\n  k: para one\n    continues\n\n    para two\n  after: sentinel\n";
        let (_green, errors) = parse(src);
        assert!(
            errors.is_empty(),
            "a blank line inside a plain scalar is valid YAML: {errors:?}"
        );
        let root = parse_and_check(src);
        let entries = collect_entries(&root);
        assert!(
            entries.iter().any(|(k, v)| k == "after" && v == "sentinel"),
            "the entry after the folded scalar must still parse as its own key: {entries:?}"
        );
    }

    /// A comment-only line ENDS a plain scalar; it is never part of the value.
    ///
    /// This asserts the CST STRUCTURE rather than an extracted value, and that
    /// is deliberate. The HIR folding in `yaml_hir::scalar_text` also refuses to
    /// resume a scalar at a comment, so the two layers mask each other: letting
    /// the CST admit a comment line leaves every extracted value unchanged
    /// (the HIR guard catches it), and removing the HIR guard changes nothing
    /// either (the CST never admits one). Both mutations survived every
    /// value-level test. Only a structural assertion sees this layer alone.
    ///
    /// PyYAML reads both documents here as `k = "one"` / `k = "one two"`, with
    /// `after = "sentinel"` intact.
    // rivet: verifies REQ-363
    #[test]
    fn a_comment_line_is_never_inside_a_plain_scalar_value_node() {
        for src in [
            "fields:\n  k: one\n    # a comment\n  after: sentinel\n",
            "fields:\n  k: one\n    two\n    # a comment\n  after: sentinel\n",
        ] {
            let root = parse_and_check(src);
            let k_value = root
                .descendants()
                .filter(|d| d.kind() == SyntaxKind::MappingEntry)
                .find(|e| {
                    e.children()
                        .find(|c| c.kind() == SyntaxKind::Key)
                        .is_some_and(|k| k.text().to_string().trim() == "k")
                })
                .and_then(|e| e.children().find(|c| c.kind() == SyntaxKind::Value))
                .expect("k's Value node");
            let text = k_value.text().to_string();
            assert!(
                !text.contains('#'),
                "a comment-only line must end the plain scalar, not join its Value node: {text:?}"
            );
            assert!(
                collect_entries(&root)
                    .iter()
                    .any(|(k, v)| k == "after" && v == "sentinel"),
                "the following key must still parse as its own entry"
            );
        }
    }

    /// Trailing blank lines before a LESS-indented key are not a continuation:
    /// skipping blanks must not reach past the end of the value.
    // rivet: verifies REQ-363
    #[test]
    fn plain_scalar_continues_across_a_whitespace_only_line() {
        // A blank line holding only spaces is still blank. cargo-mutants on
        // #970 showed the lookahead's whitespace skip was untested: every blank
        // line in the other tests is an empty `\n`. Without the skip, the
        // whitespace-only line ends the scalar and `para two` fails to parse.
        let src = "fields:\n  k: para one\n    continues\n   \n    para two\n  after: sentinel\n";
        let (_green, errors) = parse(src);
        assert!(
            errors.is_empty(),
            "a whitespace-only line inside a plain scalar is valid YAML: {errors:?}"
        );
        let root = parse_and_check(src);
        assert!(
            collect_entries(&root)
                .iter()
                .any(|(k, v)| k == "k" && v.contains("para two")),
            "the continuation after the whitespace-only line must stay in k's value: {:?}",
            collect_entries(&root)
        );
        assert!(
            collect_entries(&root)
                .iter()
                .any(|(k, v)| k == "after" && v == "sentinel")
        );
    }

    // rivet: verifies REQ-363
    #[test]
    fn blank_lines_before_a_sibling_key_do_not_join_it() {
        let root = parse_and_check("fields:\n  k: value\n\n\n  after: sentinel\n");
        let entries = collect_entries(&root);
        assert!(
            entries.contains(&("k".to_owned(), "value".to_owned())),
            "{entries:?}"
        );
        assert!(
            entries.contains(&("after".to_owned(), "sentinel".to_owned())),
            "{entries:?}"
        );
    }

    #[test]
    fn flow_mapping_as_value() {
        let root = parse_and_check("provenance: {created-by: ai-assisted, model: m}\n");
        let entries = collect_entries(&root);
        assert!(
            entries.contains(&("created-by".to_owned(), "ai-assisted".to_owned())),
            "flow entries not extracted: {entries:?}"
        );
        assert!(
            entries.contains(&("model".to_owned(), "m".to_owned())),
            "the LAST entry is the one a value-terminator bug drops: {entries:?}"
        );
    }

    /// The value of a flow entry must stop at `,` / `}`. If it ran to end of
    /// line as the block form does, the first value would swallow the rest of
    /// the mapping and the later keys would vanish.
    #[test]
    fn flow_mapping_value_stops_at_entry_boundary() {
        let root = parse_and_check("p: {a: one, b: two}\n");
        let entries = collect_entries(&root);
        assert!(
            entries.contains(&("a".to_owned(), "one".to_owned())),
            "{entries:?}"
        );
        assert!(
            entries.contains(&("b".to_owned(), "two".to_owned())),
            "{entries:?}"
        );
    }

    // rivet: verifies REQ-353
    #[test]
    fn flow_mapping_as_sequence_item() {
        let root = parse_and_check("artifacts:\n  - {id: R-1, type: requirement}\n");
        let entries = collect_entries(&root);
        assert!(
            entries.contains(&("id".to_owned(), "R-1".to_owned())),
            "{entries:?}"
        );
        assert!(
            entries.contains(&("type".to_owned(), "requirement".to_owned())),
            "{entries:?}"
        );
    }

    #[test]
    fn flow_mapping_emits_a_mapping_node() {
        // Deliberate design choice, not an accident: reusing `Mapping` is what
        // lets every existing HIR walker read flow mappings without knowing
        // flow exists. A distinct kind would mean each consumer that forgot to
        // handle it reads nothing — the failure being fixed here.
        let root = parse_and_check("p: {a: 1}\n");
        assert!(
            root.descendants().any(|d| d.kind() == SyntaxKind::Mapping),
            "a flow mapping must produce a Mapping node"
        );
    }

    #[test]
    fn flow_mapping_nested_in_flow_mapping() {
        let root = parse_and_check("p: {outer: {inner: v}, after: x}\n");
        let entries = collect_entries(&root);
        assert!(
            entries.contains(&("inner".to_owned(), "v".to_owned())),
            "{entries:?}"
        );
        assert!(
            entries.contains(&("after".to_owned(), "x".to_owned())),
            "the entry AFTER a nested mapping is what a mis-counted brace drops: {entries:?}"
        );
    }

    #[test]
    fn flow_sequence_inside_flow_mapping() {
        let root = parse_and_check("p: {losses: [L-1, L-3], after: x}\n");
        let entries = collect_entries(&root);
        assert!(
            entries.contains(&("after".to_owned(), "x".to_owned())),
            "a flow sequence must not swallow the rest of the mapping: {entries:?}"
        );
    }

    /// `a{b: c}` is a block mapping whose key happens to contain a brace, not
    /// a flow mapping. Making `{` a plain-scalar break byte broke exactly this
    /// and emitted two spurious diagnostics; the probe that found it compared
    /// both lexer variants side by side.
    #[test]
    fn braces_inside_a_key_do_not_create_structure() {
        parse_and_check("a{b: c}\n");
    }

    /// A flow mapping as an element of a flow sequence. `parse_flow_sequence`
    /// already recursed for a nested `[`; `{` fell to the error arm and
    /// produced three "unexpected token in flow sequence" diagnostics.
    #[test]
    fn flow_mapping_inside_flow_sequence() {
        let root = parse_and_check("x: [a, {b: c}, d]\n");
        let entries = collect_entries(&root);
        assert!(
            entries.contains(&("b".to_owned(), "c".to_owned())),
            "{entries:?}"
        );
    }

    #[test]
    fn flow_mapping_empty() {
        let root = parse_and_check("p: {}\n");
        assert!(root.descendants().any(|d| d.kind() == SyntaxKind::Mapping));
    }

    #[test]
    fn flow_mapping_unclosed_is_an_error_not_a_silent_drop() {
        let source = "p: {a: 1\n";
        let (green, errors) = parse(source);
        let root = SyntaxNode::new_root(green);
        assert_eq!(root.text().to_string(), source, "round-trip");
        assert!(
            errors.iter().any(|e| e.message.contains("flow mapping")),
            "an unclosed flow mapping must be diagnosed: {errors:?}"
        );
    }

    /// `{` became a lexer token and a plain-scalar break byte. A brace INSIDE a
    /// block-style value must still reassemble into the value, the way commas
    /// and brackets already do.
    #[test]
    fn braces_inside_a_block_value_are_not_a_flow_mapping() {
        let root = parse_and_check("title: use {braces} inline here\n");
        let value = root
            .descendants()
            .find(|d| d.kind() == SyntaxKind::Value)
            .expect("value node");
        assert_eq!(value.text().to_string().trim(), "use {braces} inline here");
    }

    #[test]
    fn error_recovery_on_bad_input() {
        let source = "good: value\n][invalid\nbetter: ok\n";
        let (green, errors) = parse(source);
        let root = SyntaxNode::new_root(green);
        // Round-trip still works
        assert_eq!(root.text().to_string(), source);
        // But there should be errors
        assert!(!errors.is_empty(), "should have parse errors");
    }

    // ── #1209: under-indented double-quoted continuation ────────────

    /// The shape synth's artifacts used: an escaped line break whose next line
    /// is indented LESS than the key that opened the quote. YAML 1.2 rejects
    /// it (yaml-test-suite QB6E); rivet does too, and must say why, at the
    /// offending line, instead of "expected ':' after mapping key".
    const SYNTH_1209: &str = "artifacts:\n  - id: RQ-1\n    type: requirement\n    title: \"first half \\\n  \\ second half\"\n    status: draft\n";

    fn line_of(src: &str, offset: usize) -> usize {
        1 + src[..offset].matches('\n').count()
    }

    #[test]
    fn under_indented_double_quote_leads_with_a_precise_error() {
        let (_, errors) = parse(SYNTH_1209);
        let first = errors
            .first()
            .expect("an under-indented continuation is an error");
        assert_eq!(
            first.message,
            "double-quoted scalar opened on line 4 is not closed: this continuation \
             line is indented 2 spaces, but a quoted scalar's continuation lines must \
             be indented deeper than the line it opened on (4 spaces; YAML 1.2 \u{a7}7.3, \
             yaml-test-suite QB6E). Indent the continuation lines further, or join the \
             scalar onto one line"
        );
        assert_eq!(
            line_of(SYNTH_1209, first.offset),
            5,
            "points at the continuation line"
        );
        assert_eq!(&SYNTH_1209[first.offset..first.offset + 2], "\\ ");
        // The parser's own error on that line is still reported, just not
        // first: the continuation sits at a column no mapping uses (#1247).
        assert!(
            errors[1..]
                .iter()
                .any(|e| line_of(SYNTH_1209, e.offset) == 5
                    && e.message.contains("indentation must match a key above it")),
            "{errors:?}"
        );
    }

    /// Each under-indented scalar is explained at its own line, not only the
    /// first one in the file (synth's files had two each).
    #[test]
    fn every_under_indented_scalar_is_explained() {
        let src = format!("{SYNTH_1209}    note: \"again \\\n  \\ here\"\n");
        let (_, errors) = parse(&src);
        let lines: Vec<usize> = errors
            .iter()
            .filter(|e| e.message.starts_with("double-quoted scalar opened on line"))
            .map(|e| line_of(&src, e.offset))
            .collect();
        assert_eq!(lines, vec![5, 8], "{errors:?}");
    }

    #[test]
    fn spec_case_qb6e_gets_the_precise_error() {
        let src = "---\nquoted: \"a\nb\nc\"\n";
        let (_, errors) = parse(src);
        let first = errors.first().expect("QB6E is an error case");
        assert!(
            first.message.starts_with("double-quoted scalar opened on line 2 is not closed: this continuation line is indented 0 spaces"),
            "{errors:?}"
        );
        assert_eq!(line_of(src, first.offset), 3);
    }

    #[test]
    fn from_str_reports_the_precise_error() {
        let err = crate::from_str::<crate::Value>(SYNTH_1209).expect_err("must not parse");
        let msg = err.to_string();
        assert!(
            msg.contains("double-quoted scalar opened on line 4 is not closed"),
            "{msg}"
        );
        assert!(!msg.contains("expected ':' after mapping key"), "{msg}");
    }

    /// The hint is not an error on its own: an unclosed `"` inside block-scalar
    /// prose is text, and a document that parses cleanly stays clean.
    #[test]
    fn an_unclosed_double_quote_in_block_prose_adds_no_error() {
        let src = "k: |\n  \"stop, he said\n  and left\nafter: v\n";
        // The scan does stop on the same-indent line, so a hint exists...
        let (_, hints) = lex_with_hints(src);
        assert_eq!(hints.len(), 1, "{hints:?}");
        // ...but a clean parse never surfaces it.
        let (_, errors) = parse(src);
        assert!(errors.is_empty(), "{errors:?}");
        let v: crate::Value = crate::from_str(src).expect("valid YAML");
        assert_eq!(v["k"].as_str(), Some("\"stop, he said\nand left\n"));
        assert_eq!(v["after"].as_str(), Some("v"));
    }

    /// Indented deeper than the opening line, the same scalar is valid and
    /// reads as YAML 1.2 says: the escaped break and the next line's indent
    /// are removed, the escaped space stays.
    #[test]
    fn a_deeper_continuation_still_parses() {
        let src = SYNTH_1209.replace("\n  \\ second", "\n      \\ second");
        let v: crate::Value = crate::from_str(&src).expect("valid YAML");
        assert_eq!(
            v["artifacts"][0]["title"].as_str(),
            Some("first half  second half")
        );
    }

    // ── #1246 / #1247: silent truncation and re-parenting ───────────

    fn errors_of(src: &str) -> Vec<String> {
        parse(src).1.into_iter().map(|e| e.message).collect()
    }

    fn value_of(src: &str) -> crate::Value {
        crate::from_str::<crate::Value>(src).unwrap_or_else(|e| panic!("{src:?}: {e}"))
    }

    // rivet: verifies REQ-346
    #[test]
    fn text_after_a_closing_quote_is_an_error() {
        for src in [
            "k: 'abc' def\n",
            "k: 'it's'\n",
            "k: \"abc\" def\n",
            "- 'abc' def\n",
            "k:\n  'abc' def\n",
            "\"a\":1\n",
        ] {
            let errs = errors_of(src);
            assert!(
                errs.iter()
                    .any(|m| m.starts_with("text after a closing quote")),
                "{src:?}: {errs:?}"
            );
            assert!(crate::from_str::<crate::Value>(src).is_err(), "{src:?}");
        }
    }

    // rivet: verifies REQ-346
    #[test]
    fn a_quoted_value_may_be_followed_by_spaces_or_a_comment() {
        for src in [
            "k: 'abc'\n",
            "k: 'abc'   \n",
            "k: 'abc' # note\n",
            "k: \"a\" # note\n",
            "\"key\" : v\n",
            "'key': v\n",
            "- 'abc' # note\n",
            "k:\n  'abc'\n",
            "k: 'it''s'\n",
            "k: plain 'quoted' tail\n",
        ] {
            assert_eq!(errors_of(src), Vec::<String>::new(), "{src:?}");
        }
        assert_eq!(value_of("k: 'it''s' # c\n")["k"].as_str(), Some("it's"));
        assert_eq!(
            value_of("k: plain 'quoted' tail\n")["k"].as_str(),
            Some("plain 'quoted' tail")
        );
    }

    // rivet: verifies REQ-346
    #[test]
    fn a_key_at_a_column_no_mapping_uses_is_an_error() {
        for src in [
            // dedent between two levels: `c` used to join the root mapping
            "a:\n  b: 1\n c: 2\n",
            // deeper than its siblings: `c` used to join `a`'s mapping
            "a:\n  b: 1\n   c: 2\n",
            // under a sequence item's mapping
            "a:\n  - b: 1\n   c: 2\n",
            // a more-indented `key: value` after a scalar (#1249)
            "a: first\n  second: line\n",
        ] {
            let errs = errors_of(src);
            assert!(
                errs.iter()
                    .any(|m| m.contains("indentation must match a key above it")),
                "{src:?}: {errs:?}"
            );
            assert!(crate::from_str::<crate::Value>(src).is_err(), "{src:?}");
        }
    }

    // rivet: verifies REQ-346
    #[test]
    fn keys_at_their_mappings_column_still_parse() {
        for src in [
            "a:\n  b: 1\n  c: 2\nd: 3\n",
            "a:\n  b:\n    c: 1\n  d: 2\ne: 3\n",
            "artifacts:\n- id: A\n  title: x\nother: 1\n",
            "artifacts:\n  - id: A\n    links:\n      - type: t\n        target: B\n  - id: B\n",
            "  a: 1\n  b: 2\n",
            "a: 1\n  # an indented comment\nb: 2\n",
            "a: multi\n  line plain\nb: 2\n",
            // an anchor before the first key (yaml-test-suite ZH7C)
            "&a a: b\nc: &d d\n",
        ] {
            assert_eq!(errors_of(src), Vec::<String>::new(), "{src:?}");
        }
        let v = value_of("a:\n  b: 1\n  c: 2\nd: 3\n");
        assert_eq!(v["a"]["c"].as_i64(), Some(2));
        assert_eq!(v["d"].as_i64(), Some(3));
        assert_eq!(
            value_of("a: multi\n  line plain\nb: 2\n")["a"].as_str(),
            Some("multi line plain")
        );
    }

    // ── #1248: tab indentation ──────────────────────────────────────

    // rivet: verifies REQ-346
    #[test]
    fn a_tab_in_indentation_is_an_error() {
        for src in [
            "\ta: 1\n",
            "a:\n\tb: 1\n",
            "a:\n  - x\n\t- y\n",
            "a:\n \tb: 1\n",
            // a key followed by spaces before its colon is still an entry
            "a:\n\tb : 1\n",
            // a sequence item whose value starts on the next line
            "-\n\tb: 1\n",
            // a scalar below a key needs one space at least (§8.2.1); this was
            // read as `bar`, which saphyr and libyaml refuse
            "foo:\n\tbar\n",
        ] {
            let errs = errors_of(src);
            assert!(
                errs.iter().any(|m| m.starts_with("a tab in indentation")),
                "{src:?}: {errs:?}"
            );
            assert!(crate::from_str::<crate::Value>(src).is_err(), "{src:?}");
        }
    }

    // rivet: verifies REQ-346
    #[test]
    fn tabs_outside_indentation_still_parse() {
        for src in [
            "a: 1\n\t# a comment indented with a tab\nb: 2\n",
            "a: [1,\n\t2]\n",
            "a: x\ty\n",
            // a tab before a root flow collection, or after the spaces that
            // indent a next-line scalar, is separation (6CA3, DK95/00)
            "\t[\n\t]\n",
            "\t{}\n",
            "foo:\n \tbar\n",
        ] {
            assert_eq!(errors_of(src), Vec::<String>::new(), "{src:?}");
        }
        assert_eq!(value_of("a: x\ty\n")["a"].as_str(), Some("x\ty"));
    }

    // rivet: verifies REQ-346
    #[test]
    fn values_after_trivia_keep_their_nesting() {
        // a sequence item whose mapping starts on the next line
        let v = value_of("-\n  b: 1\n  c: 2\n- d\n");
        assert_eq!(v[0]["b"].as_i64(), Some(1));
        assert_eq!(v[0]["c"].as_i64(), Some(2));
        assert_eq!(v[1].as_str(), Some("d"));
        // spaces and a comment between a key and its nested mapping
        let v = value_of("a:   # note\n  b: 1\nc: 2\n");
        assert_eq!(v["a"]["b"].as_i64(), Some(1));
        assert_eq!(v["c"].as_i64(), Some(2));
        for src in [
            "-\n  b: 1\n",
            "a:   # note\n  b: 1\n",
            "a:\n  b : 1\n",
            "a: 1\n... # end\n",
        ] {
            assert_eq!(errors_of(src), Vec::<String>::new(), "{src:?}");
        }
    }

    // ── #1249: a comment ends a plain scalar ────────────────────────

    // rivet: verifies REQ-346
    #[test]
    fn a_line_after_a_comment_cannot_continue_a_plain_scalar() {
        for src in [
            "text: one #c\n  three\nnext: ok\n",
            "k: a\n  b #c\n  d\n",
            "k:\n  a #c\n  b\n",
            "a:\n  - x #c\n    y\n",
        ] {
            let errs = errors_of(src);
            assert!(
                errs.iter()
                    .any(|m| m.starts_with("a comment ends a plain scalar")),
                "{src:?}: {errs:?}"
            );
            assert!(crate::from_str::<crate::Value>(src).is_err(), "{src:?}");
        }
        // the error points at the start of the line that tries to continue
        let src = "text: one #c\n  three\nnext: ok\n";
        let err = parse(src)
            .1
            .into_iter()
            .find(|e| e.message.starts_with("a comment ends a plain scalar"))
            .expect("the comment-continuation error");
        assert_eq!(err.offset, src.find("  three").unwrap());
    }

    // rivet: verifies REQ-346
    #[test]
    fn a_comment_after_a_whole_plain_scalar_is_fine() {
        for src in [
            "k: a #c\nn: 1\n",
            "k: a\n  b\n  # c\nn: 1\n",
            "k: a\n  b #c\nn: 1\n",
            "- x #c\n- y\n",
        ] {
            assert_eq!(errors_of(src), Vec::<String>::new(), "{src:?}");
        }
        assert_eq!(value_of("k: a\n  b #c\nn: 1\n")["k"].as_str(), Some("a b"));
    }

    // ── #1251: double-quoted escapes ────────────────────────────────

    // rivet: verifies REQ-346
    #[test]
    fn an_escape_yaml_does_not_define_is_an_error() {
        for (src, at) in [
            ("k: \"\\q\"\n", 4),
            ("k: \"ok \\x4\"\n", 7),
            ("k: \"\\u12\"\n", 4),
            ("k: \"\\U0001F60\"\n", 4),
            ("k: \"\\.\"\n", 4),
            ("k: [a, \"\\q\"]\n", 8),
            ("k: {a: 1, \"\\q\": 2}\n", 11),
            ("a: 1\n\"\\q\": 2\n", 6),
            ("- a\n- \"\\q\"\n", 7),
            ("k: &x \"\\q\"\n", 7),
            ("k:\n  \"\\q\"\n", 6),
            ("\"\\q\"\n", 1),
            ("k:\n  a: 1\n  \"\\q\": 2\n", 13),
        ] {
            let errs = parse(src).1;
            assert!(
                errs.iter()
                    .any(|e| e.offset == at && e.message.contains("escape `\\")),
                "{src:?}: {errs:?}"
            );
            assert!(crate::from_str::<crate::Value>(src).is_err(), "{src:?}");
        }
        assert_eq!(
            errors_of("k: \"\\q\"\n"),
            vec![
                "unknown escape `\\q` in a double-quoted scalar (YAML 1.2 \u{a7}5.7): \
                 write `\\\\` for a backslash"
                    .to_string()
            ]
        );
    }

    // rivet: verifies REQ-346
    #[test]
    fn every_yaml_escape_and_quote_outside_a_scalar_start_is_accepted() {
        let all = "k: \"\\0\\a\\b\\t\\\t\\n\\v\\f\\r\\e\\ \\\"\\/\\\\\\N\\_\\L\\P\\x41\\u00e9\\U0001F600\"\n";
        assert_eq!(errors_of(all), Vec::<String>::new());
        assert_eq!(
            value_of(all)["k"].as_str(),
            Some("\0\u{07}\u{08}\t\t\n\u{0B}\u{0C}\r\u{1B} \"/\\\u{85}\u{A0}\u{2028}\u{2029}Aé😀")
        );
        for src in [
            "k: a, \"\\q\"\n",
            "k: say \"\\q\" now\n",
            "k: |\n  \"\\q\"\n",
            "k: v # \"\\q\"\n",
            "k: '\\q'\n",
            "k: \"a\\\n  b\"\n",
            "k: \"\\\\q\"\n",
            "- a\n  \"\\q\"\n",
            "k: a\n  \"\\q\"\n",
            "a \"\\q\": 1\n",
        ] {
            assert_eq!(errors_of(src), Vec::<String>::new(), "{src:?}");
        }
        assert_eq!(
            value_of("k: a, \"\\q\"\n")["k"].as_str(),
            Some("a, \"\\q\"")
        );
    }

    // ── #1256: a tab before `#` starts a comment ────────────────────

    // rivet: verifies REQ-346
    #[test]
    fn a_tab_before_a_hash_starts_a_comment() {
        assert_eq!(value_of("a: v\t# c\n")["a"].as_str(), Some("v"));
        assert_eq!(value_of("- v\t# c\n")[0].as_str(), Some("v"));
        assert_eq!(value_of("a: [v\t# c\n  ]\n")["a"][0].as_str(), Some("v"));
        // no white space before `#`: it is text
        assert_eq!(value_of("a: v#c\n")["a"].as_str(), Some("v#c"));
        assert_eq!(value_of("a: |\n  v\t# c\n")["a"].as_str(), Some("v\t# c\n"));
    }

    // ── #1253: a byte order mark is not content ─────────────────────

    // rivet: verifies REQ-346
    #[test]
    fn a_leading_byte_order_mark_is_not_content() {
        let v = value_of("\u{feff}a: 1\n");
        assert_eq!(v["a"].as_i64(), Some(1));
        let v = value_of("\u{feff}- a\n- b\n");
        assert_eq!(v[1].as_str(), Some("b"));
        let v = value_of("\u{feff}a: |\n  x\nb: 2\n");
        assert_eq!(v["a"].as_str(), Some("x\n"));
        assert_eq!(v["b"].as_i64(), Some(2));
        assert_eq!(value_of("\u{feff}---\na: 1\n")["a"].as_i64(), Some(1));
        // the tree keeps it, so it stays lossless
        let src = "\u{feff}a: 1\n";
        let (green, errors) = parse(src);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(SyntaxNode::new_root(green).text().to_string(), src);
        // error offsets still point into the original text
        let src = "\u{feff}a: 1\n b: 2\n";
        let err = &parse(src).1[0];
        assert_eq!(err.offset, src.find(" b").unwrap() + 1, "{err:?}");
    }

    // rivet: verifies REQ-346
    #[test]
    fn a_json_like_key_takes_an_adjacent_colon_in_flow_only() {
        use crate::Value;
        let m = value_of("{\"a\":1,\"b\":[1,2]}\n");
        assert_eq!(m["a"], Value::from(1u64));
        assert_eq!(m["b"][1], Value::from(2u64));
        assert_eq!(value_of("{'a':1}\n")["a"], Value::from(1u64));
        assert_eq!(value_of("{\"a\" :1}\n")["a"], Value::from(1u64));
        // `["a":1]` read as ["a", ":1"]; it must not be two strings now.
        assert!(crate::from_str::<Value>("[\"a\":1]\n").map_or(true, |v| v[1] != ":1"));
        // Outside a flow collection the rule does not apply: a `}` or a quote
        // inside plain text is not a JSON-like node.
        assert_eq!(
            value_of("name: on {{ a }}:{{ b }}\n")["name"],
            Value::from("on {{ a }}:{{ b }}")
        );
        assert_eq!(
            value_of("name: say \"hi\":x\n")["name"],
            Value::from("say \"hi\":x")
        );
        assert!(crate::from_str::<Value>("\"a\":1\n").is_err());
        // Elsewhere `:` must be followed by white space, a break or the end to
        // be the indicator; otherwise it is text.
        assert_eq!(value_of("k:"), value_of("k:\n"));
        assert!(crate::from_str::<Value>("k: a:").is_err());
        assert_eq!(
            value_of("k: http://h:80/p\n")["k"],
            Value::from("http://h:80/p")
        );
        for src in ["\"a\": 1\n", "\"a\":\n  b: 1\n", "\"a\":", "'a' : 1\n"] {
            assert_eq!(errors_of(src), Vec::<String>::new(), "{src:?}");
        }
    }

    // rivet: verifies REQ-346
    #[test]
    fn a_root_block_scalar_is_read() {
        use crate::Value;
        assert_eq!(value_of("--- |\n  top\n"), Value::from("top\n"));
        assert_eq!(value_of("|\n  top\n"), Value::from("top\n"));
        assert_eq!(value_of("--- >\n  a\n  b\n"), Value::from("a b\n"));
        assert_eq!(value_of("--- |-\n  x\n  y\n...\n"), Value::from("x\ny"));
        assert_eq!(value_of("--- |2\n   x\n"), Value::from(" x\n"));
    }

    // rivet: verifies REQ-346
    #[test]
    fn a_root_plain_scalar_continues_at_column_zero() {
        use crate::Value;
        assert_eq!(value_of("plain\nspans\n"), Value::from("plain spans"));
        assert_eq!(
            value_of("plain\nspans\n\nlines\n"),
            Value::from("plain spans\nlines")
        );
        assert_eq!(value_of("--- a\nb\n"), Value::from("a b"));
        assert_eq!(value_of("plain\n...\n"), Value::from("plain"));
        assert_eq!(errors_of("plain\n...\n"), Vec::<String>::new());
        assert!(!errors_of("plain\nkey: v\n").is_empty());
        assert!(
            errors_of("plain\n---\nx\n")
                .iter()
                .any(|m| m.contains("more than one document"))
        );
    }

    // rivet: verifies REQ-346
    #[test]
    fn a_line_cannot_continue_a_quoted_value() {
        for src in [
            "k: \"q\"\n  more\n",
            "k: 'q'\n  more\n",
            "- \"q\"\n\n  more\n",
            "\"q\"\nmore\n",
        ] {
            let err = parse(src)
                .1
                .into_iter()
                .find(|e| {
                    e.message
                        .starts_with("a quoted value ends at its closing quote")
                })
                .unwrap_or_else(|| panic!("{src:?}"));
            assert_eq!(err.offset, src.find("more").unwrap(), "{src:?}");
            assert!(crate::from_str::<crate::Value>(src).is_err(), "{src:?}");
        }
        for src in [
            "k: \"q\"\nj: 1\n",
            "- \"q\"\n- r\n",
            "k: \"q\"  # c\n  # d\nj: 1\n",
            "k: \"a\n  b\"\n",
            "\"q\"\n",
        ] {
            assert_eq!(errors_of(src), Vec::<String>::new(), "{src:?}");
        }
    }

    // rivet: verifies REQ-346
    #[test]
    fn a_block_scalar_header_is_checked() {
        for header in ["0", "10", "12", "++", "+-", "x", "1x"] {
            let src = format!("k: |{header}\n  x\n");
            let errs = errors_of(&src);
            assert_eq!(
                errs,
                vec![format!(
                    "invalid block scalar header `{header}`: it takes at most one \
                     indentation digit 1-9 and one chomping indicator `+` or `-` \
                     (YAML 1.2 §8.1.1)"
                )],
                "{src:?}"
            );
            assert_eq!(parse(&src).1[0].offset, 4, "{src:?}");
        }
        for src in ["k: |#c\n  x\n", "k: >#c\n  x\n"] {
            let errs = parse(src).1;
            assert_eq!(errs.len(), 1, "{src:?}: {errs:?}");
            assert_eq!(
                errs[0].message,
                "a comment after a block scalar header needs a space before it (YAML 1.2 §6.6)"
            );
            assert_eq!(errs[0].offset, src.find('#').unwrap(), "{src:?}");
        }
        for src in ["k: | #c\n  x\n", "k: |- #c\n  x\n"] {
            assert_eq!(errors_of(src), Vec::<String>::new(), "{src:?}");
        }
        for header in ["", "1", "9", "+", "-", "1-", "-1", "+9"] {
            let src = format!("k: |{header}\n          x\n");
            assert_eq!(errors_of(&src), Vec::<String>::new(), "{src:?}");
        }
    }

    // ── Nesting-depth cap (#1392, REQ-432) ──────────────────────────────

    fn nested_flow(levels: usize) -> String {
        format!("x: {}1{}\n", "[".repeat(levels), "]".repeat(levels))
    }

    /// A value nested `levels` collections deep: the root mapping is one, so
    /// `levels - 1` flow sequences sit under `x:`.
    fn nested_total(levels: usize) -> String {
        nested_flow(levels - 1)
    }

    fn nested_block(levels: usize) -> String {
        let mut src = String::new();
        for i in 0..levels {
            src.push_str(&" ".repeat(2 * i));
            src.push_str("a:\n");
        }
        src.push_str(&" ".repeat(2 * levels));
        src.push_str("1\n");
        src
    }

    // rivet: verifies REQ-432
    #[test]
    fn nesting_exactly_at_the_cap_parses() {
        let src = nested_total(MAX_NESTING_DEPTH);
        let (green, errors) = parse(&src);
        assert!(errors.is_empty(), "{:?}", errors.first());
        assert_eq!(SyntaxNode::new_root(green).text().to_string(), src);
        let v: crate::Value =
            crate::from_str(&src).expect("at the cap the whole pipeline accepts it");
        assert!(matches!(v, crate::Value::Mapping(_)));
    }

    // rivet: verifies REQ-432
    #[test]
    fn one_level_past_the_cap_is_one_error_at_its_bracket() {
        let src = nested_total(MAX_NESTING_DEPTH + 1);
        let (green, errors) = parse(&src);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(
            errors[0].message,
            format!(
                "nesting depth limit exceeded: more than {MAX_NESTING_DEPTH} nested collections"
            )
        );
        // `x: ` then 127 brackets open; the 128th `[` is the 129th collection.
        assert_eq!(errors[0].offset, 3 + MAX_NESTING_DEPTH - 1);
        assert_eq!(&src[errors[0].offset..errors[0].offset + 1], "[");
        // Lossless even though parsing stopped.
        assert_eq!(SyntaxNode::new_root(green).text().to_string(), src);
        let err = crate::from_str::<crate::Value>(&src)
            .unwrap_err()
            .to_string();
        assert!(err.starts_with("nesting depth limit exceeded"), "{err}");
        assert!(err.contains("line 1 column 131"), "{err}");
    }

    // rivet: verifies REQ-432
    #[test]
    #[cfg_attr(miri, ignore)] // size-bound, safe code only: Miri times out; the 128/129 boundary tests run under it
    fn deep_flow_sequences_and_mappings_are_refused_not_a_stack_overflow() {
        for src in [
            nested_flow(20_000),
            nested_flow(50_000),
            format!("{}1{}", "{a: ".repeat(50_000), "}".repeat(50_000)),
        ] {
            let (green, errors) = parse(&src);
            assert_eq!(errors.len(), 1, "{:?}", errors.first());
            assert!(
                errors[0]
                    .message
                    .starts_with("nesting depth limit exceeded")
            );
            assert_eq!(
                usize::from(SyntaxNode::new_root(green).text().len()),
                src.len()
            );
            let err = crate::from_str::<crate::Value>(&src)
                .unwrap_err()
                .to_string();
            assert!(err.starts_with("nesting depth limit exceeded"), "{err}");
        }
    }

    // rivet: verifies REQ-432
    #[test]
    #[cfg_attr(miri, ignore)] // size-bound, safe code only: Miri times out; the 128/129 boundary tests run under it
    fn many_sibling_collections_do_not_count_as_depth() {
        // Depth is nesting, not a running total: leaving a collection gives
        // its level back. 3 × MAX siblings of each kind must all parse.
        let n = 3 * MAX_NESTING_DEPTH;
        let mut src = String::new();
        for i in 0..n {
            src.push_str(&format!(
                "f{i}: [1]\ng{i}: {{a: 1}}\nb{i}:\n  - 1\nm{i}:\n  k: 1\n"
            ));
        }
        let (_, errors) = parse(&src);
        assert!(errors.is_empty(), "{:?}", errors.first());
        let v: crate::Value = crate::from_str(&src).expect("siblings parse");
        match v {
            crate::Value::Mapping(m) => assert_eq!(m.len(), 4 * n),
            other => panic!("expected a mapping, got {other:?}"),
        }
    }

    // rivet: verifies REQ-432
    #[test]
    fn block_nesting_is_capped_like_flow_nesting() {
        let (_, at) = parse(&nested_block(MAX_NESTING_DEPTH));
        assert!(at.is_empty(), "{:?}", at.first());
        let (_, past) = parse(&nested_block(MAX_NESTING_DEPTH + 1));
        assert_eq!(past.len(), 1, "{past:?}");
        assert!(past[0].message.starts_with("nesting depth limit exceeded"));
    }

    // ── Comment lines carry no indentation (#1372) ───────────────────────

    // rivet: verifies REQ-346
    #[test]
    fn a_comment_at_a_shallower_column_does_not_end_the_mapping() {
        // The reported input: a comment at the `- ` column between two keys
        // of the item's mapping (YAML 1.2 §6.6).
        let src = "a:\n  - k: 1\n  # comment at the sequence column\n    p: 2\n";
        assert!(errors_of(src).is_empty(), "{:?}", errors_of(src));
        let v: crate::Value = crate::from_str(src).unwrap();
        assert_eq!(v["a"][0]["k"], crate::Value::from(1u64));
        assert_eq!(v["a"][0]["p"], crate::Value::from(2u64));
        assert_eq!(v["a"].as_sequence().map(Vec::len), Some(1));
        // Several comment lines and a blank line, at any shallower column.
        let src = "a:\n  - k: 1\n# c0\n\n # c1\n  # c2\n    p: 2\n";
        let v: crate::Value = crate::from_str(src).unwrap();
        assert_eq!(v["a"][0]["p"], crate::Value::from(2u64));
        // A nested mapping, not only a sequence item.
        let v: crate::Value = crate::from_str("x:\n  a:\n    k: 1\n  # c\n    p: 2\n").unwrap();
        assert_eq!(v["x"]["a"]["p"], crate::Value::from(2u64));
        // When the line after the comment is shallower, the mapping still
        // ends there: the next item and the next outer key stay where they are.
        let v: crate::Value = crate::from_str("a:\n  - k: 1\n    # c\n  - k: 2\n").unwrap();
        assert_eq!(v["a"].as_sequence().map(Vec::len), Some(2));
        let v: crate::Value = crate::from_str("x:\n  a:\n    k: 1\n  # about b\n  b: 2\n").unwrap();
        assert_eq!(v["x"]["b"], crate::Value::from(2u64));
        assert!(v["x"]["a"].get("b").is_none());
    }

    // rivet: verifies REQ-346
    #[test]
    #[cfg_attr(miri, ignore)] // size-bound, safe code only
    fn a_long_run_of_shallow_comments_parses_in_linear_time() {
        // One lookahead per run: with one per line, 200,000 comment lines
        // took minutes; linear, a fraction of a second even in debug.
        let n = 200_000;
        let src = format!("a:\n  - k: 1\n{}    p: 2\n", "  # c\n".repeat(n));
        let started = std::time::Instant::now();
        let (_, errors) = parse(&src);
        let took = started.elapsed();
        assert!(errors.is_empty(), "{:?}", errors.first());
        assert!(took < std::time::Duration::from_secs(10), "{took:?}");
        let v: crate::Value = crate::from_str(&src).unwrap();
        assert_eq!(v["a"][0]["p"], crate::Value::from(2u64));
    }

    // rivet: verifies REQ-346
    #[test]
    #[cfg_attr(miri, ignore)] // size-bound, safe code only
    fn long_blank_runs_and_many_open_quotes_parse_in_linear_time() {
        // The bound is wide: each input takes well under a second.
        let n = 200_000;
        let blank = "\n".repeat(n);
        for (src, error) in [
            (format!("k: a\n{blank}  b\n"), false),
            (format!("- a\n{blank}  b\n"), false),
            (format!("k:\n  a\n{blank}  b\n"), false),
            (format!("k: \"a\"\n{blank}  b\n"), true),
            ("\"a\": ".repeat(n), true),
            (format!("k: |\n  t\n{}", "  \"\n".repeat(n)), false),
            (format!("- 1\n{}", "&a |\n".repeat(n)), true),
            (format!("[{}", "- a: |\n  b\n\"\\\n".repeat(n / 4)), true),
        ] {
            let started = std::time::Instant::now();
            let (green, errors) = parse(&src);
            let took = started.elapsed();
            assert_eq!(!errors.is_empty(), error, "{:?}", errors.first());
            assert_eq!(green.to_string(), src);
            assert!(took < std::time::Duration::from_secs(10), "{took:?}");
        }
        let v: crate::Value = crate::from_str(&format!("k: a\n{blank}  b\n")).unwrap();
        assert_eq!(v["k"].as_str().map(str::len), Some(n + 2));
    }

    // rivet: verifies REQ-346
    #[test]
    #[cfg_attr(miri, ignore)] // size-bound, safe code only
    fn long_lines_and_float_keys_parse_in_linear_time() {
        // Each item looked its column up from the line's start, and every
        // float had the same hash as a mapping key.
        let floats: String = (0..20_000).map(|i| format!("{i}.5: a\n")).collect();
        let items = |s: &crate::Value| match s {
            crate::Value::Sequence(s) => s.len(),
            crate::Value::Mapping(m) => m.len(),
            other => panic!("{other:?}"),
        };
        for (src, len) in [
            ("- [] ".repeat(40_000), None),
            ("- {a: b} ".repeat(8_000), None),
            (floats, Some(20_000)),
            ("- a\r".repeat(60_000), None),
            ("\"a\"\r".repeat(60_000), None),
            (format!("k: |\r{}", "  a\r".repeat(60_000)), None),
            (format!("k: |\r{}", "\r".repeat(100_000)), None),
            (format!("{}b: 1\n] x\n", "\"a\r".repeat(60_000)), None),
        ] {
            let started = std::time::Instant::now();
            let value = crate::from_str::<crate::Value>(&src);
            let took = started.elapsed();
            if let Some(len) = len {
                assert_eq!(items(&value.unwrap()), len);
            }
            assert!(took < std::time::Duration::from_secs(10), "{took:?}");
        }
    }

    /// A carriage return with no line feed is a line break in YAML (§5.4).
    /// Block scalars did not see it and lost their text, so it is refused.
    // rivet: verifies REQ-346
    #[test]
    fn a_lone_carriage_return_is_refused() {
        for (src, at) in [
            ("a: |\r  x\r", 4),
            ("a: |\r\n  t\r  u\n", 9),
            ("- a\r- b\r", 3),
            ("# c\ra: 1\n", 3),
            ("a: \"x\ry\"\n", 5),
            ("a: 1\r", 4),
            ("\u{feff}a: 1\r", 7),
        ] {
            let (green, errors) = parse(src);
            assert_eq!(green.to_string(), src);
            let found = errors.iter().find(|e| e.offset == at).unwrap();
            assert!(found.message.starts_with("a carriage return"), "{src:?}");
            // What stands before it is still in the tree.
            assert_ne!(SyntaxNode::new_root(green).children().count(), 0);
            assert!(crate::from_str::<crate::Value>(src).is_err());
        }
        let v: crate::Value = crate::from_str("a: |\r\n  x\r\nb: \"p\r\n  q\"\r\n").unwrap();
        assert_eq!(v["a"], crate::Value::from("x\n"));
        assert_eq!(v["b"], crate::Value::from("p q"));
    }

    // rivet: verifies REQ-346
    #[test]
    fn a_tab_indenting_the_key_after_a_comment_run_is_still_reported() {
        // The run is consumed up to the key's own indent, not through it, so
        // the tab check still sees that indent (#1248).
        let src = "a:\n  - k: 1\n  # c\n\t   p: 2\n";
        assert!(
            errors_of(src)
                .iter()
                .any(|e| e.contains("a tab in indentation")),
            "{:?}",
            errors_of(src)
        );
    }

    // rivet: verifies REQ-346
    #[test]
    fn a_comment_before_a_shallower_key_stays_outside_the_inner_mapping() {
        // A section comment above the next outer key is that key's, not the
        // tail of the mapping before it: an edit that appends to `a` must
        // not land below `# about b`.
        let src = "x:\n  a:\n    k: 1\n  # about b\n  b: 2\n";
        let (green, errors) = parse(src);
        assert!(errors.is_empty(), "{errors:?}");
        let root = SyntaxNode::new_root(green);
        assert_eq!(root.text().to_string(), src);
        let comment = root
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .find(|t| t.kind() == SyntaxKind::Comment)
            .expect("the comment is in the tree");
        let holder = comment
            .parent_ancestors()
            .find(|n| n.kind() == SyntaxKind::Mapping)
            .expect("inside a mapping");
        assert!(holder.text().to_string().contains("b: 2"), "{holder:?}");
        // And the comment of the reported shape sits inside the item's mapping.
        let src = "a:\n  - k: 1\n  # c\n    p: 2\n";
        let root = SyntaxNode::new_root(parse(src).0);
        let comment = root
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .find(|t| t.kind() == SyntaxKind::Comment)
            .unwrap();
        let holder = comment
            .parent_ancestors()
            .find(|n| n.kind() == SyntaxKind::Mapping)
            .unwrap();
        assert!(holder.text().to_string().starts_with("k: 1"), "{holder:?}");
    }

    /// Recovery skips the lines below a broken key. A line right after them is
    /// not part of that error, so the hint about the `"` above it is dropped.
    // rivet: verifies REQ-346
    #[test]
    fn a_hint_right_after_skipped_lines_is_dropped() {
        let src = "a: ,x\n  \"open\n\nb: 2\n";
        let (_, errors) = parse(src);
        assert!(!errors.is_empty());
        let next_line = src.find("b:").unwrap();
        assert!(errors.iter().all(|e| e.offset < next_line), "{errors:?}");
    }

    /// Blank lines, with or without spaces, before the line a quoted value
    /// cannot have: one error, at that line's text.
    // rivet: verifies REQ-346
    #[test]
    fn blank_lines_do_not_repeat_an_error() {
        for blank in ["", "\n", "   \n", "\n   \n\n", "   \n     \n"] {
            for head in ["k: ", "- ", "k:\n  "] {
                let src = format!("{head}\"q\"\n{blank}  more\n");
                let (_, errors) = parse(&src);
                let at: Vec<usize> = errors.iter().map(|e| e.offset).collect();
                assert_eq!(at, [src.find("more").unwrap()], "{src:?}: {errors:?}");
            }
        }
    }

    /// The column of the key or `-` that the scalar at `X` belongs to.
    // rivet: verifies REQ-346
    #[test]
    fn the_parent_of_a_value_is_found_in_the_text_above() {
        for (src, want) in [
            ("X", None),
            ("X\n", None),
            ("a: X", Some(0)),
            ("  a: X", Some(2)),
            ("a:\n  X", Some(0)),
            ("k:\n   a:\n\n     # c\n      X", Some(3)),
            ("k:\r\n  a:\r\n    X", Some(2)),
            ("- X", Some(0)),
            ("k:\n  - X", Some(2)),
            ("- - X", Some(2)),
            ("-   - X", Some(4)),
            ("-\t- X", Some(2)),
            ("- a: X", Some(2)),
            ("-  a: X", Some(3)),
            ("- # c\n    X", Some(0)),
            ("k:\n  &ab\n  X", Some(0)),
            ("k:\n  &ab # c\n  X", Some(0)),
            ("k:\n  &ab c: X", Some(2)),
            ("--- X", None),
            ("---\nX", None),
            ("--- a: X", Some(4)),
            ("a: b\n---\nX", None),
            ("a: b\n---x\nX", Some(0)),
            ("see\nX", Some(0)),
        ] {
            let at = src.find('X').unwrap();
            assert_eq!(value_parent(src.as_bytes(), at), want, "{src:?}");
        }
    }

    /// `^` marks where the text ends; it is not part of the source.
    fn marked(src: &str) -> (String, usize) {
        (src.replace('^', ""), src.find('^').unwrap())
    }

    // rivet: verifies REQ-346
    #[test]
    fn a_plain_value_ends_before_the_next_entry() {
        for marked_src in [
            "a: X^",
            "a: X y^\nb: c\n",
            "a: X\n  y\n   z^\nb: c\n",
            "a: X\n\n  y\n^",
            "a: X\n  y^\n  # c\n  z\n",
            "  a: X\n   y^\n  b: c\n",
            "- X\n y^\n- z\n",
            // A key, not a value.
            "X^: b\n  c\n",
            "X^ \t: b\n  c\n",
            "X^:\n  c\n",
            "X^:",
            // No key: no space after the colon.
            "a: X:b\n  c^\nd: e\n",
            // At the root only a document marker ends it.
            "X\ny^\n---\nz\n",
            "X\ny^\n... # c\nz\n",
            "X\ny^\n---\tz\n",
            "X\n---y\n...z\n --- a\nz\n^",
            "a: X\n  --- y^\nb: c\n",
        ] {
            let (src, want) = marked(marked_src);
            let start = src.find('X').unwrap();
            let end = plain_text_end(src.as_bytes(), start, start + 1);
            assert_eq!(end, want, "{src:?}");
        }
    }

    // rivet: verifies REQ-346
    #[test]
    fn a_block_scalar_ends_before_the_next_entry() {
        for marked_src in [
            "a: |^",
            "a: |\n  x\n   y^\nb: c\n",
            "a: |\n\n  x\n\r\n^",
            "a: |2-\n  x^\nb: c\n",
            "a: >+ \t# c\n  x^\nb: c\n",
            "a: |\r\n  x\r\n  y\r^\nb: c\n",
            "  a: |\n   x^\n  b: c\n",
            "- |\n x^\n- y\n",
            "|\n x^\ny\n",
            // Not a header.
            "a: ^| x\n  y\n",
            "a: ^|#c\n  y\n",
            "a: ^|-x\n  y\n",
        ] {
            let (src, want) = marked(marked_src);
            let at = src.find(['|', '>']).unwrap();
            assert_eq!(block_scalar_body_end(src.as_bytes(), at), want, "{src:?}");
        }
    }

    /// In the text of a value `#` starts a comment only after white space, and
    /// a bracket opens no collection; everywhere else both keep their meaning.
    // rivet: verifies REQ-346
    #[test]
    fn a_hash_and_a_bracket_are_text_only_inside_a_value() {
        let last = |src: &str| -> Vec<(SyntaxKind, String)> {
            let (tokens, _) = lex_with_hints(src);
            let line = src.trim_end().rfind('\n').map_or(0, |i| i + 1);
            let mut at = 0;
            tokens
                .iter()
                .filter(|t| {
                    at += t.text.len();
                    at > line && !matches!(t.kind, SyntaxKind::Whitespace | SyntaxKind::Newline)
                })
                .map(|t| (t.kind, t.text.to_string()))
                .collect()
        };
        let comments = |src: &str| {
            let tokens = last(src);
            tokens
                .iter()
                .filter(|(kind, _)| *kind == SyntaxKind::Comment)
                .count()
        };
        // Text: a wrapped value and a block scalar, also after a `|`, a `>`
        // or a `- ` inside the text.
        for above in [
            "a: x",
            "a: |",
            "a: >",
            "a: x\n  b |",
            "a: x\n  b >",
            "a: x\n  - y",
        ] {
            assert_eq!(comments(&format!("{above}\n  [#c\n")), 0, "{above:?}");
            assert_eq!(comments(&format!("{above}\n  [ #c\n")), 1, "{above:?}");
            assert_eq!(comments(&format!("{above}\n  #c\n")), 1, "{above:?}");
        }
        // Not text.
        assert_eq!(comments("a: x #c\n"), 1);
        // After a finished value a `#` with no space before it is an error.
        assert_eq!(comments("a: 'x'#c\n"), 0);
        assert!(!errors_of("a: 'x'#c\n").is_empty());
        // `b,c` is one scalar outside a collection and three tokens inside.
        let plain = |src: &str, text: &str| {
            let tokens = last(src);
            assert!(
                tokens.contains(&(SyntaxKind::PlainScalar, text.into())),
                "{src:?}: {tokens:?}"
            );
        };
        for open in ["[", "{"] {
            for text in ["x\n  ", "|\n  ", ">\n  "] {
                plain(&format!("a: {text}{open}\nd: b,c\n"), "b,c");
            }
        }
        for flow in [
            "[x, {y}, [z], b,c]",
            "{x, {y}, [z], b,c}",
            "[|\n  {y}, b,c]",
            "[>\n  {y}, b,c]",
        ] {
            plain(&format!("a: {flow}\n"), "b");
            plain(&format!("a: {flow}\n"), "c");
        }
    }

    // rivet: verifies REQ-346
    #[test]
    fn yaml_that_was_read_although_the_spec_forbids_it() {
        for (src, says) in [
            ("--- a: 1\nb: 2\n", "line of its own"),
            ("--- - a\n", "line of its own"),
            ("--- &x a: b\n", "line of its own"),
            ("&x - a\n", "line of its own"),
            ("- &x - a\n", "line of its own"),
            ("- - &x - a\n", "line of its own"),
            ("a:\n- &x - b\n", "line of its own"),
            ("a:\n  &x - b\n", "line of its own"),
            ("a: [\n\tb\n\tc]\n", "a tab cannot indent"),
            ("a: {k: b\n\tc}\n", "a tab cannot indent"),
            ("a: [k: b\n\tc]\n", "a tab cannot indent"),
            ("a: &x 1\nb: &y *x\n", "an alias cannot have an anchor"),
            ("- &x 1\n- &y *x\n", "an alias cannot have an anchor"),
            ("[&x 1, &y *x]\n", "an alias cannot have an anchor"),
            ("[&x &y a]\n", "a node takes one anchor"),
            ("[&x &y {a: 1}]\n", "a node takes one anchor"),
            ("{a: &x &y 1}\n", "anchor"),
            ("a: &x &y 1\n", "Anchor"),
            ("- &x &y 1\n", "Anchor"),
            ("{a: &x 1, b: &y *x}\n", "an alias cannot have an anchor"),
            ("a: >\n \n  \n   \n # c\n", "a blank line above this one"),
            ("a: |\n   \n  text\n", "a blank line above this one"),
        ] {
            let errors = errors_of(src);
            assert!(
                errors.iter().any(|e| e.contains(says)),
                "{src:?}: {errors:?}"
            );
        }
        for src in [
            "---\na: 1\n",
            "--- # c\na: 1\n",
            "--- text\n",
            "--- [a]\n",
            "--- &x\na: 1\n",
            "&x\n- a\n",
            "&x a: 1\n",
            "- &x\n  - a\n",
            "a: [\n\tb,\n\tc]\n",
            "a: [b\n  \tc]\n",
            "[b\n\tc]\n",
            "a: |\n\n  \n  text\n",
            "a: |2\n    \n  text\n",
            "a: |\n    \nb: 1\n",
        ] {
            let errors = errors_of(src);
            assert!(errors.is_empty(), "{src:?}: {errors:?}");
        }
    }
}
