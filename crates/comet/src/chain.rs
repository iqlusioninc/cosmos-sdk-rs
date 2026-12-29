//! Block-by-block verification from a trusted header.

use anyhow::{Context as _, Result, anyhow, bail, ensure};
pub use ctypes::Time;
use ctypes::proto::abci::{Event, ExecTxResult};
use ctypes::{
    BLOCK_PART_SIZE_BYTES, Block, BlockId, Header, LightBlock, PartSet, SignedHeader, ValidatorSet,
};
pub use light::verifier::now;

use crate::source::{self, Reads, Source};

/// The chain identity and upper bound on trust come from the application.
/// Never derive them from the RPC server providing the headers.
#[derive(Debug, Clone, Copy)]
pub struct Network<'a> {
    /// Chain ID used for the checkpoint and commit signatures.
    pub chain_id: &'a str,
    /// Staking unbonding period, in nanoseconds.
    pub unbonding_period_ns: i64,
}

/// Light client settings.
#[derive(Debug, Clone, Copy)]
pub struct Config {
    /// How long a verified header stays trusted, in nanoseconds. Must be
    /// shorter than the network's unbonding period.
    pub trusting_period_ns: i64,
    /// How far a header may be ahead of the local clock, in nanoseconds.
    pub max_clock_drift_ns: i64,
}

/// What [`Follower::advance`] verified.
#[derive(Debug, Clone, PartialEq)]
pub struct Verified {
    /// The block's height.
    pub height: i64,
    /// Its header hash.
    pub hash: Vec<u8>,
    /// The app hash of the state after block `height - 1`.
    pub app_hash: Vec<u8>,
    /// The block.
    pub block: Block,
    /// The validators that signed the block's last commit, in its order.
    /// Replay sets proposer priorities to zero. Only voting power and
    /// signing keys are committed by the validator set hash.
    pub last_validators: ValidatorSet,
    previous_results: Vec<ExecTxResult>,
    previous_events: Vec<Event>,
}

impl Verified {
    /// Results of the preceding block. The signed header authenticates
    /// code, data, gas wanted and gas used. The events are diagnostic only.
    #[must_use]
    pub fn previous_results(&self) -> &[ExecTxResult] {
        &self.previous_results
    }

    /// `FinalizeBlock` events from the same RPC response as the preceding
    /// transaction results. No header commits to these events.
    #[must_use]
    pub fn previous_events(&self) -> &[Event] {
        &self.previous_events
    }
}

/// Follows the chain, one verified block at a time.
#[derive(Debug)]
pub struct Follower {
    config: Config,
    reads: Reads,
    trusted: SignedHeader,
    /// The validators of the trusted header.
    validators: ValidatorSet,
    /// The last consensus hash whose params were checked.
    consensus_hash: Vec<u8>,
}

fn split(block: LightBlock) -> Result<(SignedHeader, ValidatorSet)> {
    Ok((
        block.signed_header.context("no signed header")?,
        block.validator_set.context("no validator set")?,
    ))
}

fn header(signed: &SignedHeader) -> Result<&Header> {
    signed.header.as_ref().context("no header")
}

impl Follower {
    /// Start an adjacent-header follower for an explicitly chosen network.
    ///
    /// The network must use the same `CometBFT` block, part-set, result and
    /// consensus parameter encodings. Supply a trusted checkpoint for that
    /// chain and a trust period below its unbonding period. The verified
    /// header binds each subsequent step to the same chain ID.
    ///
    /// # Errors
    /// Returns an error for invalid trust settings, a failed RPC, a
    /// different checkpoint or a header and commit that fail validation.
    pub fn for_network(
        network: Network<'_>,
        source: &dyn Source,
        height: i64,
        trusted_hash: &[u8],
        config: Config,
    ) -> Result<Self> {
        Self::start(network, source, height, trusted_hash, config, Reads::Full)
    }

