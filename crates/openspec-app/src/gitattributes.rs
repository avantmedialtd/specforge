//! Which files a pull request's base commit marks generated
//! (`pull-request-viewer`: *Generated Files Are Collapsed*): the
//! `linguist-generated` attribute of the root `.gitattributes`, read as git
//! reads an attributes file and matched as git matches its patterns. Pure.
//!
//! Only the root file and only `linguist-generated` are honoured. The root
//! `.gitattributes` itself is never generated ([`is_attributes_file`]): no
//! rule can mark the file that holds the rules. A line
//! that is not about the attribute is dropped at parse, and so is every line
//! git itself ignores: a comment, a blank line, a macro definition
//! (`[attr]…`), a negative pattern (`!…`), a line naming an attribute whose
//! name git refuses, a line of [`MAX_LINE_BYTES`] or more, and a pattern that
//! can only match a directory (`dist/`), since attributes never apply to the
//! files inside a matched directory. Of the lines left, the last whose
//! pattern matches a file decides it, as linguist reads the attribute
//! (`boolean_attribute`: any value but `false`): `linguist-generated` with
//! any value but `false` (`=true`, `=1`, `=yes` alike) marks it generated;
//! `-linguist-generated`, `!linguist-generated` and
//! `linguist-generated=false` leave it not generated.
//!
//! The file is untrusted, so matching is bounded twice. Each pattern is
//! matched without recursion: a path's segments against the pattern's by a
//! table of `segments × segments` cells, and one segment against a glob by
//! the greedy single-backtrack walk, so no pattern of `*` and `**` can make
//! the work exponential. A bracket class is compiled once, at parse, into
//! the set of the 256 bytes it takes, so testing a byte against it is one
//! step whatever the class holds. And every step of every match is counted
//! against [`MATCH_STEPS_LIMIT`] across all of one pull request's files: a
//! file that spends it marks nothing generated, as a failed read does.
//! Parsing is linear in the file's length.

use std::collections::BTreeSet;

use openspec_core::diff::REQUESTED_FILE_BYTES_LIMIT;

/// The one path an attributes read requests, at the base commit.
pub(crate) const ATTRIBUTES_PATH: &str = ".gitattributes";

/// Whether `path` is the root `.gitattributes`, in any case, as a
/// case-insensitive file system would take it: a file whose old or new path
/// it is is never generated.
pub(crate) fn is_attributes_file(path: &str) -> bool {
    path.eq_ignore_ascii_case(ATTRIBUTES_PATH)
}

/// The one attribute honoured.
const ATTRIBUTE: &str = "linguist-generated";

/// A line this long or longer is ignored, as git ignores one
/// (`ATTR_MAX_LINE_LENGTH`). It also bounds every pattern.
pub(crate) const MAX_LINE_BYTES: usize = 2048;

/// The most matching steps one pull request's files may take, all together.
pub(crate) const MATCH_STEPS_LIMIT: u64 = 1 << 25;

/// Git's blank characters, which end a pattern and separate attributes.
const BLANK: &[u8] = b" \t\r\n";

/// The `linguist-generated` lines of a `.gitattributes`, in file order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct GitAttributes {
    rules: Vec<Rule>,
}

/// One line that sets, unsets or clears the attribute for its pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Rule {
    pattern: Pattern,
    generated: bool,
}

/// A pattern, by how git matches it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pattern {
    /// No slash: the file's name, at any depth.
    Basename(Vec<Token>),
    /// A slash: the whole path from the root, segment by segment.
    Path(Vec<Segment>),
}

/// One segment of a path pattern.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment {
    /// A segment of two or more stars alone: any number of the path's
    /// segments, at least one when it ends the pattern.
    Globstar,
    Glob(Vec<Token>),
}

/// One token of a glob over one segment's bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Byte(u8),
    /// `?`: any one byte.
    Any,
    /// A run of stars: any bytes.
    Star,
    /// `[…]`: one byte of the set, its negation already folded in.
    Class(ByteSet),
}

/// A set of bytes, one bit each, so a byte is tested in one step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ByteSet([u64; 4]);

impl ByteSet {
    fn insert(&mut self, byte: u8) {
        self.0[usize::from(byte >> 6)] |= 1 << (byte & 63);
    }

    /// Adds every byte from `low` to `high`, both included; nothing when
    /// `low` is past `high`, as wildmatch reads such a range. A word at a
    /// time, so a range costs the same whatever its width.
    fn insert_range(&mut self, low: u8, high: u8) {
        for (index, word) in self.0.iter_mut().enumerate() {
            let start = index * 64;
            let from = usize::from(low).max(start);
            let to = usize::from(high).min(start + 63);
            if from <= to {
                *word |= (u64::MAX >> (63 - (to - from))) << (from - start);
            }
        }
    }

    fn union(&mut self, other: Self) {
        for (word, other) in self.0.iter_mut().zip(other.0) {
            *word |= other;
        }
    }

    fn complement(self) -> Self {
        Self(self.0.map(|word| !word))
    }

    fn holds(&self, byte: u8) -> bool {
        self.0[usize::from(byte >> 6)] & (1 << (byte & 63)) != 0
    }
}

/// The POSIX classes git's wildmatch knows, by the C locale's ASCII rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Posix {
    Alnum,
    Alpha,
    Blank,
    Cntrl,
    Digit,
    Graph,
    Lower,
    Print,
    Punct,
    Space,
    Upper,
    Xdigit,
}

impl Posix {
    /// The class `name` names, or `None` for one git does not know.
    fn named(name: &[u8]) -> Option<Self> {
        Some(match name {
            b"alnum" => Self::Alnum,
            b"alpha" => Self::Alpha,
            b"blank" => Self::Blank,
            b"cntrl" => Self::Cntrl,
            b"digit" => Self::Digit,
            b"graph" => Self::Graph,
            b"lower" => Self::Lower,
            b"print" => Self::Print,
            b"punct" => Self::Punct,
            b"space" => Self::Space,
            b"upper" => Self::Upper,
            b"xdigit" => Self::Xdigit,
            _ => return None,
        })
    }

