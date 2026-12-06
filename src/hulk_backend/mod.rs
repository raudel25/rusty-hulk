pub mod math;
pub mod process;

use crate::hulk_ast::{ImpType, Span};
use crate::hulk_semantic_check::CheckedProgram;
use std::io::Write;

/// An error raised while executing a program.
#[derive(Debug, Clone)]
pub struct RuntimeError {
    pub message: String,
    pub span: Span,
}

impl RuntimeError {
    pub fn new(message: String, span: Span) -> Self {
        Self { message, span }
    }
}

/// Executes programs that passed the semantic check. The CLI only depends on
/// this trait, so the interpreter can be replaced by a compiler that generates
/// code, runs it and forwards its output to `out`.
pub trait Backend {
    fn execute(&self, program: &CheckedProgram, out: &mut (dyn Write + Send)) -> Result<(), RuntimeError>;
}

/// Integers below 1e15 are shown without decimals (`3`, not `3.0`). Other
/// numbers are shown with up to 15 significant digits and no trailing zeros,
/// in scientific notation outside [1e-5, 1e15), like C's `%.15g`. The digits
/// come from `math::significant_digits`, which the MIPS runtime computes the
/// same way, so every backend prints the same.
pub fn format_number(n: f64) -> String {
    if !n.is_finite() {
        return format!("{}", n);
    }
    if n.fract() == 0.0 && n.abs() < 1e15 {
        return format!("{}", n as i64);
    }

    let negative = n < 0.0;
    let (digits, exponent) = math::significant_digits(n.abs());
    let digits = digits.trim_end_matches('0');
    let sign = if negative { "-" } else { "" };

    if (-5..15).contains(&exponent) {
        let text = if exponent >= 0 {
            let point = exponent as usize + 1;
            if digits.len() <= point {
                format!("{}{}", digits, "0".repeat(point - digits.len()))
            } else {
                format!("{}.{}", &digits[..point], &digits[point..])
            }
        } else {
            format!("0.{}{}", "0".repeat((-exponent - 1) as usize), digits)
        };
        format!("{}{}", sign, text)
    } else {
        let (first, rest) = digits.split_at(1);
        let fraction = if rest.is_empty() { String::new() } else { format!(".{}", rest) };
        let exponent_sign = if exponent < 0 { '-' } else { '+' };
        format!("{}{}{}e{}{:02}", sign, first, fraction, exponent_sign, exponent.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::format_number;

    #[test]
    fn numbers_have_up_to_15_significant_digits() {
        let cases = [
            (3.0, "3"),
            (-42.0, "-42"),
            (1.5, "1.5"),
            (0.1 + 0.2, "0.3"),
            (1.0 / 3.0, "0.333333333333333"),
            (-2.0 / 3.0, "-0.666666666666667"),
            (123.456, "123.456"),
            (0.00001, "0.00001"),
            (0.000001, "1e-06"),
            (1.5e20, "1.5e+20"),
            (1e15, "1e+15"),
            (123456789012.5, "123456789012.5"),
            (f64::INFINITY, "inf"),
        ];

        for (n, text) in cases {
            assert_eq!(format_number(n), text, "{}", n);
        }
    }
}

/// Removes the quotes of a string literal and resolves its escapes.
pub fn unescape(literal: &str) -> String {
    let inner = &literal[1..literal.len() - 1];
    let mut result = String::with_capacity(inner.len());
    let mut chars = inner.chars();

    while let Some(c) = chars.next() {
        if c != '\\' {
            result.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => result.push('\n'),
            Some('t') => result.push('\t'),
            Some('r') => result.push('\r'),
            Some(other) => result.push(other),
            None => result.push('\\'),
        }
    }

    result
}

/// The name of an annotated type, as the semantic check names it.
pub fn imp_type_name(imp_type: &ImpType) -> String {
    match imp_type {
        ImpType::Literal { name, .. } => name.clone(),
        ImpType::WithVec { imp_type, .. } => format!("{}[]", imp_type_name(imp_type)),
        ImpType::WithIter { imp_type, .. } => format!("{}*", imp_type_name(imp_type)),
        ImpType::WithFunc {
            args, return_type, ..
        } => format!(
            "({}) -> {}",
            args.iter().map(imp_type_name).collect::<Vec<_>>().join(", "),
            imp_type_name(return_type)
        ),
        ImpType::Error => "Error".to_string(),
    }
}
