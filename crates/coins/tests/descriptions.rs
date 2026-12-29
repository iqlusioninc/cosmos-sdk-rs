//! `Description.UpdateDescription` and `EnsureLength` across the pinned SDK releases.

use cosmos_sdk_coins::staking::{Description, KEEP_DESCRIPTION};
use std::fmt::Write as _;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const ORIGINAL: [&str; 5] = ["name", "id", "site", "contact", "about"];

fn view([moniker, identity, website, security_contact, details]: [&str; 5]) -> Description<'_> {
    Description {
        moniker,
        identity,
        website,
        security_contact,
        details,
    }
}

fn fields(d: Description<'_>) -> [&str; 5] {
    [
        d.moniker,
        d.identity,
        d.website,
        d.security_contact,
        d.details,
    ]
}

#[test]
fn edits_retain_only_exact_marker_fields_and_check_final_bytes() -> Result<()> {
    let mut actual = String::new();
    for mask in 0..32 {
        let mut edit = ["", "new", "SITE", "[do-not-modify] ", "∆"];
        for (index, field) in edit.iter_mut().enumerate() {
            if mask & (1 << index) != 0 {
                *field = KEEP_DESCRIPTION;
            }
        }
        let changed = view(ORIGINAL).updated(view(edit), str::len)?;
        writeln!(actual, "mask-{mask}\t{}", fields(changed).join("|"))?;
    }
    for (index, limit) in [70, 3000, 140, 140, 280].into_iter().enumerate() {
        let wide = "é".repeat(limit / 2);
        let below = format!("{}x", &wide[2..]);
        let over = format!("{wide}x");
        let long = "a".repeat(3001);
        for mode in ["below", "at", "over", "kept", "cleared", "first"] {
            let mut old = ORIGINAL;
            let mut edit = [""; 5];
            match mode {
                "below" => edit[index] = &below,
                "at" => edit[index] = &wide,
                "over" => edit[index] = &over,
                "kept" => {
                    old[index] = &over;
                    edit[index] = KEEP_DESCRIPTION;
                }
                "cleared" => old[index] = &over,
                _ => edit[index..].fill(&long),
            }
            let output = match view(old).updated(view(edit), str::len) {
                Ok(changed) => fields(changed)[index].len().to_string(),
                Err(e) => format!("sdk/18 {e}: invalid request"),
            };
            writeln!(actual, "{index}-{mode}\t{output}")?;
        }
    }
    assert_eq!(actual, include_str!("fixtures/descriptions.tsv"));
    Ok(())
}

#[test]
fn check_length_with_the_nodes_wire_codec() {
    let encoded = "é".repeat(70);
    let old = view([&encoded, "", "", "", ""]);
    assert!(old.validate(str::len).is_err());
    let edit = view([KEEP_DESCRIPTION; 5]);
    // A node may encode a single Go byte as several Rust UTF-8 bytes.
    assert_eq!(old.updated(edit, |s| s.chars().count()), Ok(old));
}
