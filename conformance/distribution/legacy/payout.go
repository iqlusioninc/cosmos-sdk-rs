package main

import (
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	store "github.com/cosmos/cosmos-sdk/store/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/distribution/keeper"
	distr "github.com/cosmos/cosmos-sdk/x/distribution/types"
	"github.com/cosmos/cosmos-sdk/x/params/types"
	sk "github.com/cosmos/cosmos-sdk/x/staking/keeper"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
	"github.com/tendermint/tendermint/libs/log"
)

func (r recording) Has(k []byte) bool                         { return r.get(k) != nil }
func (r recording) Iterator(start, end []byte) store.Iterator { return r.events(start, end) }

type payoutBank struct {
	blocked bool
	record  *trace
	distr.BankKeeper
	paid sdk.Coins
}

func (b *payoutBank) BlockedAddr(sdk.AccAddress) bool { return b.blocked }
func (b *payoutBank) SendCoinsFromModuleToAccount(_ sdk.Context, sender string, to sdk.AccAddress, amount sdk.Coins) error {
	if sender != "distribution" || !to.Equals(sdk.AccAddress(make([]byte, 20))) {
		panic("unexpected payout")
	}
	if b.record != nil {
		b.record.writes = append(b.record.writes, "send")
	}
	b.paid = b.paid.Add(amount...)
	return nil
}

type stakingView struct {
	validators
	val staking.Validator
	del staking.Delegation
}

func (s stakingView) Validator(sdk.Context, sdk.ValAddress) staking.ValidatorI { return s.val }
func (s stakingView) Delegation(sdk.Context, sdk.AccAddress, sdk.ValAddress) staking.DelegationI {
	return s.del
}

func withdraw(c payoutCase) payout {
	t := &trace{data: make(map[string][]byte)}
	op := sdk.ValAddress(make([]byte, 20))
	owner := sdk.AccAddress(make([]byte, 20))
	one := sdk.OneDec()
	val := staking.Validator{OperatorAddress: op.String(), Tokens: sdk.NewInt(1), DelegatorShares: one}
	val.Commission.Rate = coins(c.rate)[0].Amount
	d := staking.Delegation{DelegatorAddress: owner.String(), ValidatorAddress: op.String(), Shares: one}
	bank := &payoutBank{}
	st := stakingView{val: val, del: d}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := sdk.Context{}.WithBlockHeight(2).WithEventManager(sdk.NewEventManager()).WithLogger(log.NewNopLogger())
	ctx = ctx.WithMultiStore(stores{kv: recording{trace: t}}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("distribution")
	ps := types.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("transient"), "distribution")
	k := keeper.NewKeeper(cdc, key, ps, accounts{}, bank, st, "fee_collector")
	k.SetFeePool(ctx, distr.FeePool{})
	k.SetValidatorCurrentRewards(ctx, op, distr.NewValidatorCurrentRewards(nil, 1))
	k.SetValidatorHistoricalRewards(ctx, op, 0, distr.NewValidatorHistoricalRewards(nil, 2))
	k.SetValidatorOutstandingRewards(ctx, op, distr.ValidatorOutstandingRewards{})
	k.SetValidatorAccumulatedCommission(ctx, op, distr.ValidatorAccumulatedCommission{})
	k.SetDelegatorStartingInfo(ctx, op, owner, distr.NewDelegatorStartingInfo(0, one, 1))
	k.AllocateTokensToValidator(ctx, val, coins(c.amount))
	comm := k.GetValidatorAccumulatedCommission(ctx, op)
	current := k.GetValidatorCurrentRewards(ctx, op)
	if c.cap != "" {
		k.SetValidatorOutstandingRewards(ctx, op, distr.ValidatorOutstandingRewards{Rewards: coins(c.cap)})
	}
	t.writes = nil
	var paid sdk.Coins
	if c.hook {
		check(k.Hooks().BeforeDelegationSharesModified(ctx, owner, op))
	} else {
		result, err := k.WithdrawDelegationRewards(ctx, owner, op)
		check(err)
		paid = result
	}
	pool := k.GetFeePool(ctx)
	left := k.GetValidatorOutstandingRewardsCoins(ctx, op)
	return payout{commission: comm.Commission.String(), shared: current.Rewards.String(), paid: paid.String(), sent: bank.paid.String(), remaining: left.String(), pool: pool.CommunityPool.String(), writes: t.writes}
}

