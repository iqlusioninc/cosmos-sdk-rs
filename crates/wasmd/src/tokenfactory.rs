//! Contract messages and queries for the standalone and Osmosis token factory plugins.
//!
//! Each plugin first unmarshals its whole Go struct. An error in a field
//! that loses the dispatch precedence check can still reject the message.
//! Keep the contract sender, keeper capabilities and reply format in the host.

use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use cosmos_sdk_json::structure::{self, Fail, Fields, Result, Struct, Type};
use cosmos_sdk_math::Int;
use cosmos_sdk_version::TokenFactoryVersion;
use serde::Deserialize;

/// First recognized non-nil binding in plugin dispatch order.
#[derive(Debug, PartialEq, Eq)]
pub enum Message {
    /// Create a denomination under the sending contract.
    CreateDenom(CreateDenom),
    /// Mint tokens and pay the recipient from the contract.
    MintTokens(MintTokens),
    /// Transfer authority over a denomination.
    ChangeAdmin(ChangeAdmin),
    /// Burn tokens under the contract’s authority.
    BurnTokens(BurnTokens),
    /// Replace the bank metadata for a denomination.
    SetMetadata(SetMetadata),
    /// Request a transfer between two accounts.
    ForceTransfer(ForceTransfer),
}

/// Create a denomination under the sending contract.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct CreateDenom {
    /// Name after the creator address.
    pub subdenom: String,
    /// Optional metadata accepted by the standalone keeper.
    pub metadata: Option<Metadata>,
}

/// Mint tokens and pay the recipient from the contract.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct MintTokens {
    /// Factory denomination.
    pub denom: String,
    /// Token quantity, absent if the field was omitted.
    pub amount: Option<Int>,
    /// Recipient in the host address codec.
    pub mint_to_address: String,
}

/// Transfer authority over a denomination.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct ChangeAdmin {
    /// Factory denomination.
    pub denom: String,
    /// New administrator in the host address codec.
    pub new_admin_address: String,
}

/// Burn tokens under the contract’s authority.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct BurnTokens {
    /// Factory denomination.
    pub denom: String,
    /// Token quantity, absent if the field was omitted.
    pub amount: Option<Int>,
    /// Source address. The Osmosis plugin ignores this value after decoding.
    pub burn_from_address: String,
}

/// Replace the bank metadata for a denomination.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct SetMetadata {
    /// Factory denomination.
    pub denom: String,
    /// Bank metadata supplied by the contract.
    pub metadata: Metadata,
}

/// Request a transfer between two accounts.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct ForceTransfer {
    /// Factory denomination.
    pub denom: String,
    /// Token quantity, absent if the field was omitted.
    pub amount: Option<Int>,
    /// Source in the host address codec.
    pub from_address: String,
    /// Recipient in the host address codec.
    pub to_address: String,
}

/// Metadata exposed by the standalone token factory plugin.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct Metadata {
    /// Human-readable description.
    pub description: String,
    /// Units in the order supplied by the contract.
    pub denom_units: Vec<DenomUnit>,
    /// Base unit.
    pub base: String,
    /// Preferred display unit.
    pub display: String,
    /// Token name.
    pub name: String,
    /// Ticker symbol.
    pub symbol: String,
}

/// One unit of a token denomination.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct DenomUnit {
    /// Name of this unit.
    pub denom: String,
    /// Base ten exponent relative to the base unit.
    pub exponent: u32,
    /// Alternative names.
    pub aliases: Vec<String>,
}

#[derive(Deserialize)]
struct Envelope {
    create_denom: Option<CreateDenom>,
    mint_tokens: Option<MintTokens>,
    change_admin: Option<ChangeAdmin>,
    burn_tokens: Option<BurnTokens>,
    set_metadata: Option<SetMetadata>,
    force_transfer: Option<ForceTransfer>,
}

