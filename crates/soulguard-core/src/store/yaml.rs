//! YAML piece by piece. Nothing but the present piece is in memory, except what a file wants to
//! use again under another name.

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

use saphyr_parser::{Event, Parser, ScalarStyle, ScanError, Span, StrInput, Tag};
use soulkit::message::Message;

use super::write::Scalar;

/// How deep lists and maps may lie in each other. Regions need five.
const MAX_DEPTH: usize = 64;

/// Pieces a file may repeat by names (`*name`), so that a short one cannot grow without end.
const MAX_REPEATED: usize = 1_000_000;

/// Bytes of a key as it is written. Beyond 1,024 characters YAML does not find it again.
const MAX_KEY: usize = 1000;

/// Why a file cannot be used, and in which line.
#[derive(Debug)]
pub(crate) struct Damage {
    pub(crate) line: usize,
    pub(crate) what: Message,
}

/// A piece of a file.
#[derive(Clone, Debug)]
pub(crate) enum Piece<'a> {
    Text(Text<'a>),
    List,
    Map,
    /// Of a list or a map.
    End,
}

/// A single value, as text.
#[derive(Clone, Debug)]
pub(crate) struct Text<'a> {
    pub(crate) content: Cow<'a, str>,
    /// Whether it stands there without quotes.
    is_plain: bool,
    tag: Option<Box<str>>,
}

/// A piece and its line.
pub(crate) type Placed<'a> = (Piece<'a>, usize);

/// A value with everything in it.
pub(crate) type Node<'a> = Vec<Placed<'a>>;

pub(crate) struct Yaml<'a> {
    parser: Parser<'a, StrInput<'a>>,
    /// Values with a name, by the parser's number for it.
    named: HashMap<usize, Rc<Node<'a>>>,
    /// Values that are gone through once more, and how far.
    repeats: Vec<(Rc<Node<'a>>, usize)>,
    repeated: usize,
    depth: usize,
}

impl Damage {
    pub(crate) fn new(line: usize, key: &'static str) -> Self {
        Self {
            line,
            what: Message::new(key),
        }
    }
}

impl From<ScanError> for Damage {
    fn from(error: ScanError) -> Self {
        Self {
            line: error.marker().line(),
            what: Message::new("common.config.syntax").arg(error.info().to_owned()),
        }
    }
}

impl Text<'_> {
    /// Whether it says that there is nothing.
    pub(crate) fn is_nothing(&self) -> bool {
        self.is_plain
            && self.tag.is_none()
            && matches!(&*self.content, "" | "~" | "null" | "Null" | "NULL")
    }

    /// Whether it stands there without quotes, so that it can be a number or a word with a meaning.
    pub(crate) const fn is_plain(&self) -> bool {
        self.is_plain && self.tag.is_none()
    }

    /// Adds it as it can stand anywhere in one line.
    fn write(&self, out: &mut String) {
        if let Some(tag) = &self.tag {
            out.push_str(tag);
            out.push(' ');
        }
        let text = &*self.content;
        let is_special = |c| matches!(c, ',' | '[' | ']' | '{' | '}' | '\n' | '\r');
        let is_free = || {
            !text.contains(is_special)
                && !text.contains(": ")
                && !text.contains(" #")
                && !text.ends_with(':')
                && (!text.starts_with(['-', '?', ':']) || text.parse::<f64>().is_ok())
        };
        if self.is_nothing() {
            out.push('~');
        } else if self.is_plain && !text.is_empty() && is_free() {
            // Without quotes it stays the number or word it was.
            out.push_str(text);
        } else {
            out.push_str(&Scalar(text).to_string());
        }
    }
}

