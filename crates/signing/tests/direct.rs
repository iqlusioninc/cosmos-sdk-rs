//! Wire fixtures for the registered direct and direct-auxiliary handlers.

use cosmos_sdk_signing::Direct;
use cosmos_sdk_version::{CelestiaSdk, SdkVersion};
use prost::Message;

#[derive(Clone, Message)]
struct Key {
    #[prost(string, tag = "1")]
    type_url: String,
    #[prost(bytes, tag = "2")]
    value: Vec<u8>,
}

#[derive(Clone, Message)]
struct Tip {
    #[prost(string, tag = "2")]
    tipper: String,
}

const LEGACY: SdkVersion = SdkVersion::Celestia(CelestiaSdk::V0_46);
const MODERN: [SdkVersion; 3] = [
    SdkVersion::Celestia(CelestiaSdk::V0_52_12),
    SdkVersion::OsmosisV0_50_14V30,
    SdkVersion::UpstreamV0_53_9,
];

#[test]
fn absent_fields_and_present_empty_messages_are_distinct() {
    let doc = Direct {
        body: &[],
        chain_id: &[],
        account_number: 0,
    };
    assert_eq!(doc.encode(&[]), b"");
    let key = Key::default();
    let tip = Tip::default();
    assert_eq!(doc.encode_aux(LEGACY, &key, 0, None::<&Tip>), [18, 0]);
    assert_eq!(doc.encode_aux(LEGACY, &key, 0, Some(&tip)), [18, 0, 50, 0]);
    for version in MODERN {
        assert_eq!(doc.encode_aux(version, &key, 0, Some(&tip)), [18, 0]);
    }
}

#[test]
fn raw_wire_bytes_survive_both_modes() {
    let doc = Direct {
        body: b"\xff\xf8",
        chain_id: b"\xfe",
        account_number: 128,
    };
    assert_eq!(
        doc.encode(b"\x88"),
        b"\x0a\x02\xff\xf8\x12\x01\x88\x1a\x01\xfe\x20\x80\x01"
    );
    let key = Key {
        type_url: "x".into(),
        value: vec![128],
    };
    let tip = Tip { tipper: "s".into() };
    let expected = b"\x0a\x02\xff\xf8\x12\x06\x0a\x01x\x12\x01\x80\x1a\x01\xfe\x20\x80\x01\x28\x7f";
    for version in MODERN {
        assert_eq!(doc.encode_aux(version, &key, 127, Some(&tip)), expected);
    }
    let with_tip = [expected.as_slice(), b"\x32\x03\x12\x01s"].concat();
    assert_eq!(doc.encode_aux(LEGACY, &key, 127, Some(&tip)), with_tip);
}

#[test]
fn direct_matches_proto3_at_varint_boundaries() {
    #[derive(Clone, Message)]
    struct Reference {
        #[prost(bytes, tag = "1")]
        body: Vec<u8>,
        #[prost(bytes, tag = "2")]
        auth: Vec<u8>,
        #[prost(string, tag = "3")]
        chain: String,
        #[prost(uint64, tag = "4")]
        number: u64,
    }
    for len in [0, 1, 127, 128, 16_383, 16_384] {
        let raw = Reference {
            body: vec![0xff; len],
            auth: vec![0x80; len],
            chain: "gaia-1".into(),
            number: u64::MAX,
        };
        let doc = Direct {
            body: &raw.body,
            chain_id: raw.chain.as_bytes(),
            account_number: raw.number,
        };
        assert_eq!(doc.encode(&raw.auth), raw.encode_to_vec());
    }
}
