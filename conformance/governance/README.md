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

The same Go run also checks a vote split across three bonded validators
and one unbonded operator. One validator votes before its delegator and
one casts no ballot. The Rust comparison expects the same four counts,
including the second validator's self-delegation.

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

## Deposits

The Go message server submits a proposal and optionally adds another
deposit from the same account. A bank stub accepts transfers to the
governance module. The keeper uses its real proposal, deposit and queue
stores. The driver checks the depositor balance against the proposal
total and, on collections releases, the voting index against the status.

Each row lists the ordinary and expedited minima, first and subsequent
payments, initial and per-deposit ratios, expedited flag and outcome.
A dash means no coins in the first payment or no second payment.
Success gives the proposal status (1 for deposits or 2 for voting) and
total. A rejection names the payment and its ABCI codespace and code.
The 31 legacy rows cover ordinary proposals. Later SDKs also run the
same cases with expedited voting, for 62 rows per release.

## Store keys

The `keys` comparison iterates over the raw governance store after an
initial payment below the minimum, a second payment that activates voting
and a submission that activates voting immediately. Collections keepers
also run an expedited proposal. Rows give the case name, hex key and hex
value for queue entries, the proposal sequence and the voting index.
A dash omits the protobuf values of proposals, deposits and parameters.

The `metadata` command compares 29 raw byte strings against Go's
`ProposalMetadata` and the result of a submission with no messages.
Each row gives the input in hex, decoded title and summary in hex separated
by a colon (or `-` on a decoding error), and the keeper outcome. The message
uses `title` and `summary` for the two text fields when the SDK supports
them. The v0.46 comparison also runs the message's `ValidateBasic` before
calling the server.

The `limits` command configures the keeper with zero (the SDK default),
five or 10,200 bytes. The 30 rows record the configured maximum, metadata,
title and summary byte counts, and the result of submission. This checks
the order of simultaneous failures and the v0.46 metadata-only behavior.

## Deadlines

The `deadlines` command runs the SDK end-block handler one nanosecond
before each deadline and again at the deadline. It records expedited
mode, burn policy, vote, stored status and movement of a 17stake deposit.
A missing proposal has status zero. A dash means no one voted. The Go
keeper also checks the new deadline, voting index and escrow when an
expedited proposal converts to regular voting. The legacy keeper has no
expedited flag and runs ten of the twenty cases.

## Cancellation

The `cancel` command calls the v1 message server with two depositors,
two denominations and three destinations. The 66 rows record the stored
proposer relative to the sender, proposal stage, ratio, route, ABCI code,
keeper error and ordered transfers. Each run also checks the proposal,
queue, voting index, votes, deposits and the cancellation response.
The deposit case has already passed its deposit deadline. The voting
cases run a nanosecond before, at and a nanosecond after voting ends.
The v0.46 profile has no cancellation route and emits no rows.
