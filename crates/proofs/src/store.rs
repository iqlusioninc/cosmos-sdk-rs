//! Two-operation SDK proofs for point reads and standard IBC paths.

use prost::Message;

use crate::{
    CommitmentOp, CommitmentProof, CommitmentProofKind, Error, Hash, ProofOp, ProofSpec, Result,
};

/// A decoded pair of IAVL and multistore operations. Construction checks
/// their envelope. Only verification against a trusted app hash proves a read.
pub struct StoreProof {
    leaf: CommitmentOp,
    store: CommitmentOp,
}

impl StoreProof {
    /// Require IAVL first and the multistore second, with the requested
    /// operation keys. The application checks RPC height and response key.
    ///
    /// # Errors
    /// Returns an error for malformed operations or a different path.
    pub fn from_ops(ops: [ProofOp; 2], store: &[u8], key: &[u8]) -> Result<Self> {
        let [leaf, outer] = ops;
        if leaf.field_type != crate::PROOF_OP_IAVL_COMMITMENT {
            return Err(Error::InvalidProof("expected IAVL proof"));
        }
        if outer.field_type != crate::PROOF_OP_SIMPLE_MERKLE_COMMITMENT {
            return Err(Error::InvalidProof("expected multistore proof"));
        }
        if leaf.key != key {
            return Err(Error::InvalidProof("proof is for another key"));
        }
        if outer.key != store {
            return Err(Error::InvalidProof("proof is for another store"));
        }
        Ok(Self {
            leaf: CommitmentOp::from_proof_op(leaf)?,
            store: CommitmentOp::from_proof_op(outer)?,
        })
    }

    /// Verify just the store root, including for a store with no IAVL entries.
    /// This cannot authenticate any particular leaf.
    ///
    /// # Errors
    /// Returns an error when the store is missing or its root is unauthenticated.
    pub fn store_root(&self, app_hash: &[u8]) -> Result<Hash> {
        let hash: Hash = self
            .store
            .proof()
            .value()
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or(Error::InvalidProof("no store root in proof"))?;
        let computed = self
            .store
            .proof()
            .run(ProofSpec::Tendermint, self.store.key(), &[&hash])?;
        if computed != app_hash {
            return Err(Error::InvalidProof("store is not under the app hash"));
        }
        Ok(hash)
    }

    /// Authenticate a point read and return the checked IAVL operation.
    /// This lets ordered readers inspect the same neighbors that were proved.
    /// `None` requires absence. `Some` requires membership, even for empty bytes.
    ///
    /// # Errors
    /// Returns an error if the proof kind, key, value or either root disagrees.
    pub fn verify(self, app_hash: &[u8], value: Option<&[u8]>) -> Result<CommitmentOp> {
        let root = self.store_root(app_hash)?;
        let proof = self.leaf.proof();
        let key = self.leaf.key();
        if proof.key() != key {
            return Err(Error::InvalidProof("wrong IAVL proof key"));
        }
        match (value, proof.kind()) {
            (Some(value), CommitmentProofKind::Existence) => {
                proof.verify_membership(ProofSpec::Iavl, root, key, value)?;
            }
            (None, CommitmentProofKind::NonExistence) => {
                proof.verify_non_membership(ProofSpec::Iavl, root, key)?;
            }
            _ => return Err(Error::InvalidProof("wrong IAVL proof kind")),
        }
        Ok(self.leaf)
    }
}

// ibc.core.commitment.v1.MerkleProof uses repeated field 1. Read the
// two expected length-delimited fields directly. Never allocate a Vec
// with the number of entries supplied by a message.
fn next_proof<'a>(remaining: &mut &'a [u8]) -> Result<&'a [u8]> {
    let mut data = remaining
        .strip_prefix(&[0x0a])
        .ok_or(Error::MalformedProto("expected IBC commitment proof"))?;
    let len = prost::decode_length_delimiter(&mut data)
        .map_err(|_| Error::MalformedProto("invalid IBC commitment proof length"))?;
    let (op, rest) = data
        .split_at_checked(len)
        .ok_or(Error::MalformedProto("truncated IBC commitment proof"))?;
    *remaining = rest;
    Ok(op)
}

/// Verify an IBC membership proof for the standard SDK pair of proof specs.
///
/// Pass the two canonical serialized `ProofSpec` fields from the on-chain client, the
/// root from the consensus state at the proof height, the connection's store
/// prefix, and the packet path and commitment calculated by the application.
/// Client status, proof height, delay and channel checks belong to the caller.
///
/// # Errors
/// Fails closed on alternate specs, malformed paths and unauthenticated values.
pub fn verify_ibc_membership(
    specs: &[Vec<u8>],
    app_hash: &[u8],
    prefix: &[u8],
    key: &[u8],
    value: &[u8],
    proof: &[u8],
) -> Result<()> {
    let [inner, outer] = specs else {
        return Err(Error::InvalidProof("expected two SDK proof specs"));
    };
    for (bytes, expected) in [
        (inner, ics23::iavl_spec()),
        (outer, ics23::tendermint_spec()),
    ] {
        if *bytes != expected.encode_to_vec() {
            return Err(Error::InvalidProof("unsupported IBC proof spec"));
        }
    }
    if prefix.is_empty() || key.is_empty() || value.is_empty() {
        return Err(Error::InvalidProof("empty IBC path or value"));
    }
    let mut remaining = proof;
    let leaf = next_proof(&mut remaining)?;
    let store = next_proof(&mut remaining)?;
    if !remaining.is_empty() {
        return Err(Error::InvalidProof("expected two IBC commitment proofs"));
    }
    StoreProof {
        leaf: CommitmentOp::new_iavl(
            key.to_vec(),
            CommitmentProof::from_proto_bytes(leaf.to_vec())?,
        ),
        store: CommitmentOp::new_simple_merkle(
            prefix.to_vec(),
            CommitmentProof::from_proto_bytes(store.to_vec())?,
        ),
    }
    .verify(app_hash, Some(value))?;
    Ok(())
}
