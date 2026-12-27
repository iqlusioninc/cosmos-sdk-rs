//! Cosmos SDK ICS-23 proof operation primitives.
//!
//! The RPC and IBC entry points check the SDK's IAVL and multistore
//! paths against a root the caller has obtained from a trusted header.
//! An individual operation only computes a candidate root.
//!
//! See [`StoreProof`] and [`verify_ibc_membership`].

mod store;
pub use store::{StoreProof, verify_ibc_membership};

pub mod commit;
pub mod error;

use prost::Message;

pub use error::{Error, Result};
/// A 32-byte store or application root.
pub type Hash = [u8; 32];

use ics23::commitment_proof::Proof as RawCommitmentProof;
use ics23::{
    BatchEntry, BatchProof, CommitmentProof as RawProof, ExistenceProof, HostFunctionsManager,
    NonExistenceProof,
};

/// Cosmos SDK IAVL commitment proof operation type.
pub const PROOF_OP_IAVL_COMMITMENT: &str = "ics23:iavl";
/// Cosmos SDK simple Merkle commitment proof operation type.
pub const PROOF_OP_SIMPLE_MERKLE_COMMITMENT: &str = "ics23:simple";
/// Cosmos SDK sparse Merkle tree commitment proof operation type.
pub const PROOF_OP_SMT_COMMITMENT: &str = "ics23:smt";

/// `CometBFT` `tendermint.crypto.ProofOp` protobuf-compatible shape.
#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProofOp {
    /// Operation type. This corresponds to the protobuf field named `type`.
    #[prost(string, tag = "1")]
    pub field_type: String,
    /// Operation key.
    #[prost(bytes = "vec", tag = "2")]
    pub key: Vec<u8>,
    /// Operation payload.
    #[prost(bytes = "vec", tag = "3")]
    pub data: Vec<u8>,
}

/// `CometBFT` `tendermint.crypto.ProofOps` protobuf-compatible shape.
#[derive(Clone, PartialEq, Eq, prost::Message)]
pub struct ProofOps {
    /// Proof operations in execution order.
    #[prost(message, repeated, tag = "1")]
    pub ops: Vec<ProofOp>,
}

/// Opaque ICS-23 commitment proof wrapper.
#[derive(Clone)]
pub struct CommitmentProof {
    raw: RawProof,
    bytes: Vec<u8>,
}

impl CommitmentProof {
    /// Decode ICS-23 `CommitmentProof` protobuf bytes.
    ///
    /// # Errors
    /// Returns an error for malformed bytes or a missing proof variant.
    pub fn from_proto_bytes(bytes: Vec<u8>) -> Result<Self> {
        let raw = RawProof::decode(bytes.as_slice())
            .map_err(|_| Error::MalformedProto("commitment proof decode failed"))?;
        if raw.proof.is_none() {
            return Err(Error::MalformedProto("missing commitment proof variant"));
        }
        Ok(Self { raw, bytes })
    }

    /// Return the original protobuf bytes for this proof.
    #[must_use]
    pub fn as_proto_bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Return the high-level proof kind.
    #[must_use]
    pub fn kind(&self) -> CommitmentProofKind {
        self.shape().0
    }

    /// Return the key this proof speaks about, when the proof kind has one.
    #[must_use]
    pub fn key(&self) -> &[u8] {
        self.shape().1
    }

    /// Return the proven value for membership proofs.
    #[must_use]
    pub fn value(&self) -> Option<&[u8]> {
        self.shape().2
    }

    fn shape(&self) -> (CommitmentProofKind, &[u8], Option<&[u8]>) {
        match self.raw.proof.as_ref() {
            Some(RawCommitmentProof::Exist(e)) => {
                (CommitmentProofKind::Existence, &e.key, Some(&e.value))
            }
            Some(RawCommitmentProof::Nonexist(n)) => {
                (CommitmentProofKind::NonExistence, &n.key, None)
            }
            Some(RawCommitmentProof::Batch(_)) => (CommitmentProofKind::Batch, &[], None),
            Some(RawCommitmentProof::Compressed(_)) => (CommitmentProofKind::Compressed, &[], None),
            None => unreachable!("decoder requires a proof variant"),
        }
    }

    /// Calculate the root represented by this proof.
    ///
    /// # Errors
    /// Returns an error when the proof has no single 32-byte root.
    pub fn calculate_root(&self, _spec: ProofSpec) -> Result<Hash> {
        calculate_raw_root(&self.raw)
    }

