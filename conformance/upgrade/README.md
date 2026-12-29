# Celestia v12 upgrade comparison

Use the [celestia-app revision](https://github.com/celestiaorg/celestia-app/tree/15040cb9577273cecd6fd8d05fc6b7cad78db932) from the [recorded v12 upgrade](https://github.com/celestiaorg/celestia-rs/tree/main/conformance/fixtures/devnet/upgrade/v12-main-upgrade).
From the Rust workspace root, run

```sh
bash conformance/upgrade/compare.sh ../celestia-app
```

The script copies the manifest and sums to `target/upgrade-vectors`.
It checks the three effective module replacements against
[`upgrade.tsv`](../../crates/version/tests/upgrade.tsv) before running
the same Go keeper generators as the older releases. The comparisons
cover timeout and memo decisions, reward period changes, validator
lookup, fee movement, the commission cap and validator creation.

The height check uses Gaia's expected column. The timestamp check uses
the earlier Celestia column. Go records the proposer even when the
previous commit has no votes. The distribution fixture checks both the
amount transferred and the community pool balance on those blocks.
The table selects behavior by SDK release. It makes no decision about
the height at which an application should activate the new release.
