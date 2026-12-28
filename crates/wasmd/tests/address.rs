//! Compare the host-visible bytes, errors and gas with the Go keeper's api.go.

use cosmos_sdk_wasmd::{AddressApi, Verifier, Version};

fn compare(api: AddressApi<'_>, rows: &str) -> Result<(), Box<dyn std::error::Error>> {
    for line in rows.lines() {
        let parts = line.split('\t').collect::<Vec<_>>();
        let [op, input, want, reason, gas] = parts.as_slice() else {
            return Err(line.into());
        };
        let input = hex::decode(input)?;
        let (result, cost) = match *op {
            "canonicalize" => api.canonicalize(&input),
            "validate" => {
                let (value, cost) = api.validate(&input);
                (value.map(|()| Vec::new()), cost)
            }
            "humanize" => {
                let (value, cost) = api.humanize(&input);
                (value.map(String::into_bytes), cost)
            }
            _ => return Err(line.into()),
        };
        let expected = if reason.is_empty() {
            Ok(hex::decode(want)?)
        } else {
            assert_eq!(*want, "");
            Err(String::from_utf8(hex::decode(reason)?)?)
        };
        assert_eq!(result, expected, "{line}");
        assert_eq!(cost, gas.parse::<u64>()?, "{line}");
    }
    assert_eq!(rows.lines().count(), 100);
    Ok(())
}

#[test]
fn wasmd_hosts_match_their_go_applications() -> Result<(), Box<dyn std::error::Error>> {
    compare(
        AddressApi {
            prefix: "cosmos",
            version: Version::V0_60_11,
            verifier: Verifier::Sdk,
        },
        include_str!("fixtures/gaia.tsv"),
    )?;
    compare(
        AddressApi {
            prefix: "osmo",
            version: Version::V0_54_12,
            verifier: Verifier::Osmosis,
        },
        include_str!("fixtures/osmosis.tsv"),
    )
}

#[test]
fn wasm_version_selects_validation_gas_independently_of_prefix_and_verifier() {
    let legacy = AddressApi {
        prefix: "osmo",
        version: Version::V0_54_12,
        verifier: Verifier::Osmosis,
    };
    let newer = AddressApi {
        version: Version::V0_60_11,
        ..legacy
    };
    let bad = b"invalid";
    assert_eq!(legacy.validate(bad).1, 1_260_000);
    assert_eq!(newer.validate(bad).1, 560_000);
    assert_eq!(legacy.canonicalize(bad), newer.canonicalize(bad));
    let upper = b"OSMO1FD95KJ6TFD95KJ6TFD95KJ6TFD95KJ6TYJVZM0";
    for api in [legacy, newer] {
        assert_eq!(api.canonicalize(upper).0, Ok(vec![0x4b; 20]));
        assert_eq!(
            api.validate(upper),
            (Err("address not normalized".into()), 1_260_000)
        );
    }
}