impl<'a> Yaml<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            parser: Parser::new_from_str(text),
            named: HashMap::new(),
            repeats: Vec::new(),
            repeated: 0,
            depth: 0,
        }
    }

    /// The beginning of the file's only value; `None` if it has none.
    pub(crate) fn begin(&mut self) -> Result<Option<Placed<'a>>, Damage> {
        loop {
            match self.event()? {
                (Event::StreamStart | Event::DocumentStart(_) | Event::Nothing, _) => {}
                (Event::StreamEnd | Event::DocumentEnd, _) => return Ok(None),
                event => return self.piece(event).map(Some),
            }
        }
    }

    /// Makes sure that nothing follows.
    pub(crate) fn finish(&mut self) -> Result<(), Damage> {
        loop {
            match self.event()? {
                (Event::DocumentEnd | Event::Nothing, _) => {}
                (Event::StreamEnd, _) => return Ok(()),
                (_, line) => return Err(Damage::new(line, "store.several")),
            }
        }
    }

    /// The next piece within a list or a map.
    pub(crate) fn next(&mut self) -> Result<Placed<'a>, Damage> {
        while let Some((node, at)) = self.repeats.last_mut() {
            if let Some(piece) = node.get(*at) {
                *at += 1;
                let piece = piece.clone();
                self.count(&piece)?;
                return Ok(piece);
            }
            self.repeats.pop();
        }
        let event = self.event()?;
        self.piece(event)
    }

    /// The next key of a map with its line; `None` at the end of the map.
    pub(crate) fn key(&mut self) -> Result<Option<(Text<'a>, usize)>, Damage> {
        match self.next()? {
            (Piece::Text(key), line) => check_key(&key, line).map(|()| Some((key, line))),
            (Piece::End, _) => Ok(None),
            (_, line) => Err(Damage::new(line, "store.not-key")),
        }
    }

    /// Everything that belongs to the value beginning with this piece.
    pub(crate) fn node(&mut self, first: Placed<'a>) -> Result<Node<'a>, Damage> {
        let mut depth = 0;
        let mut node = Vec::new();
        let mut piece = first;
        loop {
            match piece.0 {
                Piece::Text(_) => {}
                Piece::List | Piece::Map => depth += 1,
                Piece::End => depth -= 1,
            }
            node.push(piece);
            if depth == 0 {
                return Ok(node);
            }
            piece = self.next()?;
        }
    }

    fn event(&mut self) -> Result<(Event<'a>, usize), Damage> {
        match self.parser.next_event() {
            Some(event) => {
                let (event, Span { start, .. }) = event?;
                Ok((event, start.line()))
            }
            None => Ok((Event::StreamEnd, 0)),
        }
    }

    /// Turns an event into a piece. A value with a name is read as a whole to be found again.
    fn piece(&mut self, (event, line): (Event<'a>, usize)) -> Result<Placed<'a>, Damage> {
        let (piece, name) = match event {
            Event::Scalar(text, style, name, tag) => {
                let text = Text {
                    content: text,
                    is_plain: style == ScalarStyle::Plain,
                    tag: tag.map(|tag| written(&tag)),
                };
                (Piece::Text(text), name)
            }
            Event::SequenceStart(name, _) => (Piece::List, name),
            Event::MappingStart(name, _) => (Piece::Map, name),
            Event::SequenceEnd | Event::MappingEnd => (Piece::End, 0),
            Event::Alias(name) => {
                // Unknown while the value it names is still being read, so it cannot hold itself.
                let node = self.named.get(&name).cloned();
                let node = node.ok_or_else(|| Damage::new(line, "store.not-named"))?;
                self.repeat(node, line)?;
                return self.next();
            }
            _ => return Err(Damage::new(line, "store.several")),
        };
        let first = (piece, line);
        self.count(&first)?;
        if name == 0 {
            return Ok(first);
        }
        let node = Rc::new(self.node(first)?);
        self.named.insert(name, Rc::clone(&node));
        self.repeat(node, line)?;
        self.next()
    }

    /// Goes through a value once more before reading on.
    fn repeat(&mut self, node: Rc<Node<'a>>, line: usize) -> Result<(), Damage> {
        self.repeated += node.len();
        if self.repeated > MAX_REPEATED {
            return Err(Damage::new(line, "store.too-many-repeats"));
        }
        self.repeats.push((node, 0));
        Ok(())
    }

    fn count(&mut self, (piece, line): &Placed<'a>) -> Result<(), Damage> {
        match piece {
            Piece::Text(_) => {}
            Piece::List | Piece::Map => self.depth += 1,
            Piece::End => self.depth = self.depth.saturating_sub(1),
        }
        if self.depth > MAX_DEPTH {
            return Err(Damage::new(*line, "store.too-deep"));
        }
        Ok(())
    }
}

/// `<<` would add values from elsewhere in the file. Nobody would notice that they are missing.
fn check_key(key: &Text<'_>, line: usize) -> Result<(), Damage> {
    if key.is_plain && key.content == "<<" {
        return Err(Damage::new(line, "store.merge"));
    }
    if key.content.len() > 100 && Scalar(&key.content).to_string().len() > MAX_KEY {
        return Err(Damage::new(line, "store.long-key"));
    }
    Ok(())
}

fn written(tag: &Tag) -> Box<str> {
    if tag.is_yaml_core_schema() {
        format!("!!{}", tag.suffix).into()
    } else {
        format!("!<{}{}>", tag.handle, tag.suffix).into()
    }
}

/// A value in one line, as it can stand behind any key or in any list. Its texts and kinds stay
/// the same.
pub(crate) fn in_one_line(node: &Node<'_>) -> Result<String, Damage> {
    /// What stands around, and how many texts, lists and maps it has so far.
    enum Around {
        List(usize),
        Map(usize),
    }
    let mut out = String::new();
    let mut around = Vec::new();
    for (piece, line) in node {
        if let Piece::End = piece {
            out.push(match around.pop() {
                Some(Around::Map(_)) => '}',
                _ => ']',
            });
            continue;
        }
        let is_key = match around.last_mut() {
            Some(Around::List(count)) => {
                out.push_str(if *count > 0 { ", " } else { "" });
                *count += 1;
                false
            }
            Some(Around::Map(count)) => {
                let is_key = count.is_multiple_of(2);
                let between = if is_key { ", " } else { ": " };
                out.push_str(if *count > 0 { between } else { "" });
                *count += 1;
                is_key
            }
            None => false,
        };
        match piece {
            Piece::Text(text) => {
                if is_key {
                    check_key(text, *line)?;
                }
                text.write(&mut out);
            }
            _ if is_key => return Err(Damage::new(*line, "store.not-key")),
            Piece::List => {
                out.push('[');
                around.push(Around::List(0));
            }
            _ => {
                out.push('{');
                around.push(Around::Map(0));
            }
        }
    }
    Ok(out)
}