    /// The bytes the class holds, as ranges of the C locale's ASCII.
    fn set(self) -> ByteSet {
        let ranges: &[(u8, u8)] = match self {
            Self::Alnum => &[(b'0', b'9'), (b'A', b'Z'), (b'a', b'z')],
            Self::Alpha => &[(b'A', b'Z'), (b'a', b'z')],
            Self::Blank => &[(b'\t', b'\t'), (b' ', b' ')],
            Self::Cntrl => &[(0x00, 0x1f), (0x7f, 0x7f)],
            Self::Digit => &[(b'0', b'9')],
            Self::Graph => &[(b'!', b'~')],
            Self::Lower => &[(b'a', b'z')],
            Self::Print => &[(b' ', b'~')],
            Self::Punct => &[(b'!', b'/'), (b':', b'@'), (b'[', b'`'), (b'{', b'~')],
            Self::Space => &[(b'\t', b'\r'), (b' ', b' ')],
            Self::Upper => &[(b'A', b'Z')],
            Self::Xdigit => &[(b'0', b'9'), (b'A', b'F'), (b'a', b'f')],
        };
        let mut set = ByteSet::default();
        for &(low, high) in ranges {
            set.insert_range(low, high);
        }
        set
    }
}

/// The matching ran out of [`MATCH_STEPS_LIMIT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Exhausted;

impl GitAttributes {
    /// Reads `text`, a `.gitattributes` file, keeping its lines about
    /// `linguist-generated`. Git reads the file as bytes, and so does this:
    /// a line that is not UTF-8 (a Latin-1 comment, say) is read like any
    /// other. A leading byte-order mark is skipped, as git skips one.
    pub(crate) fn parse(text: impl AsRef<[u8]>) -> Self {
        let text = text.as_ref();
        let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text);
        Self {
            rules: text.split(|&byte| byte == b'\n').filter_map(rule).collect(),
        }
    }

    /// The attributes `bytes`, a version of the file as read from the
    /// provider, holds; `None` when it is not text: past the file text read's
    /// [`REQUESTED_FILE_BYTES_LIMIT`], or holding a NUL byte.
    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        (bytes.len() <= REQUESTED_FILE_BYTES_LIMIT && !bytes.contains(&0))
            .then(|| Self::parse(bytes))
    }

    /// Whether no line could mark a file generated or not.
    pub(crate) fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// The paths of `paths` the attribute marks generated, or none at all
    /// once matching them all takes more than [`MATCH_STEPS_LIMIT`] steps.
    pub(crate) fn generated<'a>(
        &self,
        paths: impl IntoIterator<Item = &'a str>,
    ) -> BTreeSet<String> {
        let mut steps = MATCH_STEPS_LIMIT;
        let mut generated = BTreeSet::new();
        for path in paths {
            match self.is_generated(path, &mut steps) {
                Ok(true) => {
                    generated.insert(path.to_string());
                }
                Ok(false) => {}
                Err(Exhausted) => return BTreeSet::new(),
            }
        }
        generated
    }

    /// Whether the last line whose pattern matches `path` marks it
    /// generated; not when none matches.
    fn is_generated(&self, path: &str, steps: &mut u64) -> Result<bool, Exhausted> {
        let segments: Vec<&[u8]> = path.as_bytes().split(|&byte| byte == b'/').collect();
        for rule in self.rules.iter().rev() {
            if rule.pattern.matches(&segments, steps)? {
                return Ok(rule.generated);
            }
        }
        Ok(false)
    }
}

/// One step of matching, or [`Exhausted`] when none is left.
fn step(steps: &mut u64) -> Result<(), Exhausted> {
    *steps = steps.checked_sub(1).ok_or(Exhausted)?;
    Ok(())
}

// ---- lines ----

/// The rule `line` makes, or `None` for a line git ignores or one that says
/// nothing of the attribute.
fn rule(line: &[u8]) -> Option<Rule> {
    if line.len() >= MAX_LINE_BYTES {
        return None;
    }
    let line = trim_blank(line);
    if line.is_empty() || line[0] == b'#' {
        return None;
    }
    let (pattern, rest) = split_pattern(line);
    if pattern.starts_with(b"[attr]") || pattern.starts_with(b"!") {
        return None;
    }
    let generated = attribute_state(trim_blank(rest))?;
    Some(Rule {
        pattern: Pattern::compile(&pattern)?,
        generated,
    })
}

/// `bytes` without its leading blanks.
fn trim_blank(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|byte| !BLANK.contains(byte))
        .unwrap_or(bytes.len());
    &bytes[start..]
}

/// A line's pattern, unquoted when it is a well-formed C-style quoted string,
/// and the rest of the line after it. Otherwise the pattern runs to the
/// first blank, as git reads it.
fn split_pattern(line: &[u8]) -> (Vec<u8>, &[u8]) {
    if let Some((pattern, used)) = unquote(line) {
        return (pattern, &line[used..]);
    }
    let end = line
        .iter()
        .position(|byte| BLANK.contains(byte))
        .unwrap_or(line.len());
    (line[..end].to_vec(), &line[end..])
}

/// Git's `unquote_c_style`: the bytes of the quoted string `quoted` starts
/// with, and how many bytes it took, closing quote included. `None` when
/// `quoted` does not start with a quote, has no closing one, or holds an
/// escape git does not know.
fn unquote(quoted: &[u8]) -> Option<(Vec<u8>, usize)> {
    let mut bytes = quoted.strip_prefix(b"\"")?.iter().copied().enumerate();
    let mut out = Vec::new();
    while let Some((at, byte)) = bytes.next() {
        match byte {
            b'"' => return Some((out, at + 2)),
            b'\\' => {
                let (_, escaped) = bytes.next()?;
                out.push(match escaped {
                    b'"' | b'\\' => escaped,
                    b'a' => 0x07,
                    b'b' => 0x08,
                    b'f' => 0x0c,
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'v' => 0x0b,
                    // Three octal digits, the first at most 3: a byte.
                    b'0'..=b'3' => {
                        let (_, second) = bytes.next()?;
                        let (_, third) = bytes.next()?;
                        let digits = [escaped, second, third];
                        u8::from_str_radix(std::str::from_utf8(&digits).ok()?, 8).ok()?
                    }
                    _ => return None,
                });
            }
            _ => out.push(byte),
        }
    }
    None
}

