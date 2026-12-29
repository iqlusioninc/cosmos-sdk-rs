package main

import (
	"context"
	"fmt"

	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
	distribution "github.com/cosmos/cosmos-sdk/x/distribution"
	"github.com/cosmos/cosmos-sdk/x/distribution/keeper"
	distr "github.com/cosmos/cosmos-sdk/x/distribution/types"
)

// Record the transfer even for a block without votes. A skipped height
// leaves all seven coins in the fee collector.
type feeBank struct {
	distr.BankKeeper
	sent sdk.Coins
}

func (accounts) GetModuleAccount(_ context.Context, name string) sdk.ModuleAccountI {
	return auth.NewEmptyModuleAccount(name)
}

func (*feeBank) GetAllBalances(context.Context, sdk.AccAddress) sdk.Coins {
	return sdk.NewCoins(sdk.NewInt64Coin("uatom", 7))
}

func (b *feeBank) SendCoinsFromModuleToModule(_ context.Context, from, to string, coins sdk.Coins) error {
	if from != "fee_collector" || to != "distribution" || b.sent != nil {
		panic("unexpected fee movement")
	}
	b.sent = coins
	return nil
}

func runSchedule() {
	for _, height := range []int64{1, 2, 49, 50, 51, 100} {
		bank := &feeBank{}
		t := &trace{data: make(map[string][]byte)}
		cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
		ctx := sdk.Context{}.WithBlockHeight(height)
		header := ctx.BlockHeader()
		header.ProposerAddress = make([]byte, 20)
		header.ProposerAddress[0] = 7
		ctx = ctx.WithBlockHeader(header)
		k := keeper.NewKeeper(cdc, recording{trace: t}, accounts{}, bank, validators{}, "fee_collector", "")
		check(k.FeePool.Set(ctx, distr.FeePool{}))
		check(distribution.BeginBlocker(ctx, k))
		pool, err := k.FeePool.Get(ctx)
		check(err)
		previous, err := k.GetPreviousProposerConsAddr(ctx)
		check(err)
		if string(previous) != string(header.ProposerAddress) {
			panic("proposer was not recorded")
		}
		fmt.Printf("%d\t%s\t%s\n", height, bank.sent.AmountOf("uatom"), pool.CommunityPool.AmountOf("uatom"))
	}
}