    /// Verify membership against an expected root, key, and value.
    ///
    /// # Errors
    /// Returns an error if the proof does not establish the supplied value.
    pub fn verify_membership(
        &self,
        spec: ProofSpec,
        root: Hash,
        key: &[u8],
        value: &[u8],
    ) -> Result<()> {
        let root = root.to_vec();
        if ics23::verify_membership::<HostFunctionsManager>(
            &self.raw,
            &spec.raw(),
            &root,
            key,
            value,
        ) {
            Ok(())
        } else {
            Err(Error::InvalidProof("membership verification failed"))
        }
    }

    /// Verify non-membership against an expected root and key.
    ///
    /// # Errors
    /// Returns an error if the proof does not establish absence.
    pub fn verify_non_membership(&self, spec: ProofSpec, root: Hash, key: &[u8]) -> Result<()> {
        let root = root.to_vec();
        if ics23::verify_non_membership::<HostFunctionsManager>(&self.raw, &spec.raw(), &root, key)
        {
            Ok(())
        } else {
            Err(Error::InvalidProof("non-membership verification failed"))
        }
    }
}

/// High-level ICS-23 commitment proof variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitmentProofKind {
    /// Existence proof.
    Existence,
    /// Non-existence proof.
    NonExistence,
    /// Batch proof.
    Batch,
    /// Compressed batch proof.
    Compressed,
}

/// Supported ICS-23 proof specs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofSpec {
    /// Cosmos IAVL proof spec.
    Iavl,
    /// `CometBFT` simple Merkle proof spec.
    Tendermint,
    /// Sparse Merkle tree proof spec.
    Smt,
}

impl ProofSpec {
    fn raw(self) -> ics23::ProofSpec {
        match self {
            Self::Iavl => ics23::iavl_spec(),
            Self::Tendermint => ics23::tendermint_spec(),
            Self::Smt => ics23::smt_spec(),
        }
    }
}

/// Opaque Cosmos SDK commitment proof operation.
#[derive(Clone)]
pub struct CommitmentOp {
    spec: ProofSpec,
    key: Vec<u8>,
    proof: CommitmentProof,
}

impl CommitmentOp {
    /// Create an IAVL commitment operation.
    #[must_use]
    pub fn new_iavl(key: Vec<u8>, proof: CommitmentProof) -> Self {
        Self {
            spec: ProofSpec::Iavl,
            key,
            proof,
        }
    }

    /// Create a simple Merkle commitment operation.
    #[must_use]
    pub fn new_simple_merkle(key: Vec<u8>, proof: CommitmentProof) -> Self {
        Self {
            spec: ProofSpec::Tendermint,
            key,
            proof,
        }
    }

    /// Create an SMT commitment operation.
    #[must_use]
    pub fn new_smt(key: Vec<u8>, proof: CommitmentProof) -> Self {
        Self {
            spec: ProofSpec::Smt,
            key,
            proof,
        }
    }

    /// Decode a commitment operation from a `CometBFT` proof op.
    ///
    /// # Errors
    /// Returns an error for an unknown type, empty key or malformed proof.
    pub fn from_proof_op(op: ProofOp) -> Result<Self> {
        let spec = proof_op_spec(&op.field_type)?;
        if op.key.is_empty() {
            return Err(Error::EmptyKey);
        }
        let proof = CommitmentProof::from_proto_bytes(op.data)?;
        Ok(Self {
            spec,
            key: op.key,
            proof,
        })
    }

    /// Return the SDK proof operation type.
    #[must_use]
    pub fn field_type(&self) -> &'static str {
        proof_op_type(self.spec)
    }

    /// Return the ICS-23 proof spec for this operation type.
    #[must_use]
    pub fn spec(&self) -> ProofSpec {
        self.spec
    }

    /// Return operation key bytes.
    #[must_use]
    pub fn key(&self) -> &[u8] {
        &self.key
    }

    /// Return the wrapped commitment proof.
    #[must_use]
    pub fn proof(&self) -> &CommitmentProof {
        &self.proof
    }

    /// Encode this operation as a `CometBFT` proof op.
    #[must_use]
    pub fn to_proof_op(&self) -> ProofOp {
        ProofOp {
            field_type: self.field_type().to_owned(),
            key: self.key.clone(),
            data: self.proof.as_proto_bytes().to_vec(),
        }
    }

    /// Run the operation and return the calculated root.
    ///
    /// # Errors
    /// Returns an error if the proof does not match the operation arguments.
    pub fn run(&self, args: &[&[u8]]) -> Result<Vec<Hash>> {
        Ok(vec![self.proof.run(self.spec, &self.key, args)?])
    }
}