/// What the attributes of one line, `states`, say of `linguist-generated`:
/// `Some(true)` when the last mention sets it or gives it any value but
/// `false`, as linguist's `boolean_attribute` reads it, `Some(false)` when
/// it unsets it, clears it or gives it `false`, and
/// `None` when no mention is made or any attribute's name is one git refuses,
/// which makes git ignore the whole line.
fn attribute_state(states: &[u8]) -> Option<bool> {
    let mut state = None;
    for word in states
        .split(|byte| BLANK.contains(byte))
        .filter(|word| !word.is_empty())
    {
        let equals = word.iter().position(|&byte| byte == b'=');
        let named = &word[..equals.unwrap_or(word.len())];
        let (name, set) = match named.first() {
            Some(b'-' | b'!') => (&named[1..], false),
            _ => (named, equals.is_none_or(|at| &word[at + 1..] != b"false")),
        };
        if !attribute_name(name) {
            return None;
        }
        if name == ATTRIBUTE.as_bytes() {
            state = Some(set);
        }
    }
    state
}

/// Git's `attr_name_valid`: at least one byte, none but ASCII letters,
/// digits, `-`, `.` and `_`, and not starting with `-`.
fn attribute_name(name: &[u8]) -> bool {
    name.first().is_some_and(|&first| first != b'-')
        && name
            .iter()
            .all(|&byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_'))
}

// ---- patterns ----

/// One token of a pattern before it is split into segments.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Lexeme {
    Slash,
    /// A run of this many unescaped stars.
    Stars(usize),
    Token(Token),
}

impl Pattern {
    /// The pattern `pattern` is, or `None` for one that never matches a
    /// file: empty, ending in a slash, ending in a lone backslash, or holding
    /// a bracket class that is never closed or names an unknown class.
    ///
    /// As git's `parse_path_pattern` decides it, a pattern is matched against
    /// the file's name alone when its bytes hold no slash at all, and against
    /// the whole path otherwise, a slash inside a class or after a backslash
    /// included. Only a literal leading slash is dropped, as
    /// `match_pathname` drops it: an escaped one stays, and since no path
    /// starts with a slash, never matches.
    fn compile(pattern: &[u8]) -> Option<Self> {
        if pattern.is_empty() || pattern.ends_with(b"/") {
            return None;
        }
        if !pattern.contains(&b'/') {
            return Some(Self::Basename(glob(&lex(pattern)?)));
        }
        let lexemes = lex(pattern.strip_prefix(b"/").unwrap_or(pattern))?;
        let segments = lexemes
            .split(|lexeme| *lexeme == Lexeme::Slash)
            .map(|segment| match segment {
                [Lexeme::Stars(stars)] if *stars >= 2 => Segment::Globstar,
                _ => Segment::Glob(glob(segment)),
            })
            .collect();
        Some(Self::Path(segments))
    }

    /// Whether the pattern matches the path whose segments are `path`.
    fn matches(&self, path: &[&[u8]], steps: &mut u64) -> Result<bool, Exhausted> {
        match self {
            Self::Basename(glob) => {
                let name = path.last().copied().unwrap_or_default();
                glob_matches(glob, name, steps)
            }
            Self::Path(segments) => path_matches(segments, path, steps),
        }
    }
}

/// A segment's lexemes as a glob: a run of stars is one star, whatever its
/// length, as git reads a `**` that is not a segment of its own.
fn glob(lexemes: &[Lexeme]) -> Vec<Token> {
    lexemes
        .iter()
        .filter_map(|lexeme| match lexeme {
            Lexeme::Stars(_) => Some(Token::Star),
            Lexeme::Token(token) => Some(token.clone()),
            Lexeme::Slash => None,
        })
        .collect()
}

/// `pattern`'s lexemes, or `None` when it can never match: a lone backslash
/// at its end, or a bracket class that is never closed or names an unknown
/// class (git's `WM_ABORT_ALL`). A backslash escapes the byte after it, and
/// an escaped slash still separates segments, as git matches it.
fn lex(pattern: &[u8]) -> Option<Vec<Lexeme>> {
    // A cursor that only ever shrinks, so no step of the walk can stall it.
    let mut lexemes = Vec::new();
    let mut rest = pattern;
    while let Some((&byte, tail)) = rest.split_first() {
        rest = tail;
        lexemes.push(match byte {
            b'\\' => {
                let (&escaped, tail) = rest.split_first()?;
                rest = tail;
                match escaped {
                    b'/' => Lexeme::Slash,
                    _ => Lexeme::Token(Token::Byte(escaped)),
                }
            }
            b'/' => Lexeme::Slash,
            b'*' => {
                let run = rest.iter().take_while(|&&next| next == b'*').count();
                rest = &rest[run..];
                Lexeme::Stars(run + 1)
            }
            b'?' => Lexeme::Token(Token::Any),
            b'[' => {
                let (class, used) = class(rest)?;
                rest = &rest[used..];
                Lexeme::Token(class)
            }
            _ => Lexeme::Token(Token::Byte(byte)),
        });
    }
    Some(lexemes)
}

/// The bracket class `rest` holds, `rest` starting just past its `[`, and
/// how many bytes of `rest` it took, as git's wildmatch reads one: `!` or `^`
/// first negates it, a `]` first (after any negation) is a member, `a-z` is
/// a range unless the `-` comes first or last, a backslash escapes, and
/// `[:name:]` is a POSIX class. `None` when it is never closed or names a
/// class git does not know. The class is compiled into the set of bytes it
/// takes, its negation folded in.
fn class(rest: &[u8]) -> Option<(Token, usize)> {
    let negated = matches!(rest.first(), Some(b'!' | b'^'));
    // A cursor that only ever shrinks, as `lex`'s does.
    let mut cursor = &rest[usize::from(negated)..];
    let mut set = ByteSet::default();
    let mut previous: Option<u8> = None;
    let mut first = true;
    // The first `]` at or past where a `[:` last looked for one: a later
    // `[:` before it finds the same one, so `[:[:[:…` is scanned once.
    let mut close: Option<usize> = None;
    loop {
        let (&byte, tail) = cursor.split_first()?;
        cursor = tail;
        if byte == b']' && !first {
            let set = if negated { set.complement() } else { set };
            return Some((Token::Class(set), rest.len() - cursor.len()));
        }
        first = false;
        match byte {
            b'\\' => {
                let (&escaped, tail) = cursor.split_first()?;
                cursor = tail;
                set.insert(escaped);
                previous = Some(escaped);
            }
            b'-' if previous.is_some() && cursor.first().is_some_and(|&next| next != b']') => {
                let (&high, tail) = cursor.split_first()?;
                cursor = tail;
                let high = match high {
                    b'\\' => {
                        let (&escaped, tail) = cursor.split_first()?;
                        cursor = tail;
                        escaped
                    }
                    _ => high,
                };
                set.insert_range(previous.take().unwrap_or_default(), high);
            }
            b'[' if cursor.first() == Some(&b':') => {
                // To the first `]`: a class name when a `:` comes just
                // before it, else this `[` is a member.
                let name_at = rest.len() - cursor.len() + 1;
                let at = match close {
                    Some(at) if at >= name_at => at,
                    _ => name_at + rest[name_at..].iter().position(|&next| next == b']')?,
                };
                close = Some(at);
                if let Some(named) = rest[name_at..at].strip_suffix(b":") {
                    set.union(Posix::named(named)?.set());
                    cursor = &rest[at + 1..];
                    previous = None;
                } else {
                    set.insert(b'[');
                    previous = Some(b'[');
                }
            }
            _ => {
                set.insert(byte);
                previous = Some(byte);
            }
        }
    }
}

