package main

import (
	"context"
	"time"

	"cosmossdk.io/collections"
	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/runtime"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/gov"
	"github.com/cosmos/cosmos-sdk/x/gov/keeper"
	types "github.com/cosmos/cosmos-sdk/x/gov/types"
	v1 "github.com/cosmos/cosmos-sdk/x/gov/types/v1"
)

func (e *effects) BurnCoins(_ context.Context, name string, coins sdk.Coins) error {
	return e.move("burn", name, voter, coins)
}
func (e *effects) SendCoinsFromModuleToAccount(_ context.Context, name string, who sdk.AccAddress, coins sdk.Coins) error {
	return e.move("refund", name, who, coins)
}

func runDeadline(c deadlineCase) (int32, string) {
	check := func(err error) {
		if err != nil {
			panic(err)
		}
	}
	p, d, t := c.init()
	p.Expedited = c.expedited
	bank := new(effects)
	stake := tallyStake{c: t, m: new(tallyStore)}
	key := store.NewKVStoreKey("gov")
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient")).WithBlockTime(now)
	dc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(dc, runtime.NewKVStoreService(key), accounts{}, bank, stake, nil, nil, types.DefaultConfig(), voter.String())
	period := 2 * time.Hour
	check(k.Params.Set(ctx, v1.Params{VotingPeriod: &period, Quorum: "0.4", Threshold: "0.5", VetoThreshold: "0.33", ExpeditedThreshold: "0.667", BurnProposalDepositPrevote: c.burn, BurnVoteQuorum: c.burn, BurnVoteVeto: c.burn}))
	check(k.SetProposal(ctx, p))
	dep := collections.Join(proposal, voter)
	check(k.Deposits.Set(ctx, dep, d))
	queue := k.ActiveProposalsQueue
	if p.Status == v1.StatusDepositPeriod {
		queue = k.InactiveProposalsQueue
	}
	deadline := collections.Join(now, proposal)
	check(queue.Set(ctx, deadline, proposal))
	for _, v := range t.votes() {
		check(k.Votes.Set(ctx, collections.Join(proposal, sdk.MustAccAddressFromBech32(v.Voter)), v))
	}
	check(gov.EndBlocker(ctx.WithBlockTime(now.Add(-time.Nanosecond)), k))
	exists, err := queue.Has(ctx, deadline)
	check(err)
	if !exists || bank.op != "" {
		panic("premature settlement")
	}
	check(gov.EndBlocker(ctx, k))
	exists, err = queue.Has(ctx, deadline)
	check(err)
	if exists {
		panic("stale queue key")
	}
	stored, err := k.Proposals.Has(ctx, proposal)
	check(err)
	if stored != (c.ballot != "deposit") {
		panic("unexpected proposal retention")
	}
	var result v1.Proposal
	if stored {
		result, err = k.Proposals.Get(ctx, proposal)
		check(err)
		if result.Expedited && result.Status == v1.StatusVotingPeriod {
			panic("conversion left expedited flag set")
		}
		if result.FinalTallyResult == nil {
			panic("missing tally")
		}
	}
	voting, err := k.VotingPeriodProposals.Has(ctx, proposal)
	check(err)
	if voting != (result.Status == v1.StatusVotingPeriod) {
		panic("inconsistent voting index")
	}
	if voting {
		queued, err := k.ActiveProposalsQueue.Has(ctx, collections.Join(*result.VotingEndTime, proposal))
		check(err)
		if !queued {
			panic("missing new voting deadline")
		}
	}
	has, err := k.Deposits.Has(ctx, dep)
	check(err)
	return bank.result(result, has)
}