    /// Follow signed state transitions without requesting diagnostic data.
    ///
    /// This mode returns empty event lists and zero proposer priorities.
    /// Reuse the previous validator set only when the trusted header commits
    /// to the same keys and voting powers at the next height. Skip the
    /// previous results request only for a verified empty result root.
    /// Every height still requires a fresh signed header and matching block.
    ///
    /// # Errors
    /// Applies the same checks as [`Self::for_network`].
    pub fn for_replay(
        network: Network<'_>,
        source: &dyn Source,
        height: i64,
        trusted_hash: &[u8],
        config: Config,
    ) -> Result<Self> {
        Self::start(network, source, height, trusted_hash, config, Reads::Replay)
    }

    fn start(
        network: Network<'_>,
        source: &dyn Source,
        height: i64,
        trusted_hash: &[u8],
        config: Config,
        reads: Reads,
    ) -> Result<Self> {
        ensure!(!network.chain_id.is_empty(), "missing trusted chain ID");
        ensure!(height > 0, "trust height must be positive");
        ensure!(
            trusted_hash.len() == 32,
            "expected a 32-byte checkpoint hash"
        );
        ensure!(
            (1..network.unbonding_period_ns).contains(&config.trusting_period_ns),
            "trust period must be positive and below the unbonding period"
        );
        ensure!(config.max_clock_drift_ns >= 0, "negative clock drift");
        let block = source::load_light_block(source, height, reads, None)?;
        block
            .validate_basic(network.chain_id)
            .map_err(|e| anyhow!("trusted block {height}: {e}"))?;
        let (trusted, validators) = split(block)?;
        let hash = header(&trusted)?.hash().context("header hash")?;
        ensure!(
            hash == trusted_hash,
            "header {height} has hash {}, not the trusted {}",
            hex::encode_upper(&hash),
            hex::encode_upper(trusted_hash)
        );
        let commit = trusted.commit.as_ref().context("no commit")?;
        ctypes::verify_commit_light(
            network.chain_id,
            &validators,
            &commit.block_id,
            height,
            commit,
        )
        .map_err(|e| anyhow!("commit of trusted block {height}: {e}"))?;
        Ok(Self {
            config,
            reads,
            trusted,
            validators,
            consensus_hash: Vec::new(),
        })
    }

    /// The last verified header.
    ///
    /// # Errors
    /// Returns an error if the signed header has no header.
    pub fn trusted_header(&self) -> Result<&Header> {
        header(&self.trusted)
    }

    /// Borrow the validator set committed by the current trusted header.
    /// The last commit in its block was signed by the previous height's
    /// set. A rejected advance preserves this set alongside the header.
    /// Only the public keys and powers are committed by the set hash.
    #[must_use]
    pub fn trusted_validators(&self) -> &ValidatorSet {
        &self.validators
    }

    /// Copy the checkpoint or most recently verified signed header and set.
    /// Signatures and the validator set commitment do not authenticate
    /// proposer priorities. Replay mode sets those priorities to zero.
    #[must_use]
    pub fn trusted_block(&self) -> LightBlock {
        LightBlock {
            signed_header: Some(self.trusted.clone()),
            validator_set: Some(self.trusted_validators().clone()),
        }
    }

