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

## Tally

Each SDK's governance keeper also tallies 24 proposals against a staking
keeper with a single bonded validator. The cases cover delegation
overrides, abstentions, exact thresholds, expedited voting and deposits.
A fractional vote can pass even when every displayed count is zero.

The tally rows give the case name, total bonded tokens, validator tokens
and shares, delegated shares, operator and delegator choices, expedited
flag, quorum and veto burn flags, expected pass and burn results, reported
counts (yes, abstain, no, veto) and the keeper trace. A dash means no vote.
Each choice is an option number with an optional decimal weight after a
colon. Multiple choices are separated by commas.

The trace uses `d` for a vote deletion during iteration and `D` for one
after the scan. `P` and `B` record reads of governance parameters and
bonded tokens. The v0.46 keeper reads `PBB` (`PB` with no stake) and
burns deposits only on a veto. Gaia reads `BP` (`B` with no stake) and
defers deletions. The remaining profiles read `PB`. The Rust tests
select the corresponding `tally-legacy.tsv`, `tally-gaia.tsv` or
`tally.tsv` fixture for each SDK profile.
