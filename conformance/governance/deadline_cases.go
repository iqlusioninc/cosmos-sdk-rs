// Run the keeper one nanosecond before a proposal expires, then at the
// exact deadline. A rejected expedited proposal must keep its deposit and
// its original voting start when the replacement deadline is computed.
package main

import (
	"bytes"
	"fmt"
	"time"

	sdk "github.com/cosmos/cosmos-sdk/types"
	gov "github.com/cosmos/cosmos-sdk/x/gov/types"
	v1 "github.com/cosmos/cosmos-sdk/x/gov/types/v1"
)

type deadlineCase struct {
	expedited, burn bool
	ballot          string
}

func deadlines() {
	for _, burn := range []bool{false, true} {
		for _, fast := range []bool{false, true} {
			if legacy && fast {
				continue
			}
			for _, ballot := range []string{"deposit", "-", "1", "3", "4"} {
				c := deadlineCase{fast, burn, ballot}
				result, bank := runDeadline(c)
				fmt.Printf("%t\t%t\t%s\t%d\t%s\n", fast, burn, ballot, result, bank)
			}
		}
	}
}

func (c deadlineCase) init() (v1.Proposal, v1.Deposit, tallyCase) {
	start := now.Add(-30 * time.Minute)
	p := v1.Proposal{Id: proposal, Status: v1.StatusVotingPeriod, TotalDeposit: amount("17stake"), VotingStartTime: &start, VotingEndTime: &now}
	vote := c.ballot
	if vote == "deposit" {
		p.Status, p.DepositEndTime, p.VotingStartTime, p.VotingEndTime = v1.StatusDepositPeriod, &now, nil, nil
		vote = "-"
	}
	return p, v1.Deposit{ProposalId: proposal, Depositor: voter.String(), Amount: p.TotalDeposit},
		tallyCase{"deadline", 100, 100, "100", "0", vote, "-", c.expedited, c.burn, c.burn}
}

type effects struct {
	gov.BankKeeper
	op string
}

func (e *effects) move(op, name string, who sdk.AccAddress, coins sdk.Coins) error {
	if e.op != "" || name != gov.ModuleName || !bytes.Equal(who, voter) || coins.String() != "17stake" {
		panic("unexpected governance transfer")
	}
	e.op = op
	return nil
}

func (e *effects) result(p v1.Proposal, hasDeposit bool) (int32, string) {
	if hasDeposit {
		if e.op != "" || p.Status != v1.StatusVotingPeriod || !p.VotingEndTime.Equal(now.Add(90*time.Minute)) {
			panic("wrong deposit retention or extended voting time")
		}
		e.op = "retain"
	}
	if e.op == "" {
		panic("unaccounted deposit")
	}
	return int32(p.Status), e.op
}