func createValidator(op sdk.ValAddress) *trace {
	t := &trace{data: make(map[string][]byte)}
	st := stakingView{val: staking.Validator{OperatorAddress: op.String()}}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := sdk.Context{}.WithBlockHeight(2).WithEventManager(sdk.NewEventManager()).WithLogger(log.NewNopLogger())
	ctx = ctx.WithMultiStore(stores{kv: recording{trace: t}}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("distribution")
	ps := types.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("transient"), "distribution")
	k := keeper.NewKeeper(cdc, key, ps, accounts{}, nil, st, "fee_collector")
	check(k.Hooks().AfterValidatorCreated(ctx, op))
	return t
}

func removeValidator(earned, outstanding sdk.DecCoins, blocked bool) payout {
	t := &trace{data: make(map[string][]byte)}
	op := sdk.ValAddress(make([]byte, 20))
	bank := &payoutBank{record: t, blocked: blocked}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := sdk.Context{}.WithBlockHeight(2).WithEventManager(sdk.NewEventManager()).WithLogger(log.NewNopLogger())
	ctx = ctx.WithMultiStore(stores{kv: recording{trace: t}}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("distribution")
	ps := types.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("transient"), "distribution")
	k := keeper.NewKeeper(cdc, key, ps, accounts{}, bank, stakingView{}, "fee_collector")
	k.SetValidatorOutstandingRewards(ctx, op, distr.ValidatorOutstandingRewards{Rewards: outstanding})
	k.SetValidatorAccumulatedCommission(ctx, op, distr.ValidatorAccumulatedCommission{Commission: earned})
	k.SetValidatorCurrentRewards(ctx, op, distr.NewValidatorCurrentRewards(nil, 1))
	k.SetValidatorHistoricalRewards(ctx, op, 0, distr.NewValidatorHistoricalRewards(nil, 2))
	k.SetValidatorSlashEvent(ctx, op, 1, 1, distr.ValidatorSlashEvent{ValidatorPeriod: 1, Fraction: coins("0.25")[0].Amount})
	k.SetFeePool(ctx, distr.FeePool{})
	t.writes = nil
	check(k.Hooks().AfterValidatorRemoved(ctx, nil, op))
	pool := k.GetFeePool(ctx)
	return payout{sent: bank.paid.String(), pool: pool.CommunityPool.String(), writes: t.writes}
}

func withdrawCommission(earned, outstanding sdk.DecCoins) commissionResult {
	t := &trace{data: make(map[string][]byte)}
	op := sdk.ValAddress(make([]byte, 20))
	bank := &payoutBank{record: t}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := sdk.Context{}.WithBlockHeight(2).WithEventManager(sdk.NewEventManager()).WithLogger(log.NewNopLogger())
	ctx = ctx.WithMultiStore(stores{kv: recording{trace: t}}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("distribution")
	ps := types.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("transient"), "distribution")
	k := keeper.NewKeeper(cdc, key, ps, accounts{}, bank, stakingView{}, "fee_collector")
	k.SetValidatorOutstandingRewards(ctx, op, distr.ValidatorOutstandingRewards{Rewards: outstanding})
	k.SetValidatorAccumulatedCommission(ctx, op, distr.ValidatorAccumulatedCommission{Commission: earned})
	t.writes = nil
	paid, err := k.WithdrawValidatorCommission(ctx, op)
	status := commissionStatus(err)
	kept := k.GetValidatorAccumulatedCommission(ctx, op)
	left := k.GetValidatorOutstandingRewardsCoins(ctx, op)

	return commissionResult{status: status, paid: paid.String(), sent: bank.paid.String(), kept: kept.Commission.String(), left: left.String(), writes: t.writes}
}

