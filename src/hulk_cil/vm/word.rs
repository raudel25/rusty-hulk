//! 64-bit words with NaN-boxing. A Number is an `f64` as is; the NaNs that
//! arithmetic produces are made canonical, so the other NaN patterns are free
//! to encode Booleans, heap pointers and the null value.

const CANONICAL_NAN: u64 = 0x7FF8_0000_0000_0000;
const TAG_MASK: u64 = 0xFFFF_0000_0000_0000;
const BOOLEAN_TAG: u64 = 0xFFF9_0000_0000_0000;
const POINTER_TAG: u64 = 0xFFFA_0000_0000_0000;
const NULL: u64 = 0xFFFB_0000_0000_0000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Word(u64);

impl Word {
    pub const NULL: Word = Word(NULL);

    pub fn number(n: f64) -> Word {
        if n.is_nan() {
            Word(CANONICAL_NAN)
        } else {
            Word(n.to_bits())
        }
    }

    pub fn boolean(b: bool) -> Word {
        Word(BOOLEAN_TAG | b as u64)
    }

    pub fn pointer(index: usize) -> Word {
        Word(POINTER_TAG | index as u64)
    }

    pub fn as_number(self) -> Option<f64> {
        match self.0 & TAG_MASK {
            BOOLEAN_TAG | POINTER_TAG | NULL => None,
            _ => Some(f64::from_bits(self.0)),
        }
    }

    pub fn as_boolean(self) -> Option<bool> {
        (self.0 & TAG_MASK == BOOLEAN_TAG).then(|| self.0 & 1 == 1)
    }

    pub fn as_pointer(self) -> Option<usize> {
        (self.0 & TAG_MASK == POINTER_TAG).then(|| (self.0 & !TAG_MASK) as usize)
    }

    pub fn is_null(self) -> bool {
        self.0 == NULL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_keep_their_kind() {
        for n in [0.0, -1.5, f64::INFINITY, f64::NEG_INFINITY, 1e300] {
            assert_eq!(Word::number(n).as_number(), Some(n));
        }
        assert!(Word::number(f64::NAN).as_number().unwrap().is_nan());
        assert!(Word::number(-f64::NAN).as_number().unwrap().is_nan());

        assert_eq!(Word::boolean(true).as_boolean(), Some(true));
        assert_eq!(Word::boolean(false).as_number(), None);
        assert_eq!(Word::pointer(42).as_pointer(), Some(42));
        assert!(Word::NULL.is_null());
        assert_eq!(Word::NULL.as_number(), None);
    }
}
