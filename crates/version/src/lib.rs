//! Exact Cosmos SDK module identities, independent of consensus app versions.
//!
//! Each application owns the mapping from a block to its executing binary.
//! Resolve the replacement in that binary's Go module file before choosing
//! a version. A fork's tag alone is not a cross-fork ordering.
#![no_std]

mod modules;
pub use modules::{
    EvidenceVersion, IbcVersion, ModuleVersions, PacketForwardVersion, TokenFactoryVersion,
    WasmdVersion,
};

/// SDK versions used by the Celestia release table. These names preserve
/// the existing Rust API. Ordering is meaningful within this fork only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CelestiaSdk {
    /// v1.31.2-sdk-v0.46.16
    V0_46,
    /// v1.29.4-sdk-v0.50.14
    V0_50Celestia1_29,
    /// v1.31.0-sdk-v0.50.14
    V0_50Celestia1_31,
    /// v0.51.8
    V0_51_8,
    /// v0.52.1
    V0_52_1,
    /// v0.52.6
    V0_52_6,
    /// v0.52.8
    V0_52_8,
    /// v0.52.12
    V0_52_12,
    /// v0.53.11, selected by the Celestia v12 upgrade recording.
    V0_53_11,
}

impl CelestiaSdk {
    /// Exact Go replacement tag.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::V0_46 => "v1.31.2-sdk-v0.46.16",
            Self::V0_50Celestia1_29 => "v1.29.4-sdk-v0.50.14",
            Self::V0_50Celestia1_31 => "v1.31.0-sdk-v0.50.14",
            Self::V0_51_8 => "v0.51.8",
            Self::V0_52_1 => "v0.52.1",
            Self::V0_52_6 => "v0.52.6",
            Self::V0_52_8 => "v0.52.8",
            Self::V0_52_12 => "v0.52.12",
            Self::V0_53_11 => "v0.53.11",
        }
    }
}

/// One supported module and revision. Values can coexist in a single process.
/// Applications select a value explicitly and pass it to shared components.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SdkVersion {
    /// github.com/celestiaorg/cosmos-sdk
    Celestia(CelestiaSdk),
    /// github.com/osmosis-labs/cosmos-sdk v0.50.14-v30-osmo
    OsmosisV0_50_14V30,
    /// github.com/cosmos/cosmos-sdk v0.53.9
    UpstreamV0_53_9,
}

/// Generation of the bank and parameter stores. SDK fork version numbers
/// can change without changing this layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreLayout {
    /// SDK v0.46, legacy parameter subspaces and conditional bank indices.
    Legacy,
    /// SDK collections with reverse indices.
    Collections,
}

