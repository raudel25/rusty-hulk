//! Documents of the formatter: text with the places where a line can break,
//! laid out in the style of Wadler's "A prettier printer". A group is printed
//! on one line when it fits in the width, and with all of its lines broken
//! when it does not.

pub const WIDTH: usize = 80;

/// One level of indentation: some spaces or a tab, and the columns it takes.
#[derive(Debug, Clone, PartialEq)]
pub struct Indent {
    pub text: String,
    pub width: usize,
}

impl Indent {
    pub fn spaces(n: usize) -> Self {
        Self {
            text: " ".repeat(n),
            width: n,
        }
    }

    /// A tab, which the width of the lines counts as `width` columns.
    pub fn tab(width: usize) -> Self {
        Self {
            text: "\t".to_string(),
            width,
        }
    }
}

impl Default for Indent {
    fn default() -> Self {
        Self::spaces(4)
    }
}

#[derive(Debug, Clone)]
pub enum Doc {
    Text(String),
    /// A space, or a line break in a broken group.
    Line,
    /// Nothing, or a line break in a broken group.
    SoftLine,
    /// Always a line break; the groups around it are broken.
    HardLine,
    Concat(Vec<Doc>),
    /// Its line breaks are indented one more level.
    Nest(Box<Doc>),
    /// The flag says that it has a hard line, so it is always broken.
    Group(Box<Doc>, bool),
}

pub fn text(s: impl Into<String>) -> Doc {
    Doc::Text(s.into())
}

pub fn concat(docs: Vec<Doc>) -> Doc {
    Doc::Concat(docs)
}

pub fn nest(doc: Doc) -> Doc {
    Doc::Nest(Box::new(doc))
}

pub fn group(doc: Doc) -> Doc {
    let hard = doc.has_hard_line();
    Doc::Group(Box::new(doc), hard)
}

/// The documents separated by `separator`.
pub fn join(docs: Vec<Doc>, separator: Doc) -> Doc {
    let mut parts = Vec::new();
    for (i, doc) in docs.into_iter().enumerate() {
        if i > 0 {
            parts.push(separator.clone());
        }
        parts.push(doc);
    }
    Doc::Concat(parts)
}

impl Doc {
    pub fn has_hard_line(&self) -> bool {
        match self {
            Doc::HardLine => true,
            Doc::Text(_) | Doc::Line | Doc::SoftLine => false,
            Doc::Concat(docs) => docs.iter().any(Doc::has_hard_line),
            Doc::Nest(doc) => doc.has_hard_line(),
            Doc::Group(_, hard) => *hard,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Flat,
    Break,
}

/// Lays out a document, without trailing whitespace in its lines.
pub fn render(doc: &Doc, unit: &Indent) -> String {
    let mut out = String::new();
    let mut column = 0;
    let mut stack: Vec<(usize, Mode, &Doc)> = vec![(0, Mode::Break, doc)];

    while let Some((indent, mode, doc)) = stack.pop() {
        match doc {
            Doc::Text(s) => {
                out.push_str(s);
                column += s.chars().count();
            }
            Doc::Line | Doc::SoftLine if mode == Mode::Flat => {
                if matches!(doc, Doc::Line) {
                    out.push(' ');
                    column += 1;
                }
            }
            Doc::Line | Doc::SoftLine | Doc::HardLine => {
                trim_end(&mut out);
                out.push('\n');
                out.push_str(&unit.text.repeat(indent));
                column = indent * unit.width;
            }
            Doc::Concat(docs) => {
                for doc in docs.iter().rev() {
                    stack.push((indent, mode, doc));
                }
            }
            Doc::Nest(doc) => stack.push((indent + 1, mode, doc)),
            Doc::Group(doc, hard) => {
                let mode = if *hard {
                    Mode::Break
                } else if mode == Mode::Flat || fits(WIDTH as isize - column as isize, doc, &stack) {
                    Mode::Flat
                } else {
                    Mode::Break
                };
                stack.push((indent, mode, doc));
            }
        }
    }

    trim_end(&mut out);
    out.push('\n');
    out
}

fn trim_end(out: &mut String) {
    let trimmed = out.trim_end_matches([' ', '\t']).len();
    out.truncate(trimmed);
}

/// Whether a group fits in the rest of the line when printed flat, with what
/// follows it up to the next line break.
fn fits(mut width: isize, doc: &Doc, rest: &[(usize, Mode, &Doc)]) -> bool {
    let mut pending: Vec<(Mode, &Doc)> = vec![(Mode::Flat, doc)];
    let mut rest = rest.iter().rev();

    while width >= 0 {
        let (mode, doc) = match pending.pop() {
            Some(next) => next,
            None => match rest.next() {
                Some((_, mode, doc)) => (*mode, *doc),
                None => return true,
            },
        };
        match doc {
            Doc::Text(s) => width -= s.chars().count() as isize,
            Doc::Line if mode == Mode::Flat => width -= 1,
            Doc::SoftLine if mode == Mode::Flat => {}
            Doc::Line | Doc::SoftLine | Doc::HardLine => return true,
            Doc::Concat(docs) => {
                for doc in docs.iter().rev() {
                    pending.push((mode, doc));
                }
            }
            Doc::Nest(doc) => pending.push((mode, doc)),
            Doc::Group(doc, hard) => {
                pending.push((if *hard { Mode::Break } else { mode }, doc));
            }
        }
    }
    false
}