// ---- matching ----

impl Token {
    /// Whether this token, which is not a star, takes `byte`: one step,
    /// a class's included.
    fn takes(&self, byte: u8) -> bool {
        match self {
            Self::Byte(expected) => *expected == byte,
            Self::Any | Self::Star => true,
            Self::Class(set) => set.holds(byte),
        }
    }
}

/// Whether `glob` matches all of `text`, one segment's bytes, by the greedy
/// walk that keeps only the last star to fall back to. Each byte compared,
/// and each fallback, is a step.
fn glob_matches(glob: &[Token], text: &[u8], steps: &mut u64) -> Result<bool, Exhausted> {
    let (mut token, mut at) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while at < text.len() {
        step(steps)?;
        match glob.get(token) {
            Some(Token::Star) => {
                star = Some((token, at));
                token += 1;
            }
            Some(expected) if expected.takes(text[at]) => {
                token += 1;
                at += 1;
            }
            _ => match star {
                Some((star_token, star_at)) => {
                    token = star_token + 1;
                    at = star_at + 1;
                    star = Some((star_token, at));
                }
                None => return Ok(false),
            },
        }
    }
    Ok(glob[token..].iter().all(|rest| *rest == Token::Star))
}

/// Whether `segments` match all of `path`, by a table filled from the end:
/// `next[j]` holds whether the segments after the current one match the
/// path's from `j` on. A globstar takes any number of the path's segments,
/// at least one when it is the last.
fn path_matches(segments: &[Segment], path: &[&[u8]], steps: &mut u64) -> Result<bool, Exhausted> {
    let count = path.len();
    let mut next: Vec<bool> = (0..=count).map(|at| at == count).collect();
    for (index, segment) in segments.iter().enumerate().rev() {
        let last = index + 1 == segments.len();
        let mut current = vec![false; count + 1];
        for at in (0..=count).rev() {
            step(steps)?;
            current[at] = match segment {
                Segment::Globstar if last => at < count,
                Segment::Globstar => next[at] || (at < count && current[at + 1]),
                Segment::Glob(glob) => {
                    at < count && next[at + 1] && glob_matches(glob, path[at], steps)?
                }
            };
        }
        next = current;
    }
    Ok(next[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Whether `text` marks `path` generated.
    fn generated(text: &str, path: &str) -> bool {
        GitAttributes::parse(text).generated([path]).contains(path)
    }

    /// Whether `pattern` matches `path`, through a line that sets the
    /// attribute.
    fn matches(pattern: &str, path: &str) -> bool {
        generated(&format!("{pattern} linguist-generated"), path)
    }

    /// `pull-request-viewer`: *A generated file is counted and collapsed*: `dist/**`
    /// marks every file under `dist/`, at any depth, and nothing else.
    #[test]
    fn a_trailing_globstar_marks_everything_under_its_directory() {
        let text = "dist/** linguist-generated";
        assert!(generated(text, "dist/app.js"));
        assert!(generated(text, "dist/a/b/c.js"));
        for path in ["dist", "src/dist/app.js", "distro/app.js", "app.js"] {
            assert!(!generated(text, path), "{path}");
        }
    }

    /// `pull-request-viewer`: *Unset wins when it comes last*.
    #[test]
    fn the_last_matching_line_decides() {
        let text = "*.js linguist-generated\nsrc/*.js -linguist-generated\n";
        assert!(!generated(text, "src/app.js"));
        assert!(generated(text, "dist/app.js"));
        // A later line that does not match leaves an earlier one standing.
        assert!(generated(text, "lib/src/app.js"));
        // And the order matters: set last, set wins.
        let text = "src/*.js -linguist-generated\n*.js linguist-generated\n";
        assert!(generated(text, "src/app.js"));
    }

    /// As linguist's `boolean_attribute` reads it: set, or any value but
    /// `false`, marks a file; unset, cleared or `false` does not.
    #[test]
    fn any_value_but_false_marks_a_file() {
        for states in [
            "linguist-generated",
            "linguist-generated=true",
            "linguist-generated=1",
            "linguist-generated=yes",
            "linguist-generated=",
            "linguist-generated=False",
            "text linguist-generated",
        ] {
            assert!(generated(&format!("*.js {states}"), "a.js"), "{states}");
        }
        for states in [
            "-linguist-generated",
            "!linguist-generated",
            "linguist-generated=false",
            "-linguist-generated=true",
            "linguist-generated -linguist-generated",
            "linguist-vendored",
            "linguist-generated-not",
        ] {
            assert!(!generated(&format!("*.js {states}"), "a.js"), "{states}");
        }
        // The last mention on a line wins.
        assert!(generated(
            "*.js -linguist-generated linguist-generated",
            "a.js"
        ));
        // An unset clears an earlier line's set.
        assert!(!generated(
            "*.js linguist-generated\n*.js !linguist-generated",
            "a.js"
        ));
        assert!(!generated(
            "*.js linguist-generated\n*.js linguist-generated=false",
            "a.js"
        ));
    }

    /// Lines git ignores are ignored: comments, blanks, macros, negative
    /// patterns, a refused attribute name, an overlong line, a pattern with
    /// no attributes, and a directory-only pattern.
    #[test]
    fn lines_git_ignores_are_ignored() {
        let ignored = [
            "# *.js linguist-generated",
            "   # *.js linguist-generated",
            "",
            "   ",
            "[attr]gen linguist-generated",
            "!*.js linguist-generated",
            "*.js linguist-generated bad@name",
            "*.js -",
            "*.js linguist-generated --double",
            "*.js",
            "a.js/ linguist-generated",
        ];
        for line in ignored {
            let attributes = GitAttributes::parse(line);
            assert!(attributes.is_empty(), "{line:?}");
            assert!(!generated(line, "a.js"), "{line:?}");
        }
        // A macro defined above is not applied.
        assert!(!generated("[attr]gen linguist-generated\n*.js gen", "a.js"));
        // An ignored later line leaves an earlier one standing.
        assert!(generated(
            "*.js linguist-generated\n*.js -linguist-generated bad@",
            "a.js"
        ));
    }

    /// A line of 2048 bytes or more is ignored, as git ignores one; one
    /// byte shorter is read.
    #[test]
    fn an_overlong_line_is_ignored() {
        let line = |len: usize| {
            let suffix = " linguist-generated";
            format!("{}{suffix}", "*".repeat(len - suffix.len()))
        };
        assert!(generated(&line(MAX_LINE_BYTES - 1), "a.js"));
        assert!(!generated(&line(MAX_LINE_BYTES), "a.js"));
    }

    /// Leading blanks, CRLF line ends, tabs between fields and a leading
    /// byte-order mark all read as git reads them.
    #[test]
    fn blanks_crlf_and_a_bom_read_as_git_reads_them() {
        assert!(generated("\u{feff}*.js linguist-generated", "a.js"));
        assert!(generated("  \t*.js\tlinguist-generated\r\n", "a.js"));
        assert!(generated(
            "*.txt text\r\n*.js linguist-generated\r\n",
            "a.js"
        ));
        assert!(!generated(
            "*.js linguist-generated\r\n*.js -linguist-generated\r",
            "a.js"
        ));
        // A byte-order mark anywhere else is part of the line.
        assert!(!generated("\n\u{feff}*.js linguist-generated", "a.js"));
    }

    /// A file that is not UTF-8 is read as git reads it, as bytes: a
    /// Latin-1 comment disables nothing. Past the text read's limit or with
    /// a NUL byte, it is not text.
    #[test]
    fn a_file_is_read_as_bytes() {
        let latin1 =
            b"# G\xe9n\xe9r\xe9\n*.js linguist-generated\nd\xe9j\xe0.txt linguist-generated\n";
        let attributes = GitAttributes::from_bytes(latin1).unwrap();
        assert_eq!(
            attributes.generated(["a.js", "b.txt"]),
            BTreeSet::from(["a.js".to_string()])
        );
        assert_eq!(attributes.rules.len(), 2);
        assert_eq!(
            GitAttributes::from_bytes(b"*.js linguist-generated\0"),
            None
        );
        let largest = vec![b'#'; REQUESTED_FILE_BYTES_LIMIT];
        assert_eq!(
            GitAttributes::from_bytes(&largest),
            Some(GitAttributes::default())
        );
        let past = vec![b'#'; REQUESTED_FILE_BYTES_LIMIT + 1];
        assert_eq!(GitAttributes::from_bytes(&past), None);
    }

    /// A pattern with no slash matches the file's name at any depth; one
    /// with a slash anywhere but its end is anchored at the root, a leading
    /// one included.
    #[test]
    fn a_slash_anchors_a_pattern() {
        assert!(matches("*.lock", "a/b/c.lock"));
        assert!(matches("bun.lock", "bun.lock"));
        assert!(matches("bun.lock", "web/bun.lock"));
        assert!(!matches("bun.lock", "bun.lock/x"));
        assert!(matches("/bun.lock", "bun.lock"));
        assert!(!matches("/bun.lock", "web/bun.lock"));
        assert!(matches("web/bun.lock", "web/bun.lock"));
        assert!(!matches("web/bun.lock", "app/web/bun.lock"));
        assert!(matches("web/*.lock", "web/bun.lock"));
        assert!(!matches("web/*.lock", "web/x/bun.lock"));
        // A star never crosses a slash in an anchored pattern.
        assert!(!matches("a*/b", "a/x/b"));
        assert!(matches("a*/b", "ax/b"));
        // A slash anywhere in the bytes anchors, inside a class too; the
        // class itself never takes a slash.
        assert!(matches("[/a]bc", "abc"));
        assert!(!matches("[/a]bc", "x/abc"));
        assert!(matches("x/[/a]bc", "x/abc"));
        // Only a literal leading slash is dropped: an escaped one stays, and
        // no path starts with a slash.
        for path in ["foo", "a/foo"] {
            assert!(!matches("\\/foo", path), "{path}");
        }
        assert!(matches("a\\/foo", "a/foo"));
    }

    /// `**` alone in a segment takes any number of directories; anywhere
    /// else it is one star.
    #[test]
    fn a_globstar_takes_directories_only_as_a_segment_of_its_own() {
        for path in ["gen/a.ts", "x/gen/a.ts", "x/y/gen/a.ts"] {
            assert!(matches("**/gen/*.ts", path), "{path}");
        }
        assert!(!matches("**/gen/*.ts", "xgen/a.ts"));
        for path in ["a/b", "a/x/b", "a/x/y/b"] {
            assert!(matches("a/**/b", path), "{path}");
        }
        assert!(!matches("a/**/b", "a/xb"));
        assert!(!matches("a/**/b", "b"));
        assert!(matches("a/**/**/b", "a/b"));
        assert!(matches("a/***/b", "a/x/y/b"));
        assert!(matches("/**", "a/b"));
        assert!(matches("**", "a/b"));
        // Not a segment of its own: a star, which crosses no slash.
        assert!(matches("a**b", "a/xyz/ab"));
        assert!(matches("a/x**", "a/xyz"));
        assert!(!matches("a/x**", "a/xy/z"));
        assert!(!matches("a/**b", "a/x/b"));
        assert!(matches("a/**b", "a/xb"));
        assert!(!matches("**a/b", "x/a/b"));
        assert!(matches("**a/b", "xa/b"));
        // A lone star is a segment's glob: exactly one directory.
        assert!(matches("a/*/b", "a/x/b"));
        assert!(!matches("a/*/b", "a/b"));
        assert!(!matches("a/*/b", "a/x/y/b"));
    }

    /// `?` takes one byte, never a slash; a backslash escapes; a lone
    /// trailing backslash never matches.
    #[test]
    fn wildcards_and_escapes_match_as_git_matches_them() {
        assert!(matches("a?.js", "ab.js"));
        assert!(!matches("a?.js", "a.js"));
        assert!(!matches("a?.js", "abc.js"));
        assert!(!matches("a?b/c", "a/b/c"));
        // `?` takes one byte, so a two-byte character is two of them.
        assert!(!matches("?.js", "é.js"));
        assert!(matches("??.js", "é.js"));
        assert!(matches("\\*.js", "*.js"));
        assert!(!matches("\\*.js", "a.js"));
        assert!(matches("a\\?", "a?"));
        assert!(!matches("a\\?", "ab"));
        assert!(!matches("a.js\\", "a.js"));
        assert!(!matches("a.js\\", "a.js\\"));
        // An escaped slash still separates segments.
        assert!(matches("dist\\/app.js", "dist/app.js"));
        assert!(!matches("dist\\/app.js", "x/dist/app.js"));
        assert!(matches("dist\\/**", "dist/x/y"));
        // A star matches nothing as well as anything.
        assert!(matches("a*", "a"));
        assert!(matches("*a*b*", "xaybz"));
        assert!(!matches("*a*b*", "xbya"));
        assert!(matches("a*b*c", "abbbc"));
        assert!(!matches("a*b*c", "abbbcx"));
    }

    /// Bracket classes: members, ranges, negation, a leading `]`, escapes,
    /// POSIX classes, and the malformed forms git refuses or reads
    /// literally.
    #[test]
    fn bracket_classes_match_as_git_matches_them() {
        assert!(matches("[ab].js", "a.js"));
        assert!(!matches("[ab].js", "c.js"));
        assert!(matches("[a-c].js", "b.js"));
        assert!(!matches("[a-c].js", "d.js"));
        assert!(matches("[!a-c].js", "d.js"));
        assert!(!matches("[!a-c].js", "b.js"));
        assert!(matches("[^a].js", "b.js"));
        assert!(!matches("[^a].js", "a.js"));
        assert!(matches("[]a].js", "].js"));
        assert!(matches("[!]a].js", "b.js"));
        assert!(!matches("[!]a].js", "].js"));
        assert!(matches("[a-].js", "-.js"));
        assert!(matches("[-a].js", "-.js"));
        assert!(!matches("[-a].js", "b.js"));
        assert!(matches("[\\]].js", "].js"));
        assert!(matches("[a\\-z].js", "-.js"));
        assert!(!matches("[a\\-z].js", "b.js"));
        assert!(matches("[a-\\z].js", "m.js"));
        assert!(matches("[[:digit:]].js", "7.js"));
        assert!(!matches("[[:digit:]].js", "x.js"));
        assert!(matches("[![:digit:]].js", "x.js"));
        assert!(matches("[[:upper:]x].js", "Q.js"));
        assert!(matches("[[:upper:]x].js", "x.js"));
        // A range cannot start just after a named class.
        assert!(matches("[[:digit:]-z].js", "-.js"));
        assert!(!matches("[[:digit:]-z].js", "m.js"));
        // A `[` with no `:]` after it is a member.
        assert!(matches("[[:x].js", "[.js"));
        assert!(matches("[[:x].js", ":.js"));
        assert!(matches("[[:]].js", ":].js"));
        // A `[` with no `:` after it is a member, whatever follows.
        assert!(matches("[[]x", "[x"));
        assert!(matches("[[a:]x", "ax"));
        assert!(matches("[[a:]x", ":x"));
        assert!(matches("[[:a]b:]", "[b:]"));
        assert!(matches("[[:a]b:]", "ab:]"));
        // Never closed, or an unknown class: the line never matches.
        for pattern in ["[ab.js", "[[:nope:]].js", "[a\\", "[a-\\", "[", "[!"] {
            assert!(!matches(pattern, "a.js"), "{pattern}");
            assert!(GitAttributes::parse(format!("{pattern} linguist-generated")).is_empty());
        }
    }

    /// Every POSIX class git knows, by the C locale's ASCII rules.
    #[test]
    fn posix_classes_hold_their_ascii_members() {
        let cases: [(&str, &[u8], &[u8]); 12] = [
            ("alnum", b"a0Z", b"-_"),
            ("alpha", b"aZ", b"0-"),
            ("blank", b" \t", b"a\n"),
            ("cntrl", b"\x01\x7f", b"a "),
            ("digit", b"09", b"a"),
            ("graph", b"a!~", b" \x01"),
            ("lower", b"az", b"A0"),
            ("print", b"a ~", b"\x01"),
            ("punct", b"!-~", b"a0 "),
            ("space", b" \t\n\x0b\x0c\r", b"a"),
            ("upper", b"AZ", b"a0"),
            ("xdigit", b"0aF", b"g"),
        ];
        for (name, held, not) in cases {
            let class = Posix::named(name.as_bytes()).unwrap().set();
            for &byte in held {
                assert!(class.holds(byte), "{name} holds {byte}");
            }
            for &byte in not {
                assert!(!class.holds(byte), "{name} does not hold {byte}");
            }
        }
        assert!(Posix::named(b"word").is_none());
        // Every byte, against the standard library's ASCII predicates.
        type Reference = (&'static str, fn(u8) -> bool);
        let reference: [Reference; 12] = [
            ("alnum", |b| b.is_ascii_alphanumeric()),
            ("alpha", |b| b.is_ascii_alphabetic()),
            ("blank", |b| matches!(b, b' ' | b'\t')),
            ("cntrl", |b| b.is_ascii_control()),
            ("digit", |b| b.is_ascii_digit()),
            ("graph", |b| b.is_ascii_graphic()),
            ("lower", |b| b.is_ascii_lowercase()),
            ("print", |b| b.is_ascii_graphic() || b == b' '),
            ("punct", |b| b.is_ascii_punctuation()),
            ("space", |b| {
                matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
            }),
            ("upper", |b| b.is_ascii_uppercase()),
            ("xdigit", |b| b.is_ascii_hexdigit()),
        ];
        for (name, holds) in reference {
            let class = Posix::named(name.as_bytes()).unwrap().set();
            for byte in 0..=u8::MAX {
                assert_eq!(class.holds(byte), holds(byte), "{name} {byte}");
            }
        }
    }

    /// A byte set holds exactly what was put in it: every range of every
    /// pair of bounds, against a byte-at-a-time reference, an empty one when
    /// the bounds are reversed; and its complement holds the rest.
    #[test]
    fn a_byte_set_holds_its_ranges_and_nothing_else() {
        for low in 0..=u8::MAX {
            for high in 0..=u8::MAX {
                let mut set = ByteSet::default();
                set.insert_range(low, high);
                let mut reference = ByteSet::default();
                for byte in low..=high {
                    reference.insert(byte);
                }
                assert_eq!(set, reference, "{low}-{high}");
            }
        }
        let mut set = ByteSet::default();
        for byte in [0, 63, 64, 127, 128, 191, 192, 255] {
            set.insert(byte);
        }
        assert_eq!(set.0, [1 | 1 << 63, 1 | 1 << 63, 1 | 1 << 63, 1 | 1 << 63]);
        let held: Vec<u8> = (0..=u8::MAX).filter(|&byte| set.holds(byte)).collect();
        assert_eq!(held, [0, 63, 64, 127, 128, 191, 192, 255]);
        let rest = set.complement();
        assert!((0..=u8::MAX).all(|byte| rest.holds(byte) != set.holds(byte)));
        let mut both = set;
        both.union(rest);
        assert_eq!(both.0, [u64::MAX; 4]);
    }

    /// A class of 2000 items tests a byte in one step: matching a file of
    /// 2000 such lines takes exactly the steps a one-item class takes, and
    /// a file of them against 3000 paths ends within the step budget. The
    /// file parses in time linear in its length, and the match is bounded
    /// in time too.
    #[test]
    fn a_long_class_is_one_step() {
        let text = |members: usize| {
            format!("*[!{}]x linguist-generated\n", "b".repeat(members)).repeat(2000)
        };
        let started = Instant::now();
        let long = GitAttributes::parse(text(2000));
        let parsed = started.elapsed();
        let short = GitAttributes::parse(text(1));
        let spent = |attributes: &GitAttributes| {
            let mut steps = MATCH_STEPS_LIMIT;
            assert_eq!(
                attributes.is_generated("src/file1.ts", &mut steps),
                Ok(false)
            );
            MATCH_STEPS_LIMIT - steps
        };
        assert_eq!(spent(&long), spent(&short));
        assert!(spent(&long) > 0);

        let paths: Vec<String> = (0..3000).map(|n| format!("src/file{n}.ts")).collect();
        let started = Instant::now();
        assert!(long.generated(paths.iter().map(String::as_str)).is_empty());
        let matched = started.elapsed();

        let mut steps = 3;
        let class = glob(&lex(b"[!bbbb]").unwrap());
        assert_eq!(glob_matches(&class, b"a", &mut steps), Ok(true));
        assert_eq!(steps, 2, "one step for the class, whatever it holds");
        assert!(parsed < Duration::from_secs(10), "parsed in {parsed:?}");
        assert!(matched < Duration::from_secs(30), "matched in {matched:?}");
        println!("2000-item class: parse {parsed:?}, 3000 files {matched:?}");
    }

    /// `[:` scans for its `]` once: a line of nothing but `[[:[:…` parses in
    /// linear time, and a later `[:` past the `]` it found still finds its
    /// own.
    #[test]
    fn repeated_class_openings_parse_in_linear_time() {
        // `[[:[:…[:x]`: each `[:` finds the one closing `]`, names no class,
        // and is a member; scanning for it again at every `[:` would take
        // time quadratic in the line, against a plain class of its length.
        let file = |body: String| format!("[{body}x] linguist-generated\n").repeat(1000);
        let (openings, plain) = (file("[:".repeat(1000)), file("ab".repeat(1000)));
        let fastest = |text: &str| {
            (0..3)
                .map(|_| {
                    let started = Instant::now();
                    let attributes = GitAttributes::parse(text);
                    (started.elapsed(), attributes)
                })
                .min_by_key(|(spent, _)| *spent)
                .unwrap()
        };
        let (parsed, attributes) = fastest(&openings);
        let (baseline, _) = fastest(&plain);
        for (path, held) in [("x", true), ("[", true), (":", true), ("a", false)] {
            assert_eq!(attributes.generated([path]).contains(path), held, "{path}");
        }
        assert!(parsed < Duration::from_secs(10), "parsed in {parsed:?}");
        assert!(
            parsed < baseline * 10,
            "parsed in {parsed:?}, a plain class of that length in {baseline:?}"
        );
        println!("[[:[:… lines: parse {parsed:?}, plain {baseline:?}");
        // A `[:` with no `]` after it ends the class: nothing is learnt.
        let open = format!("[{} linguist-generated\n", "[:".repeat(1020));
        assert!(
            GitAttributes::parse(open.repeat(4000)).is_empty(),
            "never closed"
        );
        // The first `[:` finds the escaped `]`, which names no class, so its
        // `[` is a member; the second starts past that `]` and finds its own.
        for (path, held) in [("7", true), ("]", true), ("[", true), ("c", false)] {
            assert_eq!(matches("[[:a\\]b[:digit:]]", path), held, "{path}");
        }
        assert!(matches("[[:digit:]][[:alpha:]]", "7a"));
        assert!(matches("[[:digit:][:alpha:]]", "a"));
        assert!(!matches("[[:digit:][:alpha:]]", "-"));
    }

    /// A quoted pattern is unquoted as git unquotes one, so it can hold
    /// blanks; a malformed quote is read as a plain pattern.
    #[test]
    fn a_quoted_pattern_is_unquoted() {
        assert!(generated(
            "\"with space.js\" linguist-generated",
            "with space.js"
        ));
        assert!(generated("\"a\\\"b.js\" linguist-generated", "a\"b.js"));
        assert!(generated("\"a\\\\\\\\b.js\" linguist-generated", "a\\b.js"));
        assert!(generated("\"\\303\\251.js\" linguist-generated", "é.js"));
        assert!(generated("\"t\\tab\" linguist-generated", "t\tab"));
        // The attributes may follow the closing quote at once.
        assert!(generated("\"a.js\"linguist-generated", "a.js"));
        // Malformed: no closing quote, an unknown escape, a bad octal digit.
        // The pattern then runs to the first blank, quote and all.
        assert!(generated("\"a.js linguist-generated", "\"a.js"));
        assert!(generated("\"a\\q.js\" linguist-generated", "\"aq.js\""));
        assert!(generated("\"\\38.js\" linguist-generated", "\"38.js\""));
        assert!(!generated("\"\\3 linguist-generated", "x"));
        assert!(!generated("\"\\", "x"));
        // An empty quoted pattern matches nothing.
        assert!(GitAttributes::parse("\"\" linguist-generated").is_empty());
    }

    /// Each escape git's unquoting knows, byte for byte.
    #[test]
    fn unquoting_knows_gits_escapes() {
        let (bytes, used) = unquote(b"\"\\a\\b\\f\\n\\r\\t\\v\\\"\\\\\\101\\377x\" rest").unwrap();
        assert_eq!(
            bytes,
            [0x07, 0x08, 0x0c, b'\n', b'\r', b'\t', 0x0b, b'"', b'\\', b'A', 0xff, b'x']
        );
        assert_eq!(used, 29);
        assert_eq!(unquote(b"a"), None);
        assert_eq!(unquote(b"\"\\4\""), None);
        assert_eq!(unquote(b"\"\\07"), None);
        assert_eq!(unquote(b"\"\\0\""), None);
        assert_eq!(unquote(b"\"\\018\""), None);
        assert_eq!(unquote(b"\"\\0+1\""), None);
        assert_eq!(unquote(b"\"\\0\xc3\xa9\""), None);
        assert_eq!(
            unquote(b"\"\\000\\012\\177\""),
            Some((vec![0, b'\n', 0x7f], 14))
        );
    }

    /// `generated` answers each path of a pull request, and nothing at all
    /// for a file with no lines about the attribute.
    #[test]
    fn generated_answers_each_path() {
        let attributes =
            GitAttributes::parse("dist/** linguist-generated\n*.lock linguist-generated");
        assert_eq!(
            attributes.generated(["dist/a.js", "src/a.ts", "bun.lock"]),
            BTreeSet::from(["bun.lock".to_string(), "dist/a.js".to_string()])
        );
        let none = GitAttributes::parse("*.png binary\n");
        assert!(none.is_empty());
        assert!(none.generated(["a.png"]).is_empty());
        assert!(GitAttributes::default().generated(["a"]).is_empty());
    }

    /// `pull-request-viewer`: *.gitattributes is never generated*: the root
    /// file is known in any case, and a nested one or a look-alike is not it.
    #[test]
    fn the_root_attributes_file_is_known_in_any_case() {
        for path in [".gitattributes", ".GitAttributes", ".GITATTRIBUTES"] {
            assert!(is_attributes_file(path), "{path}");
        }
        for path in [
            "docs/.gitattributes",
            ".gitattributes.bak",
            "gitattributes",
            "",
        ] {
            assert!(!is_attributes_file(path), "{path}");
        }
    }

    /// Adversarial patterns finish fast: stars that would make a
    /// backtracking matcher exponential, against long names and deep paths.
    #[test]
    fn adversarial_patterns_match_in_bounded_time() {
        let started = Instant::now();
        let stars = format!("{}b linguist-generated", "*a".repeat(500));
        let long = "a".repeat(4000);
        assert!(!generated(&stars, &long));
        assert!(generated(&stars, &format!("{long}b")));

        let globstars = format!("{}x linguist-generated", "**/".repeat(600));
        let deep = vec!["a"; 2000].join("/");
        assert!(!generated(&globstars, &deep));
        assert!(generated(&globstars, &format!("{deep}/x")));

        let mixed = format!("{}/z linguist-generated", "**/a*a*a*".repeat(100));
        let deep = vec!["aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"; 500].join("/");
        assert!(!generated(&mixed, &deep));
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
    }

    /// A file whose matching would take past the step limit marks nothing
    /// generated, every path alike, and stops at once.
    #[test]
    fn a_file_past_the_step_limit_marks_nothing() {
        let started = Instant::now();
        // Each line costs a greedy walk about a million steps against the
        // long name: a star, then a literal run that fails only at its end.
        let line = format!("*{}b linguist-generated\n", "a".repeat(1000));
        let text = format!("generated.js linguist-generated\n{}", line.repeat(100));
        let attributes = GitAttributes::parse(&text);
        let long = "a".repeat(2000);
        assert!(attributes
            .generated(["generated.js", long.as_str()])
            .is_empty());
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
        // Within the limit, the same first line marks its file.
        let attributes = GitAttributes::parse(format!("generated.js linguist-generated\n{line}"));
        assert_eq!(
            attributes.generated(["generated.js", long.as_str()]),
            BTreeSet::from(["generated.js".to_string()])
        );
    }

    /// A glob is one segment's: a run of stars of any length is one star,
    /// and a separator, which only a whole pattern holds, adds nothing.
    #[test]
    fn a_glob_folds_star_runs_and_holds_no_separator() {
        assert_eq!(
            glob(&[
                Lexeme::Token(Token::Byte(b'a')),
                Lexeme::Stars(3),
                Lexeme::Slash,
                Lexeme::Token(Token::Any),
            ]),
            [Token::Byte(b'a'), Token::Star, Token::Any]
        );
    }

    /// One step at a time, exactly to the limit: the step that would take
    /// the last is refused.
    #[test]
    fn steps_count_down_to_none() {
        let mut steps = 2;
        assert_eq!(step(&mut steps), Ok(()));
        assert_eq!(step(&mut steps), Ok(()));
        assert_eq!(steps, 0);
        assert_eq!(step(&mut steps), Err(Exhausted));
        let mut steps = 4;
        assert_eq!(
            glob_matches(&[Token::Star], b"abcd", &mut steps),
            Err(Exhausted)
        );
        let mut steps = 5;
        assert_eq!(glob_matches(&[Token::Star], b"abcd", &mut steps), Ok(true));
        let mut steps = 1;
        let segments = [Segment::Globstar, Segment::Globstar];
        assert_eq!(path_matches(&segments, &[b"a"], &mut steps), Err(Exhausted));
    }

    /// The path an attributes read requests is fixed, at the root, with no
    /// `.` or `..` segment.
    #[test]
    fn the_attributes_path_is_fixed_and_addressable() {
        assert_eq!(ATTRIBUTES_PATH, ".gitattributes");
        let paths = crate::pull_request_detail::FetchPaths {
            old: None,
            new: Some(ATTRIBUTES_PATH.to_string()),
        };
        assert!(paths.addressable());
    }
}
