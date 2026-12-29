package main

import (
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	store "github.com/cosmos/cosmos-sdk/store/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/distribution/keeper"
	distr "github.com/cosmos/cosmos-sdk/x/distribution/types"
	"github.com/cosmos/cosmos-sdk/x/params/types"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

type validators struct {
	distr.StakingKeeper
	start *startCase
}

func (v validators) Validator(sdk.Context, sdk.ValAddress) staking.ValidatorI {
	if c := v.start; c != nil {
		return staking.Validator{Tokens: sdk.NewInt(c.tokens), DelegatorShares: sdk.MustNewDecFromStr(c.total)}
	}
	return staking.Validator{Tokens: sdk.NewInt(10), DelegatorShares: sdk.NewDec(10)}
}

func (v validators) Delegation(sdk.Context, sdk.AccAddress, sdk.ValAddress) staking.DelegationI {
	if c := v.start; c != nil {
		return staking.Delegation{Shares: sdk.MustNewDecFromStr(c.shares)}
	}
	return staking.Delegation{Shares: sdk.NewDec(1)}
}

type recording struct {
	store.KVStore
	*trace
}

func (r recording) Get(key []byte) []byte { return r.get(key) }
func (r recording) Set(key, value []byte) {
	if err := r.failWrite(key); err != nil {
		panic(err)
	}
	r.set(key, value)
}
func (r recording) Delete(key []byte) { r.remove(key) }

type stores struct {
	store.MultiStore
	kv        recording
	transient recording
}

// x/params writes an empty change marker under the same key in
// a separate transient store. Keep it distinct from the value.
func (s stores) GetKVStore(key store.StoreKey) store.KVStore {
	if _, ok := key.(*store.TransientStoreKey); ok {
		return s.transient
	}
	return s.kv
}

func coins(value string) sdk.DecCoins {
	return sdk.DecCoins{{Denom: "uatom", Amount: sdk.MustNewDecFromStr(value)}}
}

func prepare(t *trace, c example) func() (string, uint64, error) {
	ctx := sdk.Context{}.WithMultiStore(stores{kv: recording{trace: t}}).WithGasMeter(store.NewInfiniteGasMeter())
	if c.start != nil {
		ctx = ctx.WithBlockHeight(c.start.height)
	}
	op := sdk.ValAddress(make([]byte, 20))
	v := staking.Validator{OperatorAddress: op.String(), Tokens: sdk.NewInt(c.tokens)}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	key := store.NewKVStoreKey("distribution")
	ps := types.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("transient"), "distribution")
	k := keeper.NewKeeper(cdc, key, ps, accounts{}, nil, validators{start: c.start}, "fee_collector")
	var rewards sdk.DecCoins
	if c.rewards != "" {
		rewards = coins(c.rewards)
	}
	if c.tokens == 0 {
		initialPool := distr.FeePool{CommunityPool: coins("1.125")}
		left := distr.ValidatorOutstandingRewards{Rewards: coins("9.875")}
		k.SetFeePool(ctx, initialPool)
		k.SetValidatorOutstandingRewards(ctx, op, left)
	}
	k.SetValidatorCurrentRewards(ctx, op, distr.NewValidatorCurrentRewards(rewards, c.period))
	if c.refs == 0 && !c.acquire {
		got := k.GetValidatorHistoricalRewards(ctx, op, c.period-1)
		if got.ReferenceCount != 0 || len(got.CumulativeRewardRatio) != 0 {
			panic("public historical reward lookup changed")
		}
	} else {
		k.SetValidatorHistoricalRewards(ctx, op, c.period-1, distr.NewValidatorHistoricalRewards(coins(c.prior), c.refs))
	}
	return func() (string, uint64, error) {
		if c.acquire {
			if err := k.Hooks().AfterDelegationModified(ctx, sdk.AccAddress(make([]byte, 20)), op); err != nil {
				return "", 0, err
			}
			history := k.GetValidatorHistoricalRewards(ctx, op, c.period-1)
			return "", uint64(history.ReferenceCount), nil
		}
		period := k.IncrementValidatorPeriod(ctx, v)
		if period != c.period {
			panic("unexpected period")
		}
		history := k.GetValidatorHistoricalRewards(ctx, op, period)
		if history.ReferenceCount != 1 {
			panic("wrong initial reference count")
		}
		current := k.GetValidatorCurrentRewards(ctx, op)
		if c.tokens == 0 {
			t.pool = k.GetFeePool(ctx).CommunityPool.String()
			t.outstanding = k.GetValidatorOutstandingRewardsCoins(ctx, op).String()
		}
		if len(current.Rewards) != 0 {
			panic("unclaimed current rewards")
		}
		return history.CumulativeRewardRatio[0].Amount.String(), current.Period, nil
	}
}
