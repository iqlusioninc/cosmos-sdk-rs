# Required transaction signers

Run from the workspace root with the same application modules as the
[ante checks](../../ante).

```sh
bash conformance/signing/signers/compare.sh ../celestia-rs/conformance ../osmosis ../gaia
cargo test --locked -p cosmos-sdk-signing --test signers
```

Each Go driver calls `Tx.GetSigners` with bank sends and multi-sends.
A letter identifies a 20-byte address. Uppercase means that the same
address uses uppercase Bech32. The script verifies that nine current
SDKs agree and preserves the separate v0.46 outcome. The four columns
give the message groups, explicit payer, current signers and v0.46
signers. A dash means empty.

The driver calls the signer method directly, before message validation.
It includes repeated inputs so signer ordering within and between
messages can be compared independently of bank policy.
