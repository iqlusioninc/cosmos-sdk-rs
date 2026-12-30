//! Versioned queries for the token factory contract plugins.

use super::{Fields, Struct, TokenFactoryVersion, Type, read};
use alloc::string::String;
use cosmos_sdk_json::structure::Result;
use serde::Deserialize;

/// A recognized token factory query. Both plugins support full denomination
/// and admin lookups, with different names for the latter on the wire.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Query {
    /// Construct the denomination using the creator and subdenomination.
    FullDenom {
        /// Creator as supplied by the caller, including its original case.
        creator_addr: String,
        /// Creator-local denomination.
        subdenom: String,
    },
    /// Look up the authority for the supplied denomination.
    Admin(String),
    /// Bank metadata for a denomination (standalone module).
    Metadata(String),
    /// Lookup by creator (standalone module).
    DenomsByCreator(String),
    /// Token factory parameters (standalone module).
    Params,
}

#[derive(Deserialize)]
struct Envelope {
    full_denom: Option<FullDenom>,
    admin: Option<Denom>,
    denom_admin: Option<Subdenom>,
    metadata: Option<Denom>,
    denoms_by_creator: Option<Creator>,
    params: Option<Params>,
}

#[derive(Deserialize)]
struct FullDenom {
    creator_addr: String,
    subdenom: String,
}

#[derive(Deserialize)]
struct Denom {
    denom: String,
}

#[derive(Deserialize)]
struct Subdenom {
    subdenom: String,
}

#[derive(Deserialize)]
struct Creator {
    creator: String,
}

#[derive(Deserialize)]
struct Params {}

/// Read the custom query before applying the plugin's dispatch order.
/// An unrecognized or entirely null envelope returns `None`. The host
/// decides how to report that result and how to meter the lookup.
///
/// # Errors
///
/// Returns the Go JSON diagnostic for invalid syntax or a type mismatch
/// in any branch recognized by this version.
pub fn decode_query(version: TokenFactoryVersion, raw: &[u8]) -> Result<Option<Query>> {
    let schema = match version {
        TokenFactoryVersion::CosmosV0_53_5 => &COSMOS,
        TokenFactoryVersion::OsmosisV33_0_0 => &OSMOSIS,
    };
    let q: Envelope = read(raw, schema)?;
    Ok(q.full_denom
        .map(|d| Query::FullDenom {
            creator_addr: d.creator_addr,
            subdenom: d.subdenom,
        })
        .or_else(|| q.admin.map(|d| Query::Admin(d.denom)))
        .or_else(|| q.denom_admin.map(|d| Query::Admin(d.subdenom)))
        .or_else(|| q.metadata.map(|d| Query::Metadata(d.denom)))
        .or_else(|| {
            q.denoms_by_creator
                .map(|d| Query::DenomsByCreator(d.creator))
        })
        .or_else(|| q.params.map(|_| Query::Params)))
}

const FULL_DENOM: Fields = &[("creator_addr", Type::String), ("subdenom", Type::String)];
const DENOM: Fields = &[("denom", Type::String)];

const COSMOS: Type = Type::Struct(&Struct {
    name: "types.TokenFactoryQuery",
    fields: &[
        ("full_denom", pointer!("types.FullDenom", FULL_DENOM)),
        ("admin", pointer!("types.DenomAdmin", DENOM)),
        ("metadata", pointer!("types.GetMetadata", DENOM)),
        (
            "denoms_by_creator",
            pointer!("types.DenomsByCreator", &[("creator", Type::String)]),
        ),
        ("params", pointer!("types.GetParams", &[])),
    ],
});

const OSMOSIS: Type = Type::Struct(&Struct {
    name: "bindings.OsmosisQuery",
    fields: &[
        ("full_denom", pointer!("bindings.FullDenom", FULL_DENOM)),
        (
            "denom_admin",
            pointer!("bindings.DenomAdmin", &[("subdenom", Type::String)]),
        ),
    ],
});
