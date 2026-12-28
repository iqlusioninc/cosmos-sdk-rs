//! Transaction and block gas have different zero-limit rules.

use cosmos_sdk_gas::{BlockGas, Gas, GasConfig, byte_cost};

#[test]
fn exact_fit_accepts_current_transaction_and_stops_the_next() {
    let mut meter = BlockGas::new(101);
    assert!(meter.consume(100));
    assert!(!meter.is_out_of_gas());
    assert!(meter.consume(1));
    assert_eq!(meter.consumed(), 101);
    assert!(meter.is_out_of_gas());
}

#[test]
fn excess_charge_remains_in_the_total() {
    let mut meter = BlockGas::new(101);
    assert!(meter.consume(3));
    assert!(!meter.consume(99));
    assert_eq!(meter.consumed(), 102);
    assert!(meter.is_out_of_gas());
    assert!(!meter.consume(Gas::MAX));
    assert_eq!(meter.consumed(), Gas::MAX);
}

#[test]
fn nonpositive_consensus_limits_allow_the_next_transaction() {
    for max in [i64::MIN, -1, 0] {
        let mut meter = BlockGas::new(max);
        assert!(meter.consume(Gas::MAX));
        assert!(meter.consume(1));
        assert_eq!(meter.consumed(), Gas::MAX);
        assert!(!meter.is_out_of_gas());
    }
}

#[test]
fn store_costs_follow_the_sdk_gas_configs() {
    for (config, costs) in [
        (GasConfig::kv(), [1000, 1000, 1000, 3, 2000, 30, 30]),
        (GasConfig::transient(), [100, 100, 100, 0, 200, 3, 3]),
    ] {
        assert_eq!(
            [
                config.has_cost,
                config.delete_cost,
                config.read_cost_flat,
                config.read_cost_per_byte,
                config.write_cost_flat,
                config.write_cost_per_byte,
                config.iter_next_cost_flat
            ],
            costs
        );
    }
    assert_eq!(
        byte_cost(GasConfig::kv().write_cost_per_byte, 16),
        Some(480)
    );
    assert_eq!(byte_cost(Gas::MAX, 2), None);
    assert_eq!(byte_cost(0, usize::MAX), Some(0));
}
