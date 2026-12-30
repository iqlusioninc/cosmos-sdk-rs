package main

import (
	"bytes"
	"time"

	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	store "github.com/cosmos/cosmos-sdk/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/gov"
	"github.com/cosmos/cosmos-sdk/x/gov/keeper"
	types "github.com/cosmos/cosmos-sdk/x/gov/types"
	v1 "github.com/cosmos/cosmos-sdk/x/gov/types/v1"
	v1beta1 "github.com/cosmos/cosmos-sdk/x/gov/types/v1beta1"
)

type deadlineParams struct{ *inputs }

func (s deadlineParams) Get(ctx sdk.Context, key []byte, ptr interface{}) {
	if bytes.Equal(key, v1.ParamStoreKeyDepositParams) {
		*ptr.(*v1.DepositParams) = v1.DepositParams{MinDeposit: amount("20stake")}
		return
	}
	s.inputs.Get(ctx, key, ptr)
}

func (e *effects) BurnCoins(_ sdk.Context, name string, coins sdk.Coins) error {
	return e.move("burn", name, voter, coins)
}
func (e *effects) SendCoinsFromModuleToAccount(_ sdk.Context, name string, who sdk.AccAddress, coins sdk.Coins) error {
	return e.move("refund", name, who, coins)
}

func runDeadline(c deadlineCase) (int32, string) {
	p, d, t := c.init()
	bank := new(effects)
	key := store.NewKVStoreKey("gov")
	s := &inputs{c: t, key: key}
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient")).WithBlockTime(now)
	dc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(dc, key, deadlineParams{s}, accounts{}, bank, s, v1beta1.NewRouter(), nil, types.DefaultConfig())
	k.SetProposal(ctx, p)
	k.SetDeposit(ctx, d)
	if p.Status == v1.StatusDepositPeriod {
		k.InsertInactiveProposalQueue(ctx, proposal, now)
	} else {
		k.InsertActiveProposalQueue(ctx, proposal, now)
	}
	for _, v := range t.votes() {
		k.SetVote(ctx, v)
	}
	gov.EndBlocker(ctx.WithBlockTime(now.Add(-time.Nanosecond)), k)
	if _, ok := k.GetDeposit(ctx, proposal, voter); !ok || bank.op != "" {
		panic("premature settlement")
	}
	gov.EndBlocker(ctx, k)
	result, stored := k.GetProposal(ctx, proposal)
	if stored != (c.ballot != "deposit") {
		panic("unexpected proposal retention")
	}
	_, has := k.GetDeposit(ctx, proposal, voter)
	return bank.result(result, has)
}
