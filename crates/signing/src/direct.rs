//! Protobuf sign bytes. Both direct modes sign the original body bytes,
//! even when a re-encoding of the decoded body would look different.

use alloc::vec::Vec;
use cosmos_sdk_version::SdkVersion;
use prost::Message;
use prost::encoding::{WireType, encode_key, encode_varint, message, uint64};

/// Common fields of the SDK's direct sign documents. The transaction
/// decoder and the application retain ownership of the input buffers.
#[derive(Clone, Copy, Debug)]
pub struct Direct<'a> {
    /// The exact `TxRaw.body_bytes` field from the transaction.
    pub body: &'a [u8],
    /// Chain ID in the Go wire representation.
    pub chain_id: &'a [u8],
    /// Account number of this signer, including zero during initialization.
    pub account_number: u64,
}

// prost's bytes encoder expects an owned Vec or Bytes. Append a borrowed
// field directly, with the same omission rule for proto3 scalar defaults.
fn bytes(tag: u32, value: &[u8], out: &mut Vec<u8>) {
    if !value.is_empty() {
        encode_key(tag, WireType::LengthDelimited, out);
        encode_varint(value.len() as u64, out);
        out.extend_from_slice(value);
    }
}

fn number(tag: u32, value: u64, out: &mut Vec<u8>) {
    if value != 0 {
        uint64::encode(tag, &value, out);
    }
}

impl Direct<'_> {
    fn begin(self, nested_len: usize) -> Vec<u8> {
        // At most six one-byte tags, each with a length or u64 varint.
        let capacity = self.body.len() + self.chain_id.len() + nested_len + 6 * 11;
        let mut out = Vec::with_capacity(capacity);
        bytes(1, self.body, &mut out);
        out
    }

    fn signer(self, out: &mut Vec<u8>) {
        bytes(3, self.chain_id, out);
        number(4, self.account_number, out);
    }

    /// Encode `cosmos.tx.v1beta1.SignDoc` for `SIGN_MODE_DIRECT`.
    /// Pass the original `TxRaw.auth_info_bytes` without decoding it first.
    #[must_use]
    pub fn encode(self, auth_info: &[u8]) -> Vec<u8> {
        let mut out = self.begin(auth_info.len());
        bytes(2, auth_info, &mut out);
        self.signer(&mut out);
        out
    }

    /// Encode `cosmos.tx.v1beta1.SignDocDirectAux` for a non-fee-payer.
    /// The caller validates the signer and supplies the public key Any and
    /// optional Tip from its own generated messages. A present but empty
    /// message still has a protobuf tag and a zero length.
    #[must_use]
    pub fn encode_aux(
        self,
        sdk: SdkVersion,
        public_key: &impl Message,
        sequence: u64,
        tip: Option<&impl Message>,
    ) -> Vec<u8> {
        let tip = tip.filter(|_| sdk.signs_aux_tip());
        let mut out = self.begin(public_key.encoded_len() + tip.map_or(0, Message::encoded_len));
        message::encode(2, public_key, &mut out);
        self.signer(&mut out);
        number(5, sequence, &mut out);
        if let Some(tip) = tip {
            message::encode(6, tip, &mut out);
        }
        out
    }
}
