//! Go SDK operation vectors and point reads from signed chain fixtures.

use cosmos_sdk_proofs::{
    CommitmentOp, CommitmentProof, Error, Hash, ProofOp, ProofOps, StoreProof,
    verify_ibc_membership,
};
use prost::Message;
use serde_json::Value;

type Test = Result<(), Box<dyn std::error::Error>>;

fn bytes(value: &Value) -> Result<Vec<u8>, hex::FromHexError> {
    hex::decode(value.as_str().unwrap_or_default())
}

fn args(case: &Value) -> Result<Vec<Vec<u8>>, hex::FromHexError> {
    case["run_args_hex"]
        .as_array()
        .into_iter()
        .flatten()
        .map(bytes)
        .collect()
}

#[test]
fn go_commitment_operations() -> Test {
    for fixture in [
        include_str!("fixtures/iavl.json"),
        include_str!("fixtures/simple.json"),
    ] {
        let cases: Value = serde_json::from_str(fixture)?;
        for case in cases["cases"].as_array().ok_or("cases")? {
            let op = ProofOp {
                field_type: case["proof_op_type"].as_str().ok_or("type")?.to_owned(),
                key: bytes(&case["proof_op_key_hex"])?,
                data: bytes(&case["proof_op_data_hex"])?,
            };
            let checked = CommitmentOp::from_proof_op(op.clone())?;
            assert_eq!(checked.to_proof_op(), op);
            assert_eq!(checked.proof().key(), bytes(&case["key_hex"])?);
            assert_eq!(
                checked.proof().as_proto_bytes(),
                bytes(&case["proof_proto_hex"])?
            );
            let supplied = args(case)?;
            let refs: Vec<_> = supplied.iter().map(Vec::as_slice).collect();
            let root = Hash::try_from(bytes(&case["root_hash_hex"])?).map_err(|_| "root")?;
            assert_eq!(checked.run(&refs)?, [root]);
            assert_eq!(checked.proof().calculate_root(checked.spec())?, root);
        }
    }
    let recorded: Value = serde_json::from_str(include_str!("fixtures/ops.json"))?;
    let wire = bytes(&recorded["proof_ops_proto_hex"])?;
    let ops = ProofOps::decode(wire.as_slice())?;
    assert_eq!(ops.encode_to_vec(), wire);
    assert_eq!(ops.ops.len(), 2);
    // Go's standalone operation examples have unrelated roots.
    let pair = StoreProof::from_ops(ops.ops.try_into().map_err(|_| "pair")?, b"bank", &[10])?;
    let root = bytes(&recorded["ops"][1]["run_root_hex"])?;
    pair.store_root(&root)?;
    assert!(pair.verify(&root, Some(&[10])).is_err());
    Ok(())
}

