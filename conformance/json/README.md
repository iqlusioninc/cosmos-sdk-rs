# JSON compatibility

The SDK re-exports the byte codec, scanner, value tree and number formatting
from [go-compat-json](https://github.com/iqlusioninc/go-compat-rs/tree/833ed4b2dc18e884a12234547dc2987439d85dd7/conformance/json).
Its reference programs and checked-in rows now live alongside that library.
Governance metadata and host projections with SDK integer rules are checked here.

## Struct projections

The [Go struct fixtures](https://github.com/iqlusioninc/go-compat-rs/tree/833ed4b2dc18e884a12234547dc2987439d85dd7/conformance/json/structs)
cover duplicate members, raw messages, slice reuse and custom method errors.
The SDK checks its `math.Int` callback against real host messages in
[the token factory comparisons](../tokenfactory), and separately exercises
missing values, nulls, literal syntax, overflow and error precedence.

```sh
cargo test --locked -p cosmos-sdk-json --features structs --test structs
cargo test --locked -p cosmos-sdk-wasmd --features tokenfactory --test tokenfactory
```
