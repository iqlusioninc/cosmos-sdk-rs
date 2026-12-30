//! Argument errors from the public ibc-go `MerkleProof` API.
use cosmos_sdk_ibc::{IbcGo, commitment::ProofArguments};
use std::error::Error;

#[test]
fn proof_arguments_match_both_go_keepers() -> Result<(), Box<dyn Error>> {
    for (host, table) in [
        (IbcGo::V8, include_str!("proof-arguments-v8.tsv")),
        (IbcGo::V10, include_str!("proof-arguments-v10.tsv")),
    ] {
        assert_eq!(table.lines().count(), 23);
        for row in table.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            let [
                proofs,
                specs,
                missing,
                path,
                root,
                membership,
                code,
                message,
            ] = fields[..]
            else {
                return Err(format!("malformed commitment row {row}").into());
            };
            let arguments = ProofArguments {
                proofs: proofs.parse()?,
                specs: specs.parse()?,
                missing_spec: usize::try_from(missing.parse::<i32>()?).ok(),
                path: path.parse()?,
            };
            let root: &[u8] = if root.parse()? { &[1] } else { &[] };
            let value = membership.parse::<bool>()?.then_some([].as_slice());
            let error = arguments
                .validate(host, root, value)
                .err()
                .ok_or("accepted invalid arguments")?;
            assert_eq!(error.code(), code.parse::<u32>()?, "{row}");
            let kind = if error.code() == 4 {
                "invalid merkle proof"
            } else {
                "invalid proof"
            };
            assert_eq!(format!("{error}: {kind}"), message, "{row}");
        }
    }
    Ok(())
}

#[test]
fn absence_and_nonempty_membership_are_distinct() {
    let args = ProofArguments {
        proofs: 2,
        specs: 2,
        missing_spec: None,
        path: 2,
    };
    for host in [IbcGo::V10, IbcGo::V8, IbcGo::V10] {
        assert_eq!(args.validate(host, &[1], None), Ok(()));
        assert_eq!(args.validate(host, &[1], Some(b"value")), Ok(()));
        assert!(args.validate(host, &[1], Some(b"")).is_err());
    }
}