impl CommitmentProof {
    /// Check the point operation against its computed root. The caller
    /// still needs to authenticate this root against a trusted commitment.
    ///
    /// # Errors
    /// Returns an error for an empty key, wrong arguments or invalid proof.
    pub fn run(&self, spec: ProofSpec, key: &[u8], args: &[&[u8]]) -> Result<Hash> {
        if key.is_empty() {
            return Err(Error::EmptyKey);
        }
        let root = self.calculate_root(spec)?;
        match args {
            [] => self.verify_non_membership(spec, root, key)?,
            [value] => self.verify_membership(spec, root, key, value)?,
            _ => return Err(Error::InvalidProof("invalid commitment op argument count")),
        }
        Ok(root)
    }
}

/// Look up the specification for a wire operation.
///
/// # Errors
/// Returns an error for an unknown operation.
pub fn proof_op_spec(field_type: &str) -> Result<ProofSpec> {
    match field_type {
        PROOF_OP_IAVL_COMMITMENT => Ok(ProofSpec::Iavl),
        PROOF_OP_SIMPLE_MERKLE_COMMITMENT => Ok(ProofSpec::Tendermint),
        PROOF_OP_SMT_COMMITMENT => Ok(ProofSpec::Smt),
        other => Err(Error::InvalidProofOpType(other.to_owned())),
    }
}

/// Look up the wire name for a proof specification.
#[must_use]
pub fn proof_op_type(spec: ProofSpec) -> &'static str {
    match spec {
        ProofSpec::Iavl => PROOF_OP_IAVL_COMMITMENT,
        ProofSpec::Tendermint => PROOF_OP_SIMPLE_MERKLE_COMMITMENT,
        ProofSpec::Smt => PROOF_OP_SMT_COMMITMENT,
    }
}

fn calculate_raw_root(raw: &RawProof) -> Result<Hash> {
    match raw.proof.as_ref() {
        Some(RawCommitmentProof::Exist(existence)) => calculate_existence_root(existence),
        Some(RawCommitmentProof::Nonexist(nonexistence)) => {
            calculate_nonexistence_root(nonexistence)
        }
        Some(RawCommitmentProof::Batch(batch)) => calculate_batch_root(batch),
        Some(RawCommitmentProof::Compressed(_)) => {
            let decompressed = ics23::decompress(raw)
                .map_err(|_| Error::InvalidProof("compressed proof decompression failed"))?;
            calculate_raw_root(&decompressed)
        }
        None => Err(Error::MalformedProto("missing commitment proof variant")),
    }
}

fn calculate_batch_root(batch: &BatchProof) -> Result<Hash> {
    let mut root = None;
    for entry in &batch.entries {
        let next = calculate_batch_entry_root(entry)?;
        if root.is_some_and(|existing| existing != next) {
            return Err(Error::InvalidProof("batch proof roots mismatch"));
        }
        root = Some(next);
    }
    root.ok_or(Error::InvalidProof("empty batch proof"))
}

fn calculate_batch_entry_root(entry: &BatchEntry) -> Result<Hash> {
    match entry.proof.as_ref() {
        Some(ics23::batch_entry::Proof::Exist(existence)) => calculate_existence_root(existence),
        Some(ics23::batch_entry::Proof::Nonexist(nonexistence)) => {
            calculate_nonexistence_root(nonexistence)
        }
        None => Err(Error::InvalidProof("empty batch proof entry")),
    }
}

fn calculate_nonexistence_root(nonexistence: &NonExistenceProof) -> Result<Hash> {
    let mut root = None;
    for existence in [&nonexistence.left, &nonexistence.right]
        .into_iter()
        .flatten()
    {
        let next = calculate_existence_root(existence)?;
        if root.is_some_and(|existing| existing != next) {
            return Err(Error::InvalidProof("non-existence neighbor roots mismatch"));
        }
        root = Some(next);
    }
    root.ok_or(Error::InvalidProof("missing non-existence neighbors"))
}

fn calculate_existence_root(existence: &ExistenceProof) -> Result<Hash> {
    let root = ics23::calculate_existence_root::<HostFunctionsManager>(existence)
        .map_err(|_| Error::InvalidProof("existence root calculation failed"))?;
    root.try_into()
        .map_err(|_| Error::InvalidProof("calculated root must be 32 bytes"))
}
