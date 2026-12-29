package main

import (
	"context"
	"cosmossdk.io/log"
	"fmt"
	abci "github.com/cometbft/cometbft/abci/types"

	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
	distribution "github.com/cosmos/cosmos-sdk/x/distribution"
	"github.com/cosmos/cosmos-sdk/x/distribution/keeper"
	distr "github.com/cosmos/cosmos-sdk/x/distribution/types"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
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

func (validators) ValidatorByConsAddr(_ context.Context, addr sdk.ConsAddress) (staking.ValidatorI, error) {
	val := staking.Validator{OperatorAddress: sdk.ValAddress(addr).String()}
	val.Commission.Rate = coins("0.1")[0].Amount
	return val, nil
}

func voterRewards(tax string, total int64, powers []int64) ([]string, string) {
	bank := &feeBank{}
	t := &trace{data: make(map[string][]byte)}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := sdk.Context{}.WithBlockHeight(50).WithEventManager(sdk.NewEventManager()).WithLogger(log.NewNopLogger())
	params := distr.DefaultParams()
	params.CommunityTax = coins(tax)[0].Amount

	ctx = ctx.WithContext(context.Background())
	k := keeper.NewKeeper(cdc, recording{trace: t}, accounts{}, bank, validators{}, "fee_collector", "")
	check(k.Params.Set(ctx, params))
	check(k.FeePool.Set(ctx, distr.FeePool{}))

	votes := make([]abci.VoteInfo, len(powers))
	for i, power := range powers {
		op := voterAddress(i)
		votes[i].Validator = abci.Validator{Address: op, Power: power}
		check(k.SetValidatorCurrentRewards(ctx, op, distr.NewValidatorCurrentRewards(nil, 1)))
		check(k.SetValidatorOutstandingRewards(ctx, op, distr.ValidatorOutstandingRewards{}))
		check(k.SetValidatorAccumulatedCommission(ctx, op, distr.ValidatorAccumulatedCommission{}))
	}

	check(k.AllocateTokens(ctx, total, votes))
	pool, err := k.FeePool.Get(ctx)
	check(err)
	var rewards []string
	for i := range votes {
		outstanding, err := k.GetValidatorOutstandingRewardsCoins(ctx, voterAddress(i))
		check(err)

		rewards = append(rewards, outstanding.AmountOf("uatom").String())
	}
	return rewards, pool.CommunityPool.AmountOf("uatom").String()
}
