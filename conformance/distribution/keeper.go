package main

import (
	"context"
	"fmt"

	"cosmossdk.io/core/address"
	"cosmossdk.io/core/store"
	"cosmossdk.io/math"
	"github.com/cosmos/cosmos-sdk/codec"
	addr "github.com/cosmos/cosmos-sdk/codec/address"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/distribution/keeper"
	distr "github.com/cosmos/cosmos-sdk/x/distribution/types"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

type validators struct {
	distr.StakingKeeper
	start *startCase
}

func (validators) ValidatorAddressCodec() address.Codec {
	return addr.NewBech32Codec("cosmosvaloper")
}

func (v validators) Validator(context.Context, sdk.ValAddress) (staking.ValidatorI, error) {
	if c := v.start; c != nil {
		return staking.Validator{Tokens: math.NewInt(c.tokens), DelegatorShares: math.LegacyMustNewDecFromStr(c.total)}, nil
	}
	return staking.Validator{Tokens: math.NewInt(10), DelegatorShares: math.LegacyNewDec(10)}, nil
}

func (v validators) Delegation(context.Context, sdk.AccAddress, sdk.ValAddress) (staking.DelegationI, error) {
	if c := v.start; c != nil {
		return staking.Delegation{Shares: math.LegacyMustNewDecFromStr(c.shares)}, nil
	}
	return staking.Delegation{Shares: math.LegacyNewDec(1)}, nil
}

type recording struct {
	store.KVStore
	*trace
}

func (r recording) OpenKVStore(context.Context) store.KVStore { return r }
func (r recording) Get(key []byte) ([]byte, error)            { return r.get(key), nil }
func (r recording) Set(key, value []byte) error {
	if err := r.failWrite(key); err != nil {
		return err
	}
	r.set(key, value)
	return nil
}
func (r recording) Delete(key []byte) error { r.remove(key); return nil }

func coins(value string) sdk.DecCoins {
	return sdk.DecCoins{{Denom: "uatom", Amount: math.LegacyMustNewDecFromStr(value)}}
}

func prepare(t *trace, c example) func() (string, uint64, error) {
	ctx := sdk.Context{}.WithBlockHeight(1)
	if c.start != nil {
		ctx = ctx.WithBlockHeight(c.start.height)
	}
	op := sdk.ValAddress(make([]byte, 20))
	v := staking.Validator{OperatorAddress: op.String(), Tokens: math.NewInt(c.tokens)}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(cdc, recording{trace: t}, accounts{}, nil, validators{start: c.start}, "fee_collector", "")
	var rewards sdk.DecCoins
	if c.rewards != "" {
		rewards = coins(c.rewards)
	}
	if c.tokens == 0 {
		initialPool := distr.FeePool{CommunityPool: coins("1.125")}
		left := distr.ValidatorOutstandingRewards{Rewards: coins("9.875")}
		check(k.FeePool.Set(ctx, initialPool))
		check(k.SetValidatorOutstandingRewards(ctx, op, left))
	}
	if err := k.SetValidatorCurrentRewards(ctx, op, distr.NewValidatorCurrentRewards(rewards, c.period)); err != nil {
		panic(err)
	}
	if c.refs == 0 && !c.acquire {
		got, err := k.GetValidatorHistoricalRewards(ctx, op, c.period-1)
		if err != nil || got.ReferenceCount != 0 || len(got.CumulativeRewardRatio) != 0 {
			panic("public historical reward lookup changed")
		}
	} else if err := k.SetValidatorHistoricalRewards(ctx, op, c.period-1, distr.NewValidatorHistoricalRewards(coins(c.prior), c.refs)); err != nil {
		panic(err)
	}
	return func() (string, uint64, error) {
		if c.acquire {
			if err := k.Hooks().AfterDelegationModified(ctx, sdk.AccAddress(make([]byte, 20)), op); err != nil {
				return "", 0, err
			}
			history, err := k.GetValidatorHistoricalRewards(ctx, op, c.period-1)
			if err != nil {
				return "", 0, err
			}
			return "", uint64(history.ReferenceCount), nil
		}
		period, err := k.IncrementValidatorPeriod(ctx, v)
		if err != nil {
			return "", 0, err
		}
		if period != c.period {
			panic(fmt.Sprintf("unexpected period %d", period))
		}
		history, err := k.GetValidatorHistoricalRewards(ctx, op, period)
		if err != nil {
			panic(err)
		}
		if history.ReferenceCount != 1 {
			panic("wrong initial reference count")
		}
		current, err := k.GetValidatorCurrentRewards(ctx, op)
		if err != nil {
			panic(err)
		}
		if c.tokens == 0 {
			pool, err := k.FeePool.Get(ctx)
			check(err)
			left, err := k.GetValidatorOutstandingRewardsCoins(ctx, op)
			check(err)
			t.pool, t.outstanding = pool.CommunityPool.String(), left.String()
		}
		if len(current.Rewards) != 0 {
			panic("unclaimed current rewards")
		}
		return history.CumulativeRewardRatio[0].Amount.String(), current.Period, nil
	}
}
