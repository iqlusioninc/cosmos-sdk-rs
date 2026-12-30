// Compare voting power, rounding, the proposal outcome and keeper read
// order. One bonded validator votes with the shares left after the
// delegator's vote. Additional bonded stake need not have a ballot.
package main

import (
	"bytes"
	"fmt"
	"strconv"
	"strings"

	sdk "github.com/cosmos/cosmos-sdk/types"
	gov "github.com/cosmos/cosmos-sdk/x/gov/types/v1"
)

var operator = sdk.AccAddress(bytes.Repeat([]byte{0x22}, 20))

// The second validator's ballot sorts before the delegator. The third
// validator has stake but casts no ballot. Another operator is unbonded.
var early = sdk.AccAddress(bytes.Repeat([]byte{0x01}, 20))
var absent = sdk.AccAddress(bytes.Repeat([]byte{0x33}, 20))
var unbonded = sdk.AccAddress(bytes.Repeat([]byte{0x44}, 20))

const overrides = "delegator-overrides"

type tallyCase struct {
	name                            string
	bonded, tokens                  int64
	shares, delegated               string
	validatorVote, delegatorVote    string
	expedited, burnQuorum, burnVeto bool
}

func (c tallyCase) votes() []gov.Vote {
	var votes []gov.Vote
	for i, spec := range []string{c.delegatorVote, c.validatorVote} {
		if spec == "-" {
			continue
		}
		opts := gov.WeightedVoteOptions{}
		for _, part := range strings.Split(spec, ",") {
			n, weight, ok := strings.Cut(part, ":")
			if !ok {
				weight = "1"
			}
			id, err := strconv.ParseInt(n, 10, 32)
			if err != nil {
				panic(err)
			}
			opts = append(opts, vote(int32(id), weight))
		}
		votes = append(votes, gov.NewVote(proposal, []sdk.AccAddress{voter, operator}[i], opts, ""))
	}
	if c.name == overrides {
		votes = append(votes,
			gov.NewVote(proposal, early, gov.WeightedVoteOptions{vote(4, "1")}, ""),
			gov.NewVote(proposal, unbonded, gov.WeightedVoteOptions{vote(3, "1")}, ""),
		)
	}
	return votes
}

func tallies() {
	// Run the same multi-validator case as the Rust comparison. A ballot
	// overrides only the delegator's own shares, including self-delegation.
	c := tallyCase{overrides, 235, 100, "200", "80", "3", "1:0.8,2:0.2", false, true, true}
	_, _, result, _ := runTally(c)
	counts := fmt.Sprintf("%s,%s,%s,%s", result.YesCount, result.AbstainCount, result.NoCount, result.NoWithVetoCount)
	if counts != "60,15,60,50" {
		panic(fmt.Sprintf("unexpected multi-validator tally %s", counts))
	}

	for _, c := range []tallyCase{
		{"no-stake", 0, 0, "0", "0", "-", "-", false, true, true},
		{"no-votes", 100, 100, "100", "0", "-", "-", false, true, true},
		{"quorum-below", 100, 100, "100", "39", "-", "1", false, true, true},
		{"quorum-refund", 100, 100, "100", "39", "-", "1", false, false, true},
		{"quorum-exact", 100, 100, "100", "40", "-", "1", false, true, true},
		{"all-abstain", 100, 100, "100", "25", "2", "2", false, true, true},
		{"tie", 100, 100, "100", "50", "1", "3", false, true, true},
		{"yes", 100, 100, "100", "49", "1", "3", false, true, true},
		{"no", 100, 100, "100", "51", "1", "3", false, true, true},
		{"veto-exact", 100, 100, "100", "33", "1", "4", false, true, true},
		{"veto-above", 100, 100, "100", "34", "1", "4", false, true, true},
		{"veto-refund", 100, 100, "100", "34", "1", "4", false, true, false},
		{"sole-veto", 100, 100, "100", "0", "4", "-", false, false, false},
		{"abstain-veto", 100, 100, "100", "50", "2", "1:0.6,4:0.4", false, true, true},
		{"abstain-majority", 100, 100, "100", "60", "1:0.51,3:0.49", "2", false, true, true},
		{"fast-below", 100, 100, "100", "40", "1", "3", true, true, true},
		{"fast-exact", 1000, 1000, "1000", "333", "1", "3", true, true, true},
		{"fast-above", 1000, 1000, "1000", "332", "1", "3", true, true, true},
		{"all-delegated", 100, 100, "100", "100", "4", "1", false, true, true},
		{"partial-power", 100, 43, "12", "5", "1", "2", false, true, true},
		{"rounding", 7, 7, "3", "1", "2:0.2,1:0.8", "3:0.9,4:0.1", false, true, true},
		{"one-atom", 1, 1, "1", "0", "1:0.500000000000000001,3:0.499999999999999999", "-", false, true, true},
		{"half-even", 3, 3, "2", "1", "1:0.5,2:0.5", "1:0.333333333333333333,3:0.666666666666666667", false, true, true},
		{"large", 9007199254740993, 9007199254740993, "9007199254740993", "4503599627370496", "1", "3", false, true, true},
	} {
		pass, burn, r, order := runTally(c)
		fmt.Printf("%s\t%d\t%d\t%s\t%s\t%s\t%s\t%t\t%t\t%t\t%t\t%t\t%s,%s,%s,%s\t%s\n",
			c.name, c.bonded, c.tokens, c.shares, c.delegated, c.validatorVote, c.delegatorVote, c.expedited, c.burnQuorum, c.burnVeto, pass, burn,
			r.YesCount, r.AbstainCount, r.NoCount, r.NoWithVetoCount, order)
	}
}
