# Governance votes

From the root of this repository, pass the Celestia oracle directory, the
Osmosis v33.0.0 tree, the Gaia v29.2.1 tree and the Celestia app revision
listed in [the upgrade recording](../upgrade).

```sh
bash conformance/governance/compare.sh ../celestia-rs/conformance ../osmosis ../gaia ../celestia-app
```

The collections SDKs run the v1 message server and keeper with a fixed
account and an active proposal. The store verifies the voting period key
and records the vote write. The v0.46 SDK runs `ValidateBasic` and uses
`VoteKey` and `NewVote` for accepted ballots. The program checks the
capitalization of duplicate and weight-total errors before normalizing
the first letter for comparison.

Each line records the ballot kind, ordered choices and weights, key,
protobuf value and result. An empty options slice and a nil slice share
the same error code. Applications retain responsibility for formatting
these errors, checking voter addresses, applying metadata limits and
running hooks.