/// Read the custom message using the selected module's Go field names.
///
/// A plugin that does not recognize any populated field returns `None` so
/// the next message handler can run. An omitted amount remains absent until
/// keeper validation, even though Go would marshal the nil integer as zero.
///
/// # Errors
///
/// Returns a Go JSON diagnostic for malformed input or an invalid field in
/// any recognized branch.
pub fn decode(version: TokenFactoryVersion, raw: &[u8]) -> Result<Option<Message>> {
    let schema = match version {
        TokenFactoryVersion::CosmosV0_53_5 => &COSMOS,
        TokenFactoryVersion::OsmosisV33_0_0 => &OSMOSIS,
    };
    let msg: Envelope = read(raw, schema)?;
    Ok(msg
        .create_denom
        .map(Message::CreateDenom)
        .or_else(|| msg.mint_tokens.map(Message::MintTokens))
        .or_else(|| msg.change_admin.map(Message::ChangeAdmin))
        .or_else(|| msg.burn_tokens.map(Message::BurnTokens))
        .or_else(|| msg.set_metadata.map(Message::SetMetadata))
        .or_else(|| msg.force_transfer.map(Message::ForceTransfer)))
}

fn read<T: serde::de::DeserializeOwned>(raw: &[u8], schema: &Type) -> Result<T> {
    let value = structure::read(raw, schema)?;
    T::deserialize(value).map_err(|e| Fail::Error(e.to_string().into()))
}

const UNIT: Type = Type::Struct(&Struct {
    name: "types.DenomUnit",
    fields: &[
        ("denom", Type::String),
        ("exponent", Type::Uint32),
        ("aliases", Type::List(&Type::String)),
    ],
});
const METADATA: Type = Type::Struct(&Struct {
    name: "types.Metadata",
    fields: &[
        ("description", Type::String),
        ("denom_units", Type::List(&UNIT)),
        ("base", Type::String),
        ("display", Type::String),
        ("name", Type::String),
        ("symbol", Type::String),
    ],
});

const CHANGE_ADMIN: Fields = &[("denom", Type::String), ("new_admin_address", Type::String)];
const MINT: Fields = &[
    ("denom", Type::String),
    ("amount", structure::INT),
    ("mint_to_address", Type::String),
];
const BURN: Fields = &[
    ("denom", Type::String),
    ("amount", structure::INT),
    ("burn_from_address", Type::String),
];

// Keep the package on each body type for UnmarshalTypeError.
macro_rules! pointer {
    ($name:literal, $fields:expr) => {
        Type::Pointer(&Type::Struct(&Struct {
            name: $name,
            fields: $fields,
        }))
    };
}

mod query;
pub use query::{Query, decode_query};

const COSMOS: Type = Type::Struct(&Struct {
    name: "types.TokenFactoryMsg",
    fields: &[
        (
            "create_denom",
            pointer!(
                "types.CreateDenom",
                &[
                    ("subdenom", Type::String),
                    ("metadata", Type::Pointer(&METADATA)),
                ]
            ),
        ),
        ("change_admin", pointer!("types.ChangeAdmin", CHANGE_ADMIN)),
        ("mint_tokens", pointer!("types.MintTokens", MINT)),
        ("burn_tokens", pointer!("types.BurnTokens", BURN)),
        (
            "set_metadata",
            pointer!(
                "types.SetMetadata",
                &[("denom", Type::String), ("metadata", METADATA),]
            ),
        ),
        (
            "force_transfer",
            pointer!(
                "types.ForceTransfer",
                &[
                    ("denom", Type::String),
                    ("amount", structure::INT),
                    ("from_address", Type::String),
                    ("to_address", Type::String),
                ]
            ),
        ),
    ],
});

const OSMOSIS: Type = Type::Struct(&Struct {
    name: "bindings.OsmosisMsg",
    fields: &[
        (
            "create_denom",
            pointer!("bindings.CreateDenom", &[("subdenom", Type::String)]),
        ),
        (
            "change_admin",
            pointer!("bindings.ChangeAdmin", CHANGE_ADMIN),
        ),
        ("mint_tokens", pointer!("bindings.MintTokens", MINT)),
        ("burn_tokens", pointer!("bindings.BurnTokens", BURN)),
    ],
});