impl SdkVersion {
    /// All supported module replacements. The order has no compatibility meaning.
    pub const SUPPORTED: &'static [Self] = &[
        Self::Celestia(CelestiaSdk::V0_46),
        Self::Celestia(CelestiaSdk::V0_50Celestia1_29),
        Self::Celestia(CelestiaSdk::V0_50Celestia1_31),
        Self::Celestia(CelestiaSdk::V0_51_8),
        Self::Celestia(CelestiaSdk::V0_52_1),
        Self::Celestia(CelestiaSdk::V0_52_6),
        Self::Celestia(CelestiaSdk::V0_52_8),
        Self::Celestia(CelestiaSdk::V0_52_12),
        Self::Celestia(CelestiaSdk::V0_53_11),
        Self::OsmosisV0_50_14V30,
        Self::UpstreamV0_53_9,
    ];

    /// Resolve the effective dependency selected by Go.
    ///
    /// Pass the replacement path and version if `go list -m -json` reports
    /// a replacement. A local checkout or unknown revision returns `None`.
    /// The caller still selects the executing release for a given height.
    #[must_use]
    pub fn from_module(module: &str, tag: &str) -> Option<Self> {
        Self::SUPPORTED
            .iter()
            .copied()
            .find(|sdk| sdk.module() == module && sdk.tag() == tag)
    }

    /// Effective Go module path after replacement.
    #[must_use]
    pub const fn module(self) -> &'static str {
        match self {
            Self::Celestia(_) => "github.com/celestiaorg/cosmos-sdk",
            Self::OsmosisV0_50_14V30 => "github.com/osmosis-labs/cosmos-sdk",
            Self::UpstreamV0_53_9 => "github.com/cosmos/cosmos-sdk",
        }
    }

    /// Exact Go module release.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::Celestia(sdk) => sdk.tag(),
            Self::OsmosisV0_50_14V30 => "v0.50.14-v30-osmo",
            Self::UpstreamV0_53_9 => "v0.53.9",
        }
    }

    /// Additional validator commission ceiling in percent, imposed by
    /// the fork's create and edit message handlers. The validator's own
    /// maximum still applies when this returns `None`.
    #[must_use]
    pub const fn max_commission_rate_pct(self) -> Option<u32> {
        use CelestiaSdk::{
            V0_46, V0_50Celestia1_29, V0_50Celestia1_31, V0_51_8, V0_52_1, V0_52_6, V0_52_8,
            V0_52_12, V0_53_11,
        };
        match self {
            Self::Celestia(V0_46) | Self::OsmosisV0_50_14V30 | Self::UpstreamV0_53_9 => None,
            Self::Celestia(V0_50Celestia1_29 | V0_50Celestia1_31 | V0_51_8) => Some(25),
            Self::Celestia(V0_52_1 | V0_52_6 | V0_52_8 | V0_52_12 | V0_53_11) => Some(60),
        }
    }

    /// Select the storage rules separately from chain-specific store lists.
    #[must_use]
    pub const fn store_layout(self) -> StoreLayout {
        match self {
            Self::Celestia(CelestiaSdk::V0_46) => StoreLayout::Legacy,
            Self::Celestia(_) | Self::OsmosisV0_50_14V30 | Self::UpstreamV0_53_9 => {
                StoreLayout::Collections
            }
        }
    }

    /// Whether a missing collections account number triggers a read of
    /// the v0.46 protobuf key. Osmosis uses the collections default instead.
    #[must_use]
    pub const fn has_account_number_fallback(self) -> bool {
        match self {
            Self::Celestia(CelestiaSdk::V0_46) | Self::OsmosisV0_50_14V30 => false,
            Self::Celestia(_) | Self::UpstreamV0_53_9 => true,
        }
    }

    /// Whether proposals have dedicated title and summary fields. The
    /// corresponding metadata schema changed authors to a list in v0.50.
    #[must_use]
    pub const fn has_proposal_text(self) -> bool {
        match self {
            Self::Celestia(CelestiaSdk::V0_46) => false,
            Self::Celestia(_) | Self::OsmosisV0_50_14V30 | Self::UpstreamV0_53_9 => true,
        }
    }

    /// Whether x/gov registers `MsgCancelProposal` for the original proposer.
    #[must_use]
    pub const fn has_proposal_cancellation(self) -> bool {
        match self {
            Self::Celestia(CelestiaSdk::V0_46) => false,
            Self::Celestia(_) | Self::OsmosisV0_50_14V30 | Self::UpstreamV0_53_9 => true,
        }
    }

    /// Whether governance limits denominations and enforces both deposit
    /// ratios. The v0.46 keeper uses only the total to activate voting.
    #[must_use]
    pub const fn restricts_proposal_deposits(self) -> bool {
        match self {
            Self::Celestia(CelestiaSdk::V0_46) => false,
            Self::Celestia(_) | Self::OsmosisV0_50_14V30 | Self::UpstreamV0_53_9 => true,
        }
    }

    /// Whether the registered direct-auxiliary handler signs the tip.
    /// The original x/auth handler includes it. The x/tx handler drops it.
    #[must_use]
    pub const fn signs_aux_tip(self) -> bool {
        match self {
            Self::Celestia(CelestiaSdk::V0_46) => true,
            Self::Celestia(_) | Self::OsmosisV0_50_14V30 | Self::UpstreamV0_53_9 => false,
        }
    }

    /// Snapshot format emitted by this SDK release. The application still
    /// decides which historical formats its state-sync transport can read.
    #[must_use]
    pub const fn snapshot_format(self) -> u32 {
        match self {
            Self::Celestia(CelestiaSdk::V0_46) => 2,
            Self::Celestia(_) | Self::OsmosisV0_50_14V30 | Self::UpstreamV0_53_9 => 3,
        }
    }

    /// Whether commit info includes mounted memory stores with an empty hash.
    #[must_use]
    pub const fn commits_memory_stores(self) -> bool {
        matches!(self, Self::Celestia(CelestiaSdk::V0_46))
    }

    /// Whether bank genesis accepts the exact metadata emitted for an
    /// IBC voucher, even when ordinary bank metadata validation rejects it.
    #[must_use]
    pub const fn accepts_ibc_transfer_metadata_in_genesis(self) -> bool {
        matches!(self, Self::Celestia(CelestiaSdk::V0_53_11))
    }
}

impl From<CelestiaSdk> for SdkVersion {
    fn from(value: CelestiaSdk) -> Self {
        Self::Celestia(value)
    }
}

impl core::fmt::Display for SdkVersion {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}@{}", self.module(), self.tag())
    }
}
