//! Expected values at SDK wire, sign and rounding boundaries.

use cosmos_sdk_math::parse::{Base, ScanError, bounded};
use cosmos_sdk_math::{DOUBLE_SCALE, LEGACY_SCALE, Precision};
use num_bigint::{BigInt, BigUint};

#[test]
fn syntax_and_leading_zeroes_are_decided_before_conversion() {
    let digits = "9".repeat(2048);
    assert_eq!(
        bounded(digits.as_bytes(), Base::Auto),
        Err(ScanError::TooLong)
    );
    assert_eq!(
        bounded(format!("{digits}_").as_bytes(), Base::Auto),
        Err(ScanError::Syntax)
    );
    let padded = format!("-0x{}f", "0_".repeat(1024));
    assert_eq!(
        bounded(padded.as_bytes(), Base::Auto),
        Ok(BigInt::from(-15))
    );
    assert_eq!(bounded(b"0_7", Base::Ten), Err(ScanError::Syntax));
    assert_eq!(bounded(b"+0079", Base::Ten), Ok(BigInt::from(79)));
    assert_eq!(bounded(b"+0079", Base::Auto), Err(ScanError::Syntax));
}

#[test]
fn the_scanner_leaves_range_decisions_to_the_type() {
    let v = BigInt::from(1) << 256usize;
    let max_scaled = &v * BigInt::from(10u8).pow(18) - 1u8;
    for n in [v, max_scaled] {
        let text = format!("0b{n:b}");
        assert_eq!(bounded(text.as_bytes(), Base::Auto), Ok(n));
    }
}

#[test]
fn rounding_matches_decimal_vectors_on_both_sides_of_zero() {
    assert_eq!(*LEGACY_SCALE, BigUint::from(10u8).pow(18));
    assert_eq!(*DOUBLE_SCALE, BigUint::from(10u8).pow(36));
    for (p, places) in [(Precision::Legacy, 18), (Precision::Double, 36)] {
        let tenth = BigInt::from(10u8).pow(places - 1);
        for (input, nearest, ceiling) in [
            (0, 0, 0),
            (5, 0, 1),
            (-5, 0, 0),
            (14, 1, 2),
            (15, 2, 2),
            (-15, -2, -1),
            (20, 2, 2),
            (25, 2, 3),
            (-25, -2, -2),
            (26, 3, 3),
            (-26, -3, -2),
        ] {
            let value = &tenth * BigInt::from(input);
            assert_eq!(p.round(&value), BigInt::from(nearest));
            assert_eq!(p.round_up(&value), BigInt::from(ceiling));
        }
    }
}

#[test]
fn checked_errors_and_big_int_panics_have_distinct_text() {
    use cosmos_sdk_math::{Int, LegacyDec, MathError, Uint};
    let zero = MathError::DivideByZero;
    assert_eq!(Int::one().checked_quo(&Int::zero()), Err(zero.clone()));
    assert_eq!(Uint::one().checked_quo(&Uint::zero()), Err(zero.clone()));
    assert_eq!(
        LegacyDec::one().checked_quo(&LegacyDec::zero()),
        Err(zero.clone())
    );
    assert_eq!(zero.to_string(), "divide by zero");
    assert_eq!(zero.panic_message(), "division by zero");
    let range = MathError::IntOverflow;
    assert_eq!(range.panic_message(), range.to_string());
}

#[test]
fn scaling_checks_the_exact_256_bit_boundary() -> Result<(), cosmos_sdk_math::MathError> {
    use cosmos_sdk_math::{Int, MathError};
    for sign in [-1, 1] {
        let value = Int::new_with_decimal(sign, 77)?;
        assert_eq!(value.as_bigint().bits(), 256);
        assert_eq!(
            Int::new_with_decimal(sign * 2, 77),
            Err(MathError::IntOutOfRange)
        );
        assert_eq!(
            Int::new_with_decimal(sign, 78),
            Err(MathError::IntOutOfRange)
        );
    }
    assert_eq!(Int::new_with_decimal(0, u32::MAX)?, Int::zero());
    Ok(())
}

#[test]
fn division_keeps_one_scale_of_guard_digits_before_rounding() {
    use cosmos_sdk_math::MathError;
    for (precision, places) in [(Precision::Legacy, 18), (Precision::Double, 36)] {
        let scale = BigInt::from(10u8).pow(places);
        let denominator = &scale * &scale * 2u8;
        // With one extra numerator atom, the exact result exceeds a
        // half. The SDK truncates that difference before it rounds.
        for (multiple, atoms, expected) in [
            (1, 0, 0),
            (1, 1, 0),
            (1, 2, 1),
            (3, -1, 1),
            (3, 0, 2),
            (5, 1, 2),
            (5, 2, 3),
        ] {
            let numerator = &scale * BigInt::from(multiple) + BigInt::from(atoms);
            let expected = BigInt::from(expected);
            assert_eq!(
                precision.quotient_unsigned(numerator.magnitude(), denominator.magnitude()),
                Ok(expected.magnitude().clone())
            );
            assert_eq!(
                precision.quotient(&numerator, &denominator),
                Ok(expected.clone())
            );
            assert_eq!(
                precision.quotient(&numerator, &-&denominator),
                Ok(-&expected)
            );
            assert_eq!(
                precision.quotient(&-&numerator, &denominator),
                Ok(-&expected)
            );
            assert_eq!(
                precision.quotient(&-&numerator, &-&denominator),
                Ok(expected)
            );
        }
        let zero = BigInt::from(0);
        assert_eq!(precision.quotient(&zero, &scale), Ok(zero.clone()));
        assert_eq!(
            precision.quotient(&scale, &zero),
            Err(MathError::DivideByZero)
        );
    }
}
