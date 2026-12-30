//! Classic IBC commitment arguments after decoding the concrete Merkle path.
//! These checks alone do not authenticate any key, root or value.

use crate::IbcGo;
use core::fmt;

/// Sizes of the decoded proof, proof specifications and commitment path.
/// A missing specification is possible with pointer-based Go types.
/// Applications with a dense vector of specifications use [`None`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProofArguments {
    /// Number of commitment proofs.
    pub proofs: usize,
    /// Number of specification slots in the client state.
    pub specs: usize,
    /// Index of the first nil specification, if any.
    pub missing_spec: Option<usize>,
    /// Number of elements in the Merkle path.
    pub path: usize,
}

/// Validation errors before evaluating any proof operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProofError {
    /// An empty proof list decoded from protobuf.
    EmptyProof(IbcGo),
    /// No trusted root bytes were supplied.
    EmptyRoot,
    /// The proof count differs from the specification count.
    SpecCount {
        /// Number of specifications.
        specs: usize,
        /// Number of proofs.
        proofs: usize,
    },
    /// One of the specification pointers is nil.
    MissingSpec(usize),
    /// The path does not have one key per proof.
    PathLength {
        /// Number of path elements.
        path: usize,
        /// Number of proofs.
        proofs: usize,
    },
    /// Membership requires a nonempty value.
    EmptyValue,
}

impl ProofArguments {
    /// Validate decoded arguments in the selected host's keeper order.
    /// Pass [`None`] for non-membership, or [`Some`] with the expected value
    /// for membership. Always verify the proof itself after this succeeds.
    ///
    /// # Errors
    /// Returns the first host error. Version 8 checks nil specifications
    /// before path length. Version 10 checks the path first.
    pub fn validate(
        self,
        host: IbcGo,
        root: &[u8],
        value: Option<&[u8]>,
    ) -> Result<(), ProofError> {
        let Self {
            proofs,
            specs,
            missing_spec,
            path,
        } = self;
        if proofs == 0 {
            return Err(ProofError::EmptyProof(host));
        }
        if root.is_empty() {
            return Err(ProofError::EmptyRoot);
        }
        if specs != proofs {
            return Err(ProofError::SpecCount { specs, proofs });
        }
        if let (IbcGo::V8, Some(i)) = (host, missing_spec) {
            return Err(ProofError::MissingSpec(i));
        }
        if path != specs {
            return Err(ProofError::PathLength { path, proofs });
        }
        if let Some(i) = missing_spec {
            return Err(ProofError::MissingSpec(i));
        }
        if value.is_some_and(<[u8]>::is_empty) {
            return Err(ProofError::EmptyValue);
        }
        Ok(())
    }
}

impl ProofError {
    /// Registered ABCI code in the commitment module.
    #[must_use]
    pub const fn code(self) -> u32 {
        match self {
            Self::EmptyProof(_) | Self::EmptyRoot | Self::SpecCount { .. } => 4,
            Self::MissingSpec(_) | Self::PathLength { .. } | Self::EmptyValue => 2,
        }
    }
}

impl fmt::Display for ProofError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProof(IbcGo::V8) => f.write_str("proof cannot be empty"),
            Self::EmptyProof(IbcGo::V10) => f.write_str("proof must not be empty"),
            Self::EmptyRoot => f.write_str("root cannot be empty"),
            Self::SpecCount { specs, proofs } => write!(
                f,
                "length of specs: {specs} not equal to length of proof: {proofs}"
            ),
            Self::MissingSpec(index) => write!(f, "spec at position {index} is nil"),
            Self::PathLength { path, proofs } => {
                write!(f, "path length {path} not same as proof {proofs}")
            }
            Self::EmptyValue => f.write_str("empty value in membership proof"),
        }
    }
}

impl core::error::Error for ProofError {}
