//! Module identities for IBC and contract keepers.

use crate::SdkVersion;

/// Exact module revisions selected by a single application binary.
/// The application owns the upgrade schedule. The three dependencies
/// can change independently and never select a process-wide default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ModuleVersions {
    /// Cosmos SDK after Go module replacement.
    pub sdk: SdkVersion,
    /// ibc-go after Go module replacement.
    pub ibc: IbcVersion,
    /// wasmd in applications that install its contract keeper.
    pub wasmd: Option<WasmdVersion>,
}

impl ModuleVersions {
    /// Resolve each (module path, tag) pair independently. Use the effective
    /// replacements from Go. Only omit wasmd when the keeper is absent.
    /// A present but unrecognized module makes the entire result unknown.
    #[must_use]
    pub fn from_modules(
        sdk: (&str, &str),
        ibc: (&str, &str),
        wasmd: Option<(&str, &str)>,
    ) -> Option<Self> {
        Some(Self {
            sdk: SdkVersion::from_module(sdk.0, sdk.1)?,
            ibc: IbcVersion::from_module(ibc.0, ibc.1)?,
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
            Self::CelestiaV8_7_2 => "github.com/celestiaorg/ibc-go/v8",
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
            Self::UpstreamV8_8_0 => "v8.8.0",
            Self::UpstreamV10_7_0 => "v10.7.0",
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
