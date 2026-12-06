#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn default() -> Self {
        Self { start: 0, end: 0 }
    }

    pub fn combine(start: &Span, end: &Span) -> Self {
        Self {
            start: start.start,
            end: end.end,
        }
    }
}
