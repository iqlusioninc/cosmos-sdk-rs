package main

import (
	"context"

	"cosmossdk.io/core/address"
	"cosmossdk.io/core/store"
	"cosmossdk.io/log"
	"cosmossdk.io/math"
	"github.com/cosmos/cosmos-sdk/codec"
	addr "github.com/cosmos/cosmos-sdk/codec/address"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/distribution/keeper"
	distr "github.com/cosmos/cosmos-sdk/x/distribution/types"
	sk "github.com/cosmos/cosmos-sdk/x/staking/keeper"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

func (r recording) Has(k []byte) (bool, error) { return r.get(k) != nil, nil }
func (r recording) Iterator(start, end []byte) (store.Iterator, error) {
	return r.events(start, end), nil
}

func (accounts) AddressCodec() address.Codec                             { return addr.NewBech32Codec("cosmos") }
func (accounts) GetAccount(context.Context, sdk.AccAddress) sdk.AccountI { return nil }

type payoutBank struct {
	blocked bool
	record  *trace
	distr.BankKeeper
	paid sdk.Coins
}

func (b *payoutBank) BlockedAddr(sdk.AccAddress) bool { return b.blocked }
func (b *payoutBank) SendCoinsFromModuleToAccount(_ context.Context, sender string, to sdk.AccAddress, amount sdk.Coins) error {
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

func (s stakingView) Validator(context.Context, sdk.ValAddress) (staking.ValidatorI, error) {
	return s.val, nil
}
func (s stakingView) Delegation(context.Context, sdk.AccAddress, sdk.ValAddress) (staking.DelegationI, error) {
	return s.del, nil
}

func withdraw(c payoutCase) payout {
	t := &trace{data: make(map[string][]byte)}
	op := sdk.ValAddress(make([]byte, 20))
	owner := sdk.AccAddress(make([]byte, 20))
	one := math.LegacyOneDec()
	val := staking.Validator{OperatorAddress: op.String(), Tokens: math.NewInt(1), DelegatorShares: one}
	val.Commission.Rate = coins(c.rate)[0].Amount
	d := staking.Delegation{DelegatorAddress: owner.String(), ValidatorAddress: op.String(), Shares: one}
	bank := &payoutBank{}
	st := stakingView{val: val, del: d}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := sdk.Context{}.WithContext(context.Background()).WithBlockHeight(2).WithEventManager(sdk.NewEventManager()).WithLogger(log.NewNopLogger())
	k := keeper.NewKeeper(cdc, recording{trace: t}, accounts{}, bank, st, "fee_collector", "")
	check(k.FeePool.Set(ctx, distr.FeePool{}))
	check(k.SetValidatorCurrentRewards(ctx, op, distr.NewValidatorCurrentRewards(nil, 1)))
	check(k.SetValidatorHistoricalRewards(ctx, op, 0, distr.NewValidatorHistoricalRewards(nil, 2)))
	check(k.SetValidatorOutstandingRewards(ctx, op, distr.ValidatorOutstandingRewards{}))
	check(k.SetValidatorAccumulatedCommission(ctx, op, distr.ValidatorAccumulatedCommission{}))
	check(k.SetDelegatorStartingInfo(ctx, op, owner, distr.NewDelegatorStartingInfo(0, one, 1)))
	check(k.AllocateTokensToValidator(ctx, val, coins(c.amount)))
	comm, err := k.GetValidatorAccumulatedCommission(ctx, op)
	check(err)
	current, err := k.GetValidatorCurrentRewards(ctx, op)
	check(err)
	if c.cap != "" {
		check(k.SetValidatorOutstandingRewards(ctx, op, distr.ValidatorOutstandingRewards{Rewards: coins(c.cap)}))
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
	pool, err := k.FeePool.Get(ctx)
	check(err)
	left, err := k.GetValidatorOutstandingRewardsCoins(ctx, op)
	check(err)
	return payout{commission: comm.Commission.String(), shared: current.Rewards.String(), paid: paid.String(), sent: bank.paid.String(), remaining: left.String(), pool: pool.CommunityPool.String(), writes: t.writes}
}

func createValidator(op sdk.ValAddress) *trace {
	t := &trace{data: make(map[string][]byte)}
	st := stakingView{val: staking.Validator{OperatorAddress: op.String()}}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := sdk.Context{}.WithContext(context.Background()).WithBlockHeight(2).WithEventManager(sdk.NewEventManager()).WithLogger(log.NewNopLogger())
	k := keeper.NewKeeper(cdc, recording{trace: t}, accounts{}, nil, st, "fee_collector", "")
	check(k.Hooks().AfterValidatorCreated(ctx, op))
	return t
}

func removeValidator(earned, outstanding sdk.DecCoins, blocked bool) payout {
	t := &trace{data: make(map[string][]byte)}
	op := sdk.ValAddress(make([]byte, 20))
	bank := &payoutBank{record: t, blocked: blocked}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := sdk.Context{}.WithContext(context.Background()).WithBlockHeight(2).WithEventManager(sdk.NewEventManager()).WithLogger(log.NewNopLogger())
	k := keeper.NewKeeper(cdc, recording{trace: t}, accounts{}, bank, stakingView{}, "fee_collector", "")
	check(k.SetValidatorOutstandingRewards(ctx, op, distr.ValidatorOutstandingRewards{Rewards: outstanding}))
	check(k.SetValidatorAccumulatedCommission(ctx, op, distr.ValidatorAccumulatedCommission{Commission: earned}))
	check(k.SetValidatorCurrentRewards(ctx, op, distr.NewValidatorCurrentRewards(nil, 1)))
	check(k.SetValidatorHistoricalRewards(ctx, op, 0, distr.NewValidatorHistoricalRewards(nil, 2)))
	check(k.SetValidatorSlashEvent(ctx, op, 1, 1, distr.ValidatorSlashEvent{ValidatorPeriod: 1, Fraction: coins("0.25")[0].Amount}))
	check(k.FeePool.Set(ctx, distr.FeePool{}))
	t.writes = nil
	check(k.Hooks().AfterValidatorRemoved(ctx, nil, op))
	pool, err := k.FeePool.Get(ctx)
	check(err)
	return payout{sent: bank.paid.String(), pool: pool.CommunityPool.String(), writes: t.writes}
}

func withdrawCommission(earned, outstanding sdk.DecCoins) commissionResult {
	t := &trace{data: make(map[string][]byte)}
	op := sdk.ValAddress(make([]byte, 20))
	bank := &payoutBank{record: t}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := sdk.Context{}.WithContext(context.Background()).WithBlockHeight(2).WithEventManager(sdk.NewEventManager()).WithLogger(log.NewNopLogger())
	k := keeper.NewKeeper(cdc, recording{trace: t}, accounts{}, bank, stakingView{}, "fee_collector", "")
	check(k.SetValidatorOutstandingRewards(ctx, op, distr.ValidatorOutstandingRewards{Rewards: outstanding}))
	check(k.SetValidatorAccumulatedCommission(ctx, op, distr.ValidatorAccumulatedCommission{Commission: earned}))
	t.writes = nil
	paid, err := k.WithdrawValidatorCommission(ctx, op)
	status := commissionStatus(err)
	kept, err := k.GetValidatorAccumulatedCommission(ctx, op)
	check(err)
	left, err := k.GetValidatorOutstandingRewardsCoins(ctx, op)
	check(err)

	return commissionResult{status: status, paid: paid.String(), sent: bank.paid.String(), kept: kept.Commission.String(), left: left.String(), writes: t.writes}
}

// Use both SDK keepers so the missing-record semantics come from staking.
type stakingAccounts struct{ staking.AccountKeeper }

func (stakingAccounts) GetModuleAddress(string) sdk.AccAddress { return make([]byte, 20) }
func (stakingAccounts) AddressCodec() address.Codec            { return addr.NewBech32Codec("cosmos") }

func missingStake(t *trace, present bool) error {
	op := sdk.ValAddress(make([]byte, 20))
	owner := sdk.AccAddress(make([]byte, 20))
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())

	ctx := sdk.Context{}.WithContext(context.Background()).WithLogger(log.NewNopLogger())
	st := sk.NewKeeper(cdc, recording{trace: t}, stakingAccounts{}, nil, owner.String(), addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))
	if present {
		check(st.SetValidator(ctx, staking.Validator{OperatorAddress: op.String(), Tokens: math.NewInt(1), DelegatorShares: math.LegacyOneDec()}))
	}
	k := keeper.NewKeeper(cdc, recording{trace: t}, accounts{}, nil, st, "fee_collector", "")

	t.writes = nil
	t.reads = nil
	_, err := k.WithdrawDelegationRewards(ctx, owner, op)
	return err
}

func calculate(t *trace, c accrual) sdk.DecCoins {
	op := sdk.ValAddress(make([]byte, 20))
	owner := sdk.AccAddress(make([]byte, 20))
	one := math.LegacyOneDec()
	val := staking.Validator{OperatorAddress: op.String(), Tokens: math.NewInt(1), DelegatorShares: one}

	d := staking.Delegation{DelegatorAddress: owner.String(), ValidatorAddress: op.String(), Shares: coins(c.current)[0].Amount}
	bank := &payoutBank{}
	st := stakingView{val: val, del: d}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := sdk.Context{}.WithContext(context.Background()).WithBlockHeight(7).WithEventManager(sdk.NewEventManager()).WithLogger(log.NewNopLogger())
	k := keeper.NewKeeper(cdc, recording{trace: t}, accounts{}, bank, st, "fee_collector", "")

	check(k.SetDelegatorStartingInfo(ctx, op, owner, distr.NewDelegatorStartingInfo(2, coins(c.stake)[0].Amount, 2)))
	for i, r := range ratios {
		check(k.SetValidatorHistoricalRewards(ctx, op, uint64(i+2), distr.NewValidatorHistoricalRewards(coins(r), 2)))
	}
	for i, p := range c.periods {
		period := uint64(p - '0')
		slash := distr.ValidatorSlashEvent{ValidatorPeriod: period, Fraction: coins(c.fraction)[0].Amount}
		check(k.SetValidatorSlashEvent(ctx, op, uint64(i+2), period, slash))
	}
	t.periods = []string{}
	result, err := k.CalculateDelegationRewards(ctx, val, d, 6)
	check(err)
	return result
}

func prepareSlash(t *trace, op sdk.ValAddress, height int64, fraction string) func() error {
	st := stakingView{val: staking.Validator{OperatorAddress: op.String(), Tokens: math.NewInt(10)}}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := sdk.Context{}.WithContext(context.Background()).WithBlockHeight(height).WithEventManager(sdk.NewEventManager()).WithLogger(log.NewNopLogger())
	k := keeper.NewKeeper(cdc, recording{trace: t}, accounts{}, nil, st, "fee_collector", "")
	check(k.Hooks().AfterValidatorCreated(ctx, op))
	return func() error { return k.Hooks().BeforeValidatorSlashed(ctx, op, math.LegacyMustNewDecFromStr(fraction)) }
}