    /// Fetches and verifies the next block. On an error the follower stays
    /// at its last verified height.
    ///
    /// The follower checks the following conditions.
    ///
    /// 1. more than 2/3 of the validators the previous header announced
    ///    signed the header.
    /// 2. the block encodes to the part set, and has the header, that they
    ///    signed, with matching transaction, commit and evidence roots.
    /// 3. the previous block's transaction results have the root the header
    ///    commits to.
    /// 4. the consensus params match the header, when their hash changes.
    ///
    /// # Errors
    /// Returns an error on fetch or verification failure. The caller
    /// can retry with an independent provider at the same height.
    pub fn advance(&mut self, source: &dyn Source, now: Time) -> Result<Verified> {
        let height = self
            .trusted_header()?
            .height
            .checked_add(1)
            .context("height")?;
        let trusted = self.trusted_header()?;
        let unchanged =
            self.reads == Reads::Replay && trusted.validators_hash == trusted.next_validators_hash;
        let (next, validators) = split(source::load_light_block(
            source,
            height,
            self.reads,
            unchanged.then_some(&self.validators),
        )?)?;
        light::verifier::verify_adjacent(
            &self.trusted,
            &next,
            &validators,
            self.config.trusting_period_ns,
            now,
            self.config.max_clock_drift_ns,
        )
        .map_err(|e| anyhow!("header {height}: {e}"))?;
        let head = header(&next)?;
        let parent = self
            .trusted
            .commit
            .as_ref()
            .context("missing trusted commit")?;
        ensure!(
            head.last_block_id == parent.block_id,
            "block {height} does not extend the trusted block"
        );
        ensure!(head.app_hash.len() == 32, "invalid app hash at {height}");
        let signed_id = &next.commit.as_ref().context("no commit")?.block_id;

        let (block, _) = signed_block(source, height, signed_id)?;

        let (results, events) =
            if self.reads == Reads::Replay && head.last_results_hash == ctypes::results_hash(&[]) {
                (Vec::new(), Vec::new())
            } else {
                source::block_results(source, height - 1, self.reads)?
            };
        ensure!(
            ctypes::results_hash(&results) == head.last_results_hash,
            "transaction results of block {} do not match header {height}",
            height - 1
        );

        if head.consensus_hash != self.consensus_hash {
            let params = source::consensus_params(source, height)?;
            ensure!(
                params.hash() == head.consensus_hash,
                "consensus params do not match header {height}"
            );
            self.consensus_hash.clone_from(&head.consensus_hash);
        }

        let verified = Verified {
            height,
            hash: signed_id.hash.clone(),
            app_hash: head.app_hash.clone(),
            block,
            last_validators: std::mem::replace(&mut self.validators, validators),
            previous_results: results,
            previous_events: events,
        };
        self.trusted = next;
        Ok(verified)
    }
}

/// `CometBFT` v0.38 `Txs.Hash`. Each leaf commits to the hash of the entire
/// transaction on the wire. Celestia's wrapper handling belongs to its
/// separate data availability verifier.
#[must_use]
pub fn data_hash<'a>(txs: impl IntoIterator<Item = &'a [u8]>) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    let hashes: Vec<_> = txs.into_iter().map(Sha256::digest).collect();
    ctypes::merkle_proof::hash_from_byte_slices(&hashes)
}

/// Read a block and its original parts against an independently verified
/// commit ID. The caller must verify the commit signatures.
///
/// # Errors
/// Rejects failed reads, mismatched heights, block IDs or part sets, and
/// blocks that fail basic validation or have the wrong header hash.
pub fn signed_block(
    source: &dyn Source,
    height: i64,
    signed_id: &BlockId,
) -> Result<(Block, PartSet)> {
    let (reported_id, mut block) = source::block(source, height)?;
    if reported_id != *signed_id {
        bail!("server reports another ID for block {height} than its commit signs");
    }
    // Save the original parts before filling the celestia-core Data.hash
    // field. CometBFT omits that field on the wire.
    let parts = block
        .make_part_set(BLOCK_PART_SIZE_BYTES)
        .map_err(|e| anyhow!("block {height}: {e}"))?;
    ensure!(
        parts.header() == signed_id.part_set_header,
        "block {height} does not encode to the signed part set"
    );
    block.data.hash = Some(data_hash(block.data.txs.iter().map(|tx| tx.0.as_slice())));
    block
        .validate_basic()
        .map_err(|e| anyhow!("block {height}: {e}"))?;
    ensure!(
        block.hash().as_deref() == Some(signed_id.hash.as_slice()),
        "block {height} does not have the signed hash"
    );
    Ok((block, parts))
}
