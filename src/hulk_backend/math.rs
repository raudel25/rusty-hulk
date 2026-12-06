//! The numeric functions of HULK, computed the same way in every backend.
//!
//! These are the algorithms of the MIPS runtime (`src/hulk_mips/runtime.s`),
//! with the same operations in the same order. Since IEEE doubles are
//! deterministic, every backend gets the same bits, and prints the same
//! digits. Keep both in sync.

const LN2: f64 = 0.6931471805599453;
const LN2_HIGH: f64 = 0.6931471803691238;
const LN2_LOW: f64 = 1.9082149292705877e-10;
const INV_LN2: f64 = 1.4426950408889634;
const SQRT2: f64 = 1.4142135623730951;
const PI: f64 = 3.141592653589793;
const HALF_PI: f64 = 1.5707963267948966;
const TWO_PI: f64 = 6.283185307179586;
const TWO_PI_LOW: f64 = 2.4492935982947064e-16;
const INV_TWO_PI: f64 = 0.15915494309189535;

/// Whether `x` is an integer (not NaN or infinite).
pub fn is_integer(x: f64) -> bool {
    !x.is_nan() && !x.is_infinite() && x.floor() == x
}

fn trunc(x: f64) -> f64 {
    if x < 0.0 {
        -(-x).floor()
    } else {
        x.floor()
    }
}

/// `x - trunc(x / y) y`, like fmod.
pub fn modulus(x: f64, y: f64) -> f64 {
    x - trunc(x / y) * y
}

/// Integer exponents by repeated squaring, which is exact when the result
/// is representable; `exp(y ln x)` for the others.
pub fn pow(x: f64, y: f64) -> f64 {
    if !is_integer(y) || 2147483647.0 < y.abs() {
        return exp(ln(x) * y);
    }

    let mut n = trunc(y) as i32;
    let negative = n < 0;
    if negative {
        n = -n;
    }
    let mut result = 1.0;
    let mut base = x;
    while n != 0 {
        if n & 1 == 1 {
            result *= base;
        }
        base *= base;
        n = ((n as u32) >> 1) as i32;
    }
    if negative {
        1.0 / result
    } else {
        result
    }
}

/// `x = k ln2 + r` with `|r| <= ln2 / 2`, a Taylor series for `e^r` in
/// Horner form, scaled by `2^k`.
pub fn exp(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if 709.782712893384 < x {
        return f64::INFINITY;
    }
    if x < -745.2 {
        return 0.0;
    }

    let k = (x * INV_LN2 + 0.5).floor();
    let mut steps = trunc(k) as i32;
    let r = x - k * LN2_HIGH;
    let r = r - k * LN2_LOW;

    let mut p = 1.0;
    let mut n = 20.0;
    loop {
        p = 1.0 + r * p / n;
        n -= 1.0;
        if n < 1.0 {
            break;
        }
    }

    let factor = if steps >= 0 { 2.0 } else { 0.5 };
    steps = steps.abs();
    for _ in 0..steps {
        p *= factor;
    }
    p
}

/// `x = m 2^k` with `m` in `[sqrt(2)/2, sqrt(2)]`, and
/// `ln m = 2 s (1 + s^2/3 + s^4/5 + ...)` with `s = (m - 1) / (m + 1)`.
pub fn ln(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x.is_infinite() {
        return x;
    }

    let mut m = x;
    let mut k = 0;
    while 2.0 <= m {
        m *= 0.5;
        k += 1;
    }
    while m < 1.0 {
        m *= 2.0;
        k -= 1;
    }
    if SQRT2 < m {
        m *= 0.5;
        k += 1;
    }

    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    let mut n = 41.0;
    let mut p = 1.0 / n;
    loop {
        n -= 2.0;
        p *= s2;
        p += 1.0 / n;
        if !(1.0 < n) {
            break;
        }
    }
    p *= s;
    p += p;
    p + k as f64 * LN2
}

/// `x` reduced to `[-pi, pi]`.
fn reduce_angle(x: f64) -> f64 {
    let k = (x * INV_TWO_PI + 0.5).floor();
    let r = x - k * TWO_PI;
    r - k * TWO_PI_LOW
}

/// `r (1 - r^2/(2 3) (1 - r^2/(4 5) (1 - ...)))`
fn sin_series(r: f64) -> f64 {
    let r2 = r * r;
    let mut p = 1.0;
    let mut k = 40.0;
    loop {
        let d = (k + 1.0) * k;
        p = 1.0 - r2 * p / d;
        k -= 2.0;
        if k < 1.0 {
            break;
        }
    }
    p * r
}

/// `1 - r^2/(1 2) (1 - r^2/(3 4) (1 - ...))`
fn cos_series(r: f64) -> f64 {
    let r2 = r * r;
    let mut p = 1.0;
    let mut k = 40.0;
    loop {
        let d = (k - 1.0) * k;
        p = 1.0 - r2 * p / d;
        k -= 2.0;
        if k < 1.0 {
            break;
        }
    }
    p
}

pub fn sin(x: f64) -> f64 {
    let mut r = reduce_angle(x);
    if HALF_PI < r {
        r = PI - r;
    } else if r < -HALF_PI {
        r = -PI - r;
    }
    sin_series(r)
}

pub fn cos(x: f64) -> f64 {
    let r = reduce_angle(x).abs();
    if HALF_PI < r {
        -cos_series(PI - r)
    } else {
        cos_series(r)
    }
}

/// `log(base, x) = ln x / ln base`
pub fn log(base: f64, x: f64) -> f64 {
    ln(x) / ln(base)
}

/// The 15 significant digits of a finite `x > 0` and its decimal exponent:
/// `x ~ d.dddddddddddddd 10^e`. Scaled in floating point, like the MIPS
/// runtime, rather than exactly.
pub fn significant_digits(x: f64) -> (String, i32) {
    let mut e = 0;
    let mut y = x;
    while 10.0 <= y {
        y /= 10.0;
        e += 1;
    }
    while y < 1.0 {
        y *= 10.0;
        e -= 1;
    }

    let mut m = (y * 1e14 + 0.5).floor();
    if 1e15 <= m {
        m = (m / 10.0 + 0.5).floor();
        e += 1;
    }
    (format!("{}", m as i64), e)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The series agree with the standard library to about 1e-15.
    #[test]
    fn close_to_the_standard_library() {
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-14 * b.abs().max(1.0);

        for i in -40..40 {
            let x = i as f64 * 0.37;
            assert!(close(sin(x), x.sin()), "sin {}", x);
            assert!(close(cos(x), x.cos()), "cos {}", x);
            assert!(close(exp(x / 3.0), (x / 3.0).exp()), "exp {}", x);
            assert!(close(pow(1.1, x), 1.1f64.powf(x)), "pow {}", x);
            if x > 0.0 {
                assert!(close(ln(x), x.ln()), "ln {}", x);
            }
        }
        assert_eq!(pow(2.0, 10.0), 1024.0);
        assert_eq!(log(2.0, 8.0), 3.0);
        assert_eq!(modulus(-7.0, 3.0), -1.0);
        assert_eq!(cos(0.0) + sin(0.0) + exp(0.0), 2.0);
    }
}
