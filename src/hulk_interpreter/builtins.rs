use crate::hulk_ast::Span;
use crate::hulk_backend::{math, RuntimeError};
use crate::hulk_interpreter::evaluator::{EvalResult, Evaluator};
use crate::hulk_interpreter::value::Value;
use crate::hulk_semantic_check::builtins::{
    BUILTIN_FUNCTIONS, COS_FUNCTION, EXP_FUNCTION, LOG_FUNCTION, PRINT_FUNCTION, RAND_FUNCTION, RANGE_FUNCTION,
    RANGE_TYPE, SIN_FUNCTION, SQRT_FUNCTION,
};

/// The builtin `Range` type, as the specification defines it (L925). It is
/// interpreted like any other type, so it can be inherited.
pub const RANGE_PRELUDE: &str = "
type Range(min: Number, max: Number) {
    min = min;
    max = max;
    current = min - 1;
    next(): Boolean => (self.current := self.current + 1) < self.max;
    current(): Number => self.current;
}
0;
";

pub fn builtin_name(name: &str) -> Option<&'static str> {
    BUILTIN_FUNCTIONS
        .iter()
        .find(|(builtin, _)| *builtin == name)
        .map(|(builtin, _)| *builtin)
}

impl<'a, 't> Evaluator<'a, 't> {
    pub(super) fn call_builtin(
        &mut self,
        name: &'static str,
        args: Vec<Value<'a>>,
        span: &Span,
    ) -> EvalResult<'a> {
        match name {
            PRINT_FUNCTION => {
                let text = self.to_string(&args[0], span)?;
                writeln!(self.out, "{}", text).map_err(|e| {
                    RuntimeError::new(format!("Cannot write the output: {}", e), span.clone())
                })?;
                Ok(args[0].clone())
            }
            SQRT_FUNCTION => Ok(Value::Number(self.number(&args[0], span)?.sqrt())),
            SIN_FUNCTION => Ok(Value::Number(math::sin(self.number(&args[0], span)?))),
            COS_FUNCTION => Ok(Value::Number(math::cos(self.number(&args[0], span)?))),
            EXP_FUNCTION => Ok(Value::Number(math::exp(self.number(&args[0], span)?))),
            LOG_FUNCTION => {
                let base = self.number(&args[0], span)?;
                let x = self.number(&args[1], span)?;
                Ok(Value::Number(math::log(base, x)))
            }
            RAND_FUNCTION => Ok(Value::Number(self.next_random())),
            RANGE_FUNCTION => self.construct(RANGE_TYPE, args, span),
            _ => Err(RuntimeError::new(
                format!("Function {} is not defined", name),
                span.clone(),
            )),
        }
    }

    /// A number in [0, 1), with xorshift64.
    fn next_random(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as f64 / (1u64 << 53) as f64
    }
}
