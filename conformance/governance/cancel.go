// Run MsgCancelProposal against two depositors. Record bank calls so
// rounding before aggregation, refund order and fee routing are observable.
package main

import (
	"bytes"
	"context"
	"fmt"
	"strings"
	"time"

	"cosmossdk.io/collections"
	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/runtime"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/gov/keeper"
	types "github.com/cosmos/cosmos-sdk/x/gov/types"
	v1 "github.com/cosmos/cosmos-sdk/x/gov/types/v1"
)

type cancellationBank struct {
	types.BankKeeper
	calls []string
}

var second = sdk.AccAddress(bytes.Repeat([]byte{0x22}, 20))
var target = sdk.AccAddress(bytes.Repeat([]byte{0x33}, 20))

func (e *cancellationBank) add(name, action string, coins sdk.Coins) error {
	if name != types.ModuleName || coins.Empty() {
		panic("invalid cancellation transfer")
	}
	e.calls = append(e.calls, action+":"+coins.String())
	return nil
}

func (e *cancellationBank) BurnCoins(_ context.Context, name string, coins sdk.Coins) error {
	return e.add(name, "burn", coins)
}
func (e *cancellationBank) SendCoinsFromModuleToAccount(_ context.Context, name string, who sdk.AccAddress, coins sdk.Coins) error {
	switch {
	case who.Equals(voter):
		return e.add(name, "first", coins)
	case who.Equals(second):
		return e.add(name, "second", coins)
	case who.Equals(target):
		return e.add(name, "send", coins)
	}
	panic("unexpected recipient")
}
func (e *cancellationBank) FundCommunityPool(_ context.Context, coins sdk.Coins, sender sdk.AccAddress) error {
	if !sender.Equals(voter) {
		panic("unexpected gov account")
	}
	return e.add(types.ModuleName, "pool", coins)
}

func cancellations() {
	for _, dest := range []string{"burn", "pool", "send"} {
		for _, rate := range []string{"0", "0.1", "0.5", "0.333333333333333333", "0.999999999999999999", "1"} {
			for _, stage := range []string{"deposit", "voting", "at"} {
				cancel("owner", stage, rate, dest)
			}
		}
	}
	for _, stage := range []string{"deposit", "voting", "at", "after", "closed"} {
		for _, proposer := range []string{"missing", "other", "owner"} {
			if proposer != "owner" || (stage == "after" || stage == "closed") {
				cancel(proposer, stage, "0.5", "burn")
			}
		}
	}
}

func cancel(proposer, stage, ratio, route string) {
	check := func(err error) {
		if err != nil {
			panic(err)
		}
	}
	bank := new(cancellationBank)
	key := store.NewKVStoreKey("gov")
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient")).WithBlockHeight(99).WithBlockTime(now)
	dc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(dc, runtime.NewKVStoreService(key), accounts{}, bank, nil, bank, nil, types.DefaultConfig(), voter.String())
	// The accounts stub returns voter for every module, including distribution.
	dest := map[string]string{"burn": "", "pool": voter.String(), "send": target.String()}[route]
	check(k.Params.Set(ctx, v1.Params{ProposalCancelRatio: ratio, ProposalCancelDest: dest}))
	start := now.Add(-time.Hour)
	end := now.Add(time.Nanosecond)
	p := v1.Proposal{Id: proposal, Status: v1.StatusVotingPeriod, Proposer: voter.String(), DepositEndTime: &start, VotingStartTime: &start, VotingEndTime: &end, TotalDeposit: amount("24stake,28usdc")}
	switch stage {
	case "deposit":
		p.Status, p.VotingStartTime, p.VotingEndTime = v1.StatusDepositPeriod, nil, nil
	case "at":
		end = now
	case "after", "closed":
		end = now.Add(-time.Nanosecond)
		if stage == "closed" {
			p.Status = v1.StatusRejected
		}
	}
	switch proposer {
	case "missing":
		p.Proposer = ""
	case "other":
		p.Proposer = second.String()
	}
	check(k.SetProposal(ctx, p))
	dep := collections.Join(proposal, voter)
	other := collections.Join(proposal, second)
	check(k.Deposits.Set(ctx, other, v1.Deposit{ProposalId: proposal, Depositor: second.String(), Amount: amount("13stake,1usdc")}))
	check(k.Deposits.Set(ctx, dep, v1.Deposit{ProposalId: proposal, Depositor: voter.String(), Amount: amount("11stake,27usdc")}))
	queue := k.ActiveProposalsQueue
	date := end
	if stage == "deposit" {
		queue, date = k.InactiveProposalsQueue, start
	} else {
		check(k.Votes.Set(ctx, dep, v1.Vote{ProposalId: proposal, Voter: voter.String()}))
	}
	check(queue.Set(ctx, collections.Join(date, proposal), proposal))
	out, err := keeper.NewMsgServerImpl(k).CancelProposal(ctx, &v1.MsgCancelProposal{ProposalId: proposal, Proposer: voter.String()})
	failed := err != nil
	var code uint32
	reason := "-"
	if failed {
		var space string
		space, code, _ = abci(err, false)
		if space != types.ModuleName || len(bank.calls) != 0 {
			panic(err)
		}
		reason = err.Error()
	} else if out.ProposalId != proposal || !out.CanceledTime.Equal(now) || out.CanceledHeight != 99 {
		panic("wrong cancellation receipt")
	}
	verify := func(want bool) func(bool, error) {
		return func(have bool, err error) {
			check(err)
			if want != have {
				panic("unexpected cancellation state")
			}
		}
	}
	verify(failed)(k.Proposals.Has(ctx, proposal))
	verify(failed)(k.Deposits.Has(ctx, dep))
	verify(failed)(k.Deposits.Has(ctx, other))
	verify(failed)(queue.Has(ctx, collections.Join(date, proposal)))
	verify(failed && p.Status == v1.StatusVotingPeriod)(k.VotingPeriodProposals.Has(ctx, proposal))
	verify(failed && p.VotingStartTime != nil)(k.Votes.Has(ctx, dep))
	effects := strings.Join(bank.calls, ";")
	if effects == "" {
		effects = "-"
	}
	fmt.Printf("%s\t%s\t%s\t%s\t%d\t%s\t%s\n", proposer, stage, ratio, route, code, reason, effects)
}
