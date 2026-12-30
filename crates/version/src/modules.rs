//! Module identities for the evidence, IBC, packet-forward, contract and token factory keepers.

use crate::{CelestiaSdk, SdkVersion};

/// Exact module revisions selected by a single application binary.
/// The application owns the upgrade schedule. The dependencies
/// can change independently and never select a process-wide default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModuleVersions {
    /// Cosmos SDK after Go module replacement.
    pub sdk: SdkVersion,
    /// ibc-go after Go module replacement.
    pub ibc: IbcVersion,
    /// x/evidence, either part of the legacy SDK or its own Go module.
    pub evidence: EvidenceVersion,
    /// wasmd in applications that install its contract keeper.
    pub wasmd: Option<WasmdVersion>,
    /// Packet-forward middleware, independently replaced by some applications.
    pub packet_forward: Option<PacketForwardVersion>,
    /// Token factory, embedded in Osmosis or linked as a standalone module.
    pub token_factory: Option<TokenFactoryVersion>,
}

impl ModuleVersions {
    /// Resolve each (module path, tag) pair independently. Use the effective
    /// replacements from Go. For v0.46, supply the SDK pair for evidence as
    /// well. Omit an optional pair only when its keeper is absent.
    /// Use the application module and release tag for an embedded factory.
    /// A present but unrecognized module makes the entire result unknown.
    #[must_use]
    pub fn from_modules(
        sdk: (&str, &str),
        ibc: (&str, &str),
        evidence: (&str, &str),
        wasmd: Option<(&str, &str)>,
        packet_forward: Option<(&str, &str)>,
        token_factory: Option<(&str, &str)>,
    ) -> Option<Self> {
        let sdk = SdkVersion::from_module(sdk.0, sdk.1)?;
        let evidence = EvidenceVersion::from_module(evidence.0, evidence.1)?;
        // The legacy package is compiled from the SDK itself.
        if (sdk == SdkVersion::Celestia(CelestiaSdk::V0_46))
            != (evidence == EvidenceVersion::EmbeddedV0_46)
        {
            return None;
        }
        Some(Self {
            sdk,
            evidence,
            ibc: IbcVersion::from_module(ibc.0, ibc.1)?,
            packet_forward: match packet_forward {
                Some((path, tag)) => Some(PacketForwardVersion::from_module(path, tag)?),
                None => None,
            },
            token_factory: match token_factory {
                Some((path, tag)) => Some(TokenFactoryVersion::from_module(path, tag)?),
                None => None,
            },
            wasmd: match wasmd {
                Some((path, tag)) => Some(WasmdVersion::from_module(path, tag)?),
                None => None,
            },
        })
    }
}

/// An ibc-go release. A recognized identity alone does not imply that
/// every IBC component implements that release's protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IbcVersion {
    /// Legacy Celestia release with a separate execution driver.
    CelestiaV6_3_0,
    /// Upstream v8.7.0.
    UpstreamV8_7_0,
    /// Celestia's v8.7.2 fork.
    CelestiaV8_7_2,
    /// Celestia's v8.7.3 host in the standalone packet-forward fixture.
    CelestiaV8_7_3,
    /// Celestia's v8.8.0 fork used by the recorded v12 upgrade binary.
    CelestiaV8_8_0,
    /// Upstream v8.8.0.
    UpstreamV8_8_0,
    /// Upstream v10.7.0.
    UpstreamV10_7_0,
}

impl IbcVersion {
    /// Known exact releases, without any implied ordering.
    pub const SUPPORTED: &'static [Self] = &[
        Self::CelestiaV6_3_0,
        Self::UpstreamV8_7_0,
        Self::CelestiaV8_7_2,
        Self::CelestiaV8_7_3,
        Self::CelestiaV8_8_0,
        Self::UpstreamV8_8_0,
        Self::UpstreamV10_7_0,
    ];

    /// Look up the effective module after any replacement.
    #[must_use]
    pub fn from_module(module: &str, tag: &str) -> Option<Self> {
        Self::SUPPORTED
            .iter()
            .copied()
            .find(|v| v.module() == module && v.tag() == tag)
    }

    /// Effective Go module path.
    #[must_use]
    pub const fn module(self) -> &'static str {
        match self {
            Self::CelestiaV6_3_0 => "github.com/celestiaorg/ibc-go/v6",
            Self::CelestiaV8_7_2 | Self::CelestiaV8_7_3 | Self::CelestiaV8_8_0 => {
                "github.com/celestiaorg/ibc-go/v8"
            }
            Self::UpstreamV8_7_0 | Self::UpstreamV8_8_0 => "github.com/cosmos/ibc-go/v8",
            Self::UpstreamV10_7_0 => "github.com/cosmos/ibc-go/v10",
        }
    }

    /// Exact Go module tag.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::CelestiaV6_3_0 => "v6.3.0",
            Self::UpstreamV8_7_0 => "v8.7.0",
            Self::CelestiaV8_7_2 => "v8.7.2",
            Self::CelestiaV8_7_3 => "v8.7.3",
            Self::CelestiaV8_8_0 => "v8.8.0-celestia",
            Self::UpstreamV8_8_0 => "v8.8.0",
            Self::UpstreamV10_7_0 => "v10.7.0",
        }
    }
}

/// Packet-forward middleware resolved independently of the ibc-go tag.
/// Celestia can change the replacement while keeping the same major.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PacketForwardVersion {
    /// The separate legacy driver runs v6.1.2 on ibc-go v6.
    UpstreamV6_1_2,
    /// Upstream v8.2.0.
    UpstreamV8_2_0,
    /// The v8.2.1-celestia fork.
    CelestiaV8_2_1,
    /// Upstream v10.6.0.
    UpstreamV10_6_0,
}

