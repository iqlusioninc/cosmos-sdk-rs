//! Metered cursors must remain lazy when a visitor exits early or gas runs out.

use cosmos_sdk_gas::{GasConfig, MeteredCursor, StoreCharge};

#[test]
fn empty_iterator_charges_once_and_stays_empty() -> Result<(), &'static str> {
    let mut charges = Vec::new();
    let mut bill = |step: StoreCharge| {
        charges.push(step.descriptor);
        Ok(())
    };
    let mut scan = MeteredCursor::open(GasConfig::kv(), None::<([u8; 1], [u8; 1])>, &mut bill)?;
    assert_eq!(scan.advance(&mut bill, |_| Err("polled again"))?, None);
    assert_eq!(charges, ["IterNextFlat"]);
    Ok(())
}

#[test]
fn charge_current_row_before_advancing_and_keep_it_on_error() -> Result<(), &'static str> {
    let first = (b"k", b"val");
    let mut scan = MeteredCursor::open(GasConfig::kv(), Some(first), |_| Ok(()))?;
    assert_eq!(scan.current(), Some(&first));
    let failed = scan.advance(|_| Err("gas"), |_| Err("read after error"));
    assert_eq!(failed, Err("gas"));
    assert_eq!(scan.current(), Some(&first));
    let failed = scan.advance(|_| Ok(()), |_| Err("failed read"));
    assert_eq!(failed, Err("failed read"));
    assert_eq!(scan.current(), Some(&first));
    let mut steps = Vec::new();
    assert_eq!(
        scan.advance(
            |op| {
                steps.push(op.amount);
                Ok(())
            },
            |_| Ok(None)
        )?,
        Some(first)
    );
    assert_eq!(steps, [Some(3), Some(9), Some(30)]);
    assert!(scan.into_current().is_none());
    Ok(())
}