// Use both SDK keepers so the missing-record semantics come from staking.
type stakingAccounts struct{ staking.AccountKeeper }

func (stakingAccounts) GetModuleAddress(string) sdk.AccAddress { return make([]byte, 20) }

func missingStake(t *trace, present bool) error {
	op := sdk.ValAddress(make([]byte, 20))
	owner := sdk.AccAddress(make([]byte, 20))
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())

	ctx := sdk.Context{}.WithMultiStore(stores{kv: recording{trace: t}}).WithGasMeter(store.NewInfiniteGasMeter()).WithLogger(log.NewNopLogger())
	key := store.NewKVStoreKey("staking")
	st := sk.NewKeeper(cdc, key, stakingAccounts{}, nil, types.NewSubspace(cdc, codec.NewLegacyAmino(), key, nil, "staking"))
	if present {
		st.SetValidator(ctx, staking.Validator{OperatorAddress: op.String(), Tokens: sdk.NewInt(1), DelegatorShares: sdk.OneDec()})
	}
	dist := store.NewKVStoreKey("distribution")
	ps := types.NewSubspace(cdc, codec.NewLegacyAmino(), dist, store.NewTransientStoreKey("transient"), "distribution")
	k := keeper.NewKeeper(cdc, dist, ps, accounts{}, nil, st, "fee_collector")

	t.writes = nil
	t.reads = nil
	_, err := k.WithdrawDelegationRewards(ctx, owner, op)
	return err
}

func calculate(t *trace, c accrual) sdk.DecCoins {
	op := sdk.ValAddress(make([]byte, 20))
	owner := sdk.AccAddress(make([]byte, 20))
	one := sdk.OneDec()
	val := staking.Validator{OperatorAddress: op.String(), Tokens: sdk.NewInt(1), DelegatorShares: one}

	d := staking.Delegation{DelegatorAddress: owner.String(), ValidatorAddress: op.String(), Shares: coins(c.current)[0].Amount}
	bank := &payoutBank{}
	st := stakingView{val: val, del: d}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := sdk.Context{}.WithBlockHeight(7).WithEventManager(sdk.NewEventManager()).WithLogger(log.NewNopLogger())
	ctx = ctx.WithMultiStore(stores{kv: recording{trace: t}}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("distribution")
	ps := types.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("transient"), "distribution")
	k := keeper.NewKeeper(cdc, key, ps, accounts{}, bank, st, "fee_collector")

	k.SetDelegatorStartingInfo(ctx, op, owner, distr.NewDelegatorStartingInfo(2, coins(c.stake)[0].Amount, 2))
	for i, r := range ratios {
		k.SetValidatorHistoricalRewards(ctx, op, uint64(i+2), distr.NewValidatorHistoricalRewards(coins(r), 2))
	}
	for i, p := range c.periods {
		period := uint64(p - '0')
		slash := distr.ValidatorSlashEvent{ValidatorPeriod: period, Fraction: coins(c.fraction)[0].Amount}
		k.SetValidatorSlashEvent(ctx, op, uint64(i+2), period, slash)
	}
	t.periods = []string{}
	return k.CalculateDelegationRewards(ctx, val, d, 6)
}

func prepareSlash(t *trace, op sdk.ValAddress, height int64, fraction string) func() error {
	st := stakingView{val: staking.Validator{OperatorAddress: op.String(), Tokens: sdk.NewInt(10)}}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := sdk.Context{}.WithBlockHeight(height).WithEventManager(sdk.NewEventManager()).WithLogger(log.NewNopLogger())
	ctx = ctx.WithMultiStore(stores{kv: recording{trace: t}}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("distribution")
	ps := types.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("transient"), "distribution")
	k := keeper.NewKeeper(cdc, key, ps, accounts{}, nil, st, "fee_collector")
	check(k.Hooks().AfterValidatorCreated(ctx, op))
	return func() error { return k.Hooks().BeforeValidatorSlashed(ctx, op, sdk.MustNewDecFromStr(fraction)) }
}