impl PacketForwardVersion {
    /// Exact supported path and tag pairs, without implied ordering.
    pub const SUPPORTED: &'static [Self] = &[
        Self::UpstreamV6_1_2,
        Self::UpstreamV8_2_0,
        Self::CelestiaV8_2_1,
        Self::UpstreamV10_6_0,
    ];

    /// Look up the effective module after any replacement.
    #[must_use]
    pub fn from_module(module: &str, tag: &str) -> Option<Self> {
        Self::SUPPORTED
            .iter()
            .copied()
            .find(|version| version.module() == module && version.tag() == tag)
    }

    /// Effective Go module path.
    #[must_use]
    pub const fn module(self) -> &'static str {
        match self {
            Self::UpstreamV6_1_2 => {
                "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v6"
            }
            Self::UpstreamV8_2_0 => {
                "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8"
            }
            Self::CelestiaV8_2_1 => {
                "github.com/celestiaorg/ibc-apps/middleware/packet-forward-middleware/v8"
            }
            Self::UpstreamV10_6_0 => {
                "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v10"
            }
        }
    }

    /// Exact Go release tag.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::UpstreamV6_1_2 => "v6.1.2",
            Self::UpstreamV8_2_0 => "v8.2.0",
            Self::CelestiaV8_2_1 => "v8.2.1-celestia",
            Self::UpstreamV10_6_0 => "v10.6.0",
        }
    }
}

/// Token factory keepers. Osmosis ships this keeper in the application
/// module. Gaia imports a standalone module at its own release cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenFactoryVersion {
    /// Standalone token factory with application-selected capabilities.
    CosmosV0_53_5,
    /// Osmosis v33, including the text account lookup before a burn.
    OsmosisV33_0_0,
}

impl TokenFactoryVersion {
    /// Exact releases with keeper comparisons.
    pub const SUPPORTED: &'static [Self] = &[Self::CosmosV0_53_5, Self::OsmosisV33_0_0];

    /// Resolve the effective Go module after replacement.
    #[must_use]
    pub fn from_module(module: &str, tag: &str) -> Option<Self> {
        Self::SUPPORTED
            .iter()
            .copied()
            .find(|v| v.module() == module && v.tag() == tag)
    }

    /// Module that supplies the keeper.
    #[must_use]
    pub const fn module(self) -> &'static str {
        match self {
            Self::CosmosV0_53_5 => "github.com/cosmos/tokenfactory",
            Self::OsmosisV33_0_0 => "github.com/osmosis-labs/osmosis/v33",
        }
    }

    /// Exact release tag.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::CosmosV0_53_5 => "v0.53.5",
            Self::OsmosisV33_0_0 => "v33.0.0",
        }
    }
}

/// Versions of wasmd whose host behavior is covered by the Go fixtures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WasmdVersion {
    /// Charge both address conversions even if decoding fails.
    V0_54_12,
    /// Charge just canonicalization when decoding fails.
    V0_60_11,
}

impl WasmdVersion {
    /// Known exact releases, without any implied ordering.
    pub const SUPPORTED: &'static [Self] = &[Self::V0_54_12, Self::V0_60_11];

    /// Look up the effective module after any replacement.
    #[must_use]
    pub fn from_module(module: &str, tag: &str) -> Option<Self> {
        Self::SUPPORTED
            .iter()
            .copied()
            .find(|v| v.module() == module && v.tag() == tag)
    }

    /// Effective Go module path.
    #[must_use]
    pub const fn module(self) -> &'static str {
        "github.com/CosmWasm/wasmd"
    }

    /// Exact Go module tag.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::V0_54_12 => "v0.54.12",
            Self::V0_60_11 => "v0.60.11",
        }
    }
}

/// The Go module that provides x/evidence to the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EvidenceVersion {
    /// The legacy Celestia v0.46 SDK contains the evidence keeper.
    EmbeddedV0_46,
    /// Upstream v0.1.1, used by Osmosis and earlier Celestia binaries.
    UpstreamV0_1_1,
    /// Celestia's v0.1.2-celestia replacement.
    CelestiaV0_1_2,
    /// Upstream v0.2.0, used by Gaia.
    UpstreamV0_2_0,
}

impl EvidenceVersion {
    /// Known exact releases, without any implied ordering.
    pub const SUPPORTED: &'static [Self] = &[
        Self::EmbeddedV0_46,
        Self::UpstreamV0_1_1,
        Self::CelestiaV0_1_2,
        Self::UpstreamV0_2_0,
    ];

    /// Look up the owner of the package after any Go module replacement.
    #[must_use]
    pub fn from_module(module: &str, tag: &str) -> Option<Self> {
        Self::SUPPORTED
            .iter()
            .copied()
            .find(|v| v.module() == module && v.tag() == tag)
    }

    /// Effective Go module path.
    #[must_use]
    pub const fn module(self) -> &'static str {
        match self {
            Self::EmbeddedV0_46 => SdkVersion::Celestia(CelestiaSdk::V0_46).module(),
            Self::UpstreamV0_1_1 | Self::UpstreamV0_2_0 => "cosmossdk.io/x/evidence",
            Self::CelestiaV0_1_2 => "github.com/celestiaorg/cosmos-sdk/x/evidence",
        }
    }

    /// Exact Go module tag.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::EmbeddedV0_46 => CelestiaSdk::V0_46.tag(),
            Self::UpstreamV0_1_1 => "v0.1.1",
            Self::CelestiaV0_1_2 => "v0.1.2-celestia",
            Self::UpstreamV0_2_0 => "v0.2.0",
        }
    }
}
