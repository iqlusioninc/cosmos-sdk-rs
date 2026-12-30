//! SDK coin vectors at the byte, category and ordering boundaries.

use cosmos_sdk_types::{DenomError, DenomRules};
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};

#[test]
fn sdk_selection_and_character_classes() {
    let osmo = DenomRules::for_sdk(SdkVersion::OsmosisV0_50_14V30);
    let hub = DenomRules::for_sdk(SdkVersion::UpstreamV0_53_9);
    let old = DenomRules::for_sdk(SdkVersion::Celestia(CelestiaSdk::V0_46));
    let current = DenomRules::for_sdk(SdkVersion::Celestia(CelestiaSdk::V0_52_12));
    assert_eq!(old, hub);
    assert_eq!(current, hub);
    // Go 1.26 includes the letters and decimal digits added in Unicode 15.
    for s in [
        "ué",
        "utó",
        "u東",
        "u٩",
        "uǅ",
        "uʰ",
        "u\u{11f04}",
        "u\u{11f50}",
    ] {
        assert_eq!(osmo.validate(s), Ok(()));
        assert_eq!(hub.validate(s), Err(DenomError::Syntax));
    }
    // No normalization. Combining marks, fractions, Roman numerals and
    // Unicode 16 additions are outside Go 1.26's L and Nd categories.
    for s in [
        "étia",
        "uO\u{301}",
        "u½",
        "uⅣ",
        "u\u{1c89}",
        "u\u{10d40}",
        "ab+",
        "osm\n",
        "0ab",
    ] {
        assert_eq!(osmo.validate(s), Err(DenomError::Syntax));
        assert_eq!(hub.validate(s), Err(DenomError::Syntax));
    }
}

#[test]
fn boundaries_and_order() {
    for rules in [DenomRules::Standard, DenomRules::Osmosis] {
        for s in ["", "a", "aa", &"a".repeat(129)] {
            assert_eq!(rules.validate(s), Err(DenomError::Length));
        }
        for s in ["xyz", "a/:._-0Z", &"a".repeat(128)] {
            assert_eq!(rules.validate(s), Ok(()));
        }
        assert_eq!(rules.validate_next("", "ABC"), Ok(()));
        assert_eq!(rules.validate_next("ABC", "abc"), Ok(()));
        assert_eq!(
            rules.validate_next("abc", "abc"),
            Err(DenomError::Duplicate)
        );
        assert_eq!(rules.validate_next("abc", "ABC"), Err(DenomError::Unsorted));
        assert_eq!(rules.validate_next("abc", "!!!"), Err(DenomError::Syntax));
    }
    let non_ascii = "a".to_owned() + &"é".repeat(64);
    assert_eq!(
        DenomRules::Osmosis.validate(&non_ascii),
        Err(DenomError::Length)
    );
}
