//! Compare real x/auth size and signature meter calls for each supported SDK.

use cosmos_sdk_gas::ante::{
    Key, SignatureCosts, SignatureError, charge_signature, charge_size, simulated_signature_bytes,
};
use cosmos_sdk_version::SdkVersion;

#[test]
fn sdk_charges_and_key_policy_match_go() -> Result<(), Box<dyn std::error::Error>> {
    let mut checked = 0;
    for line in include_str!("fixtures/ante.tsv").lines() {
        let fields: Vec<_> = line.split('\t').collect();
        match fields.as_slice() {
            ["verify", key, ed, k1, cost, descriptor, other, gaia] => {
                let kind = match *key {
                    "ed25519" => Key::Ed25519,
                    "secp256k1" => Key::Secp256k1,
                    "secp256r1" => Key::Secp256r1,
                    _ => return Err(line.into()),
                };
                let params = SignatureCosts {
                    ed25519: ed.parse()?,
                    secp256k1: k1.parse()?,
                };
                for &sdk in SdkVersion::SUPPORTED {
                    let rejected: bool = if sdk == SdkVersion::UpstreamV0_53_9 {
                        gaia
                    } else {
                        other
                    }
                    .parse()?;
                    let mut log = Vec::new();
                    let result = charge_signature(sdk, kind, params, |gas, label| {
                        log.push((gas, label));
                        Ok::<_, ()>(())
                    });
                    assert_eq!(log, [(cost.parse()?, *descriptor)]);
                    let expected = if rejected {
                        Err(SignatureError::UnsupportedEd25519)
                    } else {
                        Ok(())
                    };
                    assert_eq!(result, expected, "{sdk:?} {line}");
                }
            }
            ["size", len, multi, limit, rate, len_tx, base, mock] => {
                let mut calls = Vec::new();
                let mut consume = |gas, label| {
                    calls.push((gas, label));
                    Ok::<_, String>(())
                };
                let rate = rate.parse()?;
                let limit = multi.parse::<bool>()?.then_some(limit.parse()?);
                let key = vec![0; len.parse()?];
                let bytes = simulated_signature_bytes(&key, limit);
                charge_size(len_tx.parse()?, rate, &mut consume)?;
                charge_size(bytes, rate, consume)?;
                assert_eq!(
                    calls,
                    [(base.parse()?, "txSize"), (mock.parse()?, "txSize")]
                );
            }
            _ => return Err(line.into()),
        }
        checked += 1;
    }
    assert_eq!(checked, 39);
    Ok(())
}

#[test]
fn an_exhausted_meter_precedes_ed25519_rejection() {
    let params = SignatureCosts {
        ed25519: 4,
        secp256k1: 11,
    };
    let sdk = SdkVersion::OsmosisV0_50_14V30;
    let result = charge_signature(sdk, Key::Ed25519, params, |cost, _| Err(cost));
    assert_eq!(result, Err(SignatureError::Charge(4)));
    assert_eq!(charge_size(4, 3, |gas, _| Err(gas)), Err(12));
}

#[test]
fn amino_key_length_prefix_grows_at_the_varint_boundary() {
    assert_eq!(simulated_signature_bytes(&[0; 127], None), 201);
    assert_eq!(simulated_signature_bytes(&[0; 128], None), 203);
    assert_eq!(simulated_signature_bytes(&[0; 128], Some(4)), 812);
}
