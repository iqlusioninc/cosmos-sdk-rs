package main

import (
	"fmt"
	store "github.com/cosmos/cosmos-sdk/store/types"
	"github.com/cosmos/cosmos-sdk/x/params/types"
	abci "github.com/tendermint/tendermint/abci/types"
	"github.com/tendermint/tendermint/libs/log"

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

func (accounts) GetModuleAccount(_ sdk.Context, name string) auth.ModuleAccountI {
	return auth.NewEmptyModuleAccount(name)
}

func (*feeBank) GetAllBalances(sdk.Context, sdk.AccAddress) sdk.Coins {
	return sdk.NewCoins(sdk.NewInt64Coin("uatom", 7))
}

func (b *feeBank) SendCoinsFromModuleToModule(_ sdk.Context, from, to string, coins sdk.Coins) error {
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
		ctx := sdk.Context{}.WithBlockHeight(height).WithLogger(log.NewNopLogger())
		header := ctx.BlockHeader()
		header.ProposerAddress = make([]byte, 20)
		header.ProposerAddress[0] = 7
		ctx = ctx.WithBlockHeader(header)
		ctx = ctx.WithMultiStore(stores{kv: recording{trace: t}}).WithGasMeter(store.NewInfiniteGasMeter())
		key := store.NewKVStoreKey("distribution")
		ps := types.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("transient"), "distribution")
		k := keeper.NewKeeper(cdc, key, ps, accounts{}, bank, validators{}, "fee_collector")
		k.SetPreviousProposerConsAddr(ctx, make([]byte, 20))
		k.SetFeePool(ctx, distr.FeePool{})
		distribution.BeginBlocker(ctx, abci.RequestBeginBlock{Header: header}, k)
		pool := k.GetFeePool(ctx)
		previous := k.GetPreviousProposerConsAddr(ctx)
		if string(previous) != string(header.ProposerAddress) {
			panic("proposer was not recorded")
		}
		fmt.Printf("%d\t%s\t%s\n", height, bank.sent.AmountOf("uatom"), pool.CommunityPool.AmountOf("uatom"))
	}
}
