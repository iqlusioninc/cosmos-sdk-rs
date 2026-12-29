# Transaction validation

Each driver creates a transaction with the linked SDK's transaction
builder. It calls the wrapper's `ValidateBasic` on a bank send. Run
from the Rust workspace root.

```sh
bash conformance/ante/basic/compare.sh ../celestia-rs/conformance ../osmosis ../gaia
cargo test --locked -p cosmos-sdk-types --test basic
```

The fixture covers an absent fee and 270 combinations of coin amounts,
gas limits, fee payer spellings and signature counts per module. Its
last two columns are the current and legacy outcomes. The comparison
uses the registered SDK error and distinguishes the two insufficient
fee cases by their context. The signer mismatch cases also record
the required count from the wrapper.

For the signer lists themselves see the
[signer comparison](../../signing/signers).
