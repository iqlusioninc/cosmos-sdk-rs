# Packet-forward middleware

Run the following comparison from the workspace root.

```sh
bash conformance/forward/compare.sh \
  ../celestia-rs/conformance/v11-oracle ../osmosis ../gaia
```

The Celestia v11 and Osmosis v33.0.0 graphs select v8.2.0. Gaia selects
v10.6.0. The script checks the selected versions and runs each module's
receiver function, refund key builder and default duration. It decodes
the resulting account into bytes so the fixtures are independent of
a chain's Bech32 prefix. All three tables must agree.

The first row records the original spelling of the module and store and
the default duration in nanoseconds. The 21 receiver rows include empty,
non-ASCII, slash-containing and invalid UTF-8 sender bytes. The 24 key
rows use two ports, three channels and four sequence boundaries.

The `next` driver compares the `JSONObject` unmarshal and marshal cycle
through the three application module graphs. `forward-next.tsv` has 28
pairs of hex input and output. A marshal error includes the full Go diagnostic after `err:`. The
fixtures cover embedded documents, duplicate keys, nested arrays,
HTML escaping and numbers inside and outside the binary64 range.
The driver decodes `null` into a concrete `JSONObject`. When decoding a
`ForwardMetadata` struct, a null `Next` pointer skips forwarding a memo.

The `rules` driver also runs on the v8.2.1-celestia replacement in the
Celestia v12 oracle. The script finds `pfm-fork` alongside `v11-oracle`
or accepts a fourth argument with the path to that Go module. It verifies
the effective path and tag after replacement before running a driver.

Each graph checks 12 routing decisions, 28 timeouts and 14 `ForwardMetadata.Next` fields.
The `memo-upstream-amd64.tsv` and `memo-celestia.tsv` files contain
tab-separated field name, hex source JSON and the keeper result. A
routing decision records the exact-key map check before typed metadata
decoding. A timeout gives nanoseconds or the decode error. A next field gives
`none` for a nil pointer, `invalid` for a marshal error, or `bytes:`
followed by the hex memo passed to the keeper. The Celestia fork retains
raw bytes before its separate metadata validation. Its duration decoder
rejects numbers outside the signed 64-bit range. Two upstream cases
record the architecture-specific amd64 conversion and are excluded from
the Go comparison on other architectures.

The `metadata` driver decodes 43 complete documents as `PacketMetadata`
with each module graph. Each row pairs the hex input with the Go error,
a nil pointer, or the receiver, port and channel in hex followed by the
timeout in nanoseconds, optional retry count and next memo result. The
map check is separate so this fixture also covers case variants that
typed decoding accepts on its own.

The `validate` driver compares 26 routes per module graph. Each row pairs a
hex document with the hex bytes of `ok` or the error from `ForwardMetadata.Validate`.
Keep separate files for each host build. The error text includes the IBC
host module, tag and source line, even for identical invalid ports.
The v8.2.1-celestia replacement also checks the next memo at this step.

The ACK comparison passes each rejected route through the actual middleware
and calls ibc-go's CommitAcknowledgement on its response bytes. Each
forward-acks file contains one hex commitment per row of the matching route
table. A dash marks a valid route that would proceed to the keeper. Both
Celestia fork builds return a fixed middleware error. Their events can
differ, and the outer Celestia application can replace the acknowledgement
before it reaches the channel.

The retry driver uses the linked TimeoutShouldRetry and RetryTimeout
keepers on an in-memory store. A transfer recorder captures the outgoing
message and supplies a new sequence. The driver reads back the replacement
record and checks that failed retries left no new entry. Each release has
78 rows. Stop rows contain a counter and the original error. Error rows
add the input memo. Sent rows contain the initial counter, input and output
memos, remaining counter and timeout timestamp in nanoseconds. Memos and
diagnostics are hex strings, including empty fields.

For the Celestia v12 upgrade recording, pass the standalone fork module as
the fourth argument and the [application checkout](https://github.com/celestiaorg/celestia-app/tree/15040cb9577273cecd6fd8d05fc6b7cad78db932)
as the fifth. This runs the fork twice. The standalone comparison accepts
the earlier ibc-go v8.7.3 fixture or the v8.8.0-celestia update. The
recorded application links v8.8.0-celestia and Cosmos SDK v0.53.11.
The metadata cases agree, while identifier errors carry the host tag
of the build that produced them.

To include the older binaries, pass the Celestia `conformance`
directory as the sixth argument. The `legacy` driver uses `v1-oracle`
to call PFM v6.1.2's `OnRecvPacket` with the ibc-go v6.3.0 replacement
from celestia-app v3.13.0. These 14 packets fail validation before a
transfer. Each row in `validate-v6.tsv` pairs the memo in hex with the
exact acknowledgement JSON, including the host path and escaping.
App versions 2 and 3 use this receiver. Version 1 bypasses forwarding.

The script also reads `v4-oracle` and `v5-oracle` from that directory.
Both use upstream ibc-go v8.7.0
with middleware v8.2.0. Their route diagnostics agree byte for byte
and share `validate-v8.7.0.tsv`. Later Celestia releases use a different
module path in identifier errors.

The refund driver runs `WriteAcknowledgementForForwardedPacket` on all
linked Go versions. For 66 rows per host it checks the module name and
escrow addresses and records the bank denomination, bank calls, total
escrow and final acknowledgement. The token amount is 3 and total escrow
starts at 10. The v8 hosts compare a literal channel prefix. The v10 host
uses the first parsed hop and also recognizes client identifiers. Some
rows call the keeper directly with identifiers outside channel validation
to distinguish these rules.

The transfer recorder calls the selected keeper with a recording transfer
service. Each `forward-transfer-*.tsv` row contains the case, returned
error or success, number of calls, outgoing transfer fields (memo in hex),
and the exact refund key and stored protobuf bytes in hex. A dash indicates
no transfer or no stored value. The seven cases cover defaults, overrides,
nonrefundable forwarding, send failure, retries and exhausted retries.
The last case stops at the keeper's retry decision, before the middleware
removes the old record and sends its acknowledgement.

The same refund driver records 24 acknowledgement decisions per host in
`forward-disposition-*.tsv`. Each row contains the input response kind,
nonrefundable flag, full denomination, bank calls, acknowledgement bytes in
hex and keeper status. Empty columns mean no calls or no acknowledgement.
The driver checks the original packet fields, channel lookup and recipient.
It distinguishes a nil result from an absent response and compares successful
acknowledgements with failed forwards and v8 user recovery.