#[test]
fn go_error_classes() -> Test {
    let cases: Value = serde_json::from_str(include_str!("fixtures/malformed.json"))?;
    for case in cases["cases"].as_array().ok_or("cases")? {
        let op = ProofOp {
            field_type: case["proof_op_type"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            key: bytes(&case["key_hex"])?,
            data: bytes(&case["data_hex"])?,
        };
        let error = match case["api"].as_str() {
            Some("proof_decode") => CommitmentProof::from_proto_bytes(op.data).err(),
            Some("op_decode") => CommitmentOp::from_proof_op(op).err(),
            Some("run") => {
                let supplied = args(case)?;
                let refs: Vec<_> = supplied.iter().map(Vec::as_slice).collect();
                CommitmentOp::from_proof_op(op)?.run(&refs).err()
            }
            _ => return Err("unknown API".into()),
        };
        let class = match error.ok_or("accepted malformed proof")? {
            Error::EmptyKey => "empty_key",
            Error::InvalidProofOpType(_) => "invalid_type",
            Error::InvalidProof(_) => "invalid_proof",
            Error::MalformedProto(_) => "malformed_proto",
            Error::UnsupportedProofKind(_) => "unsupported_kind",
        };
        assert_eq!(case["expected_error"], class);
    }
    Ok(())
}

#[derive(Message)]
struct MerkleProof {
    #[prost(bytes = "vec", repeated, tag = "1")]
    proofs: Vec<Vec<u8>>,
}

fn ibc_pair(ops: &[ProofOp; 2], app: &[u8], store: &[u8], key: &[u8], value: &[u8]) -> Test {
    let mut specs = [
        ics23::iavl_spec().encode_to_vec(),
        ics23::tendermint_spec().encode_to_vec(),
    ];
    let mut packet = MerkleProof {
        proofs: ops.iter().map(|op| op.data.clone()).collect(),
    };
    let proof = packet.encode_to_vec();
    verify_ibc_membership(&specs, app, store, key, value, &proof)?;
    assert!(verify_ibc_membership(&specs, app, b"other", key, value, &proof).is_err());
    assert!(verify_ibc_membership(&specs, app, store, key, b"other", &proof).is_err());
    assert!(verify_ibc_membership(&specs, app, store, key, value, &[]).is_err());
    packet.proofs.reverse();
    assert!(
        verify_ibc_membership(&specs, app, store, key, value, &packet.encode_to_vec()).is_err()
    );
    specs.reverse();
    assert!(verify_ibc_membership(&specs, app, store, key, value, &proof).is_err());
    Ok(())
}

#[test]
fn gaia_and_osmosis_reads_bind_both_path_components() -> Test {
    let cases: Vec<Value> = serde_json::from_str(include_str!("fixtures/reads.json"))?;
    assert_eq!(cases.len(), 4);
    for case in cases {
        let op = |i: usize| -> Result<ProofOp, Box<dyn std::error::Error>> {
            let op = &case["ops"][i];
            Ok(ProofOp {
                field_type: op["kind"].as_str().ok_or("op type")?.to_owned(),
                key: bytes(&op["key"])?,
                data: bytes(&op["data"])?,
            })
        };
        let ops = [op(0)?, op(1)?];
        let root = bytes(&case["app_hash"])?;
        let store = case["store"].as_str().ok_or("store")?.as_bytes();
        let key = bytes(&case["key"])?;
        let value = (!case["value"].is_null())
            .then(|| bytes(&case["value"]))
            .transpose()?;
        let pair = || StoreProof::from_ops(ops.clone(), store, &key);
        let checked = pair()?.verify(&root, value.as_deref())?;
        assert_eq!(checked.proof().value(), value.as_deref());
        assert_eq!(checked.proof().key(), key);
        assert_eq!(checked.to_proof_op(), ops[0]);
        assert!(pair()?.verify(&[0; 32], value.as_deref()).is_err());
        assert!(StoreProof::from_ops(ops.clone(), b"other", &key).is_err());
        assert!(StoreProof::from_ops(ops.clone(), store, b"other").is_err());
        if let Some(value) = value {
            assert!(pair()?.verify(&root, None).is_err());
            ibc_pair(&ops, &root, store, &key, &value)?;
        } else {
            assert!(pair()?.verify(&root, Some(&[])).is_err());
        }
    }
    Ok(())
}

#[test]
fn ibc_membership_uses_the_counterparty_consensus_state() -> Test {
    let cases: Vec<Value> = serde_json::from_str(include_str!("fixtures/ibc.json"))?;
    assert_eq!(cases.len(), 3);
    for case in cases {
        let root = bytes(&case["root"])?;
        let key = case["key"].as_str().ok_or("packet path")?.as_bytes();
        let value = bytes(&case["value"])?;
        let specs = [bytes(&case["specs"][0])?, bytes(&case["specs"][1])?];
        let verify =
            |proof: &[u8]| verify_ibc_membership(&specs, &root, b"ibc", key, &value, proof);
        let mut proof = bytes(&case["proof"])?;
        verify(&proof)?;
        assert!(verify(&proof[..proof.len() - 1]).is_err());
        proof.extend_from_slice(&[0x0a, 0]);
        assert!(verify(&proof).is_err());
    }
    Ok(())
}
