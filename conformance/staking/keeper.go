package main

import (
	"context"
	sdkerrors "cosmossdk.io/errors"
	"cosmossdk.io/log"
	"errors"
	"fmt"
	crypto "github.com/cosmos/cosmos-sdk/crypto/codec"
	slashing "github.com/cosmos/cosmos-sdk/x/slashing/keeper"
	slashtypes "github.com/cosmos/cosmos-sdk/x/slashing/types"
	"time"

	"cosmossdk.io/core/address"
	"cosmossdk.io/core/store"
	"cosmossdk.io/math"
	meterstore "cosmossdk.io/store/types"
	abci "github.com/cometbft/cometbft/abci/types"
	comet "github.com/cometbft/cometbft/proto/tendermint/types"
	"github.com/cosmos/cosmos-sdk/codec"
	addr "github.com/cosmos/cosmos-sdk/codec/address"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/crypto/keys/ed25519"
	sdk "github.com/cosmos/cosmos-sdk/types"
	slashingmodule "github.com/cosmos/cosmos-sdk/x/slashing"
	"github.com/cosmos/cosmos-sdk/x/staking/keeper"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

var number = math.NewInt
var abciError = sdkerrors.ABCIInfo
var decimal = math.LegacyMustNewDecFromStr

func (accounts) AddressCodec() address.Codec { return addr.NewBech32Codec("cosmos") }

type powers struct {
	values map[string][]byte
	store.Iterator
	keys [][]byte
	pos  int
}

var prefixEnd = meterstore.PrefixEndBytes

type memory struct {
	power           *powerTrace
	slashWrites     *[]string
	removals        *[]string
	completion      *[]string
	commissionReads *int
	bounds          *[]string
	checks          *[]string
	mutations       *[]string
	readTime        *bool
	trace           *[]string
	keys            [][]byte
	store.KVStore
	data   map[string][]byte
	writes *[]string
}

func (m memory) OpenKVStore(context.Context) store.KVStore { return m }
func (m memory) Get(key []byte) ([]byte, error)            { m.note("get", key); return m.data[string(key)], nil }
func (m memory) Set(key, value []byte) error               { m.record(key, value); return nil }

func check(v staking.Validator, d staking.Delegation, n int64) (math.LegacyDec, error) {
	ctx := sdk.Context{}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(cdc, memory{data: make(map[string][]byte)}, accounts{}, nil, owner.String(),
		addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))
	if err := k.SetValidator(ctx, v); err != nil {
		panic(err)
	}
	if err := k.SetDelegation(ctx, d); err != nil {
		panic(err)
	}
	return k.ValidateUnbondAmount(ctx, owner, operator, number(n))
}

func unbond() {
	var writes []string
	storeMemory := memory{data: make(map[string][]byte), writes: &writes}
	ctx := sdk.Context{}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(cdc, storeMemory, accounts{}, nil, owner.String(),
		addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))
	for _, q := range requests {
		writes = nil
		when := time.Unix(1720000000, q.nanos).UTC()
		ubd, err := k.SetUnbondingDelegationEntry(ctx, owner, val, q.height, when, number(q.amount))
		if err != nil {
			panic(err)
		}
		if err := k.InsertUBDQueue(ctx, ubd, when); err != nil {
			panic(err)
		}
		queue, err := k.GetUBDQueueTimeSlice(ctx, when)
		if err != nil {
			panic(err)
		}
		var entries []string
		for _, e := range ubd.Entries {
			entries = append(entries, fmt.Sprintf("%d:%d:%s:%s:%d", e.CreationHeight, e.CompletionTime.Nanosecond(), e.InitialBalance, e.Balance, e.UnbondingId))
		}
		emit(q, writes, entries, len(queue))
	}
}

func (m memory) Delete(key []byte) error { m.note("del", key); delete(m.data, string(key)); return nil }

func cancel(q request, v staking.Validator, u staking.UnbondingDelegation, msg staking.MsgCancelUnbondingDelegation) ([]staking.UnbondingDelegationEntry, error) {
	ctx := sdk.Context{}.WithBlockTime(deadline(q.nanos)).WithEventManager(sdk.NewEventManager())
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(cdc, memory{data: make(map[string][]byte)}, accounts{}, nil, owner.String(),
		addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))
	if err := k.SetParams(ctx, staking.DefaultParams()); err != nil {
		panic(err)
	}
	if err := k.SetValidator(ctx, v); err != nil {
		panic(err)
	}
	if err := k.SetUnbondingDelegation(ctx, u); err != nil {
		panic(err)
	}
	if _, err := keeper.NewMsgServerImpl(k).CancelUnbondingDelegation(ctx, &msg); err != nil {
		return nil, err
	}
	updated, err := k.GetUnbondingDelegation(ctx, owner, val)
	if err != nil && !errors.Is(err, staking.ErrNoUnbondingDelegation) {
		panic(err)
	}
	return updated.Entries, nil
}

func (m memory) Iterator(start, end []byte) (store.Iterator, error) { return m.last(start, end), nil }
func (m memory) track(height int64, keep uint32, validators []staking.Validator) {
	registry := codectypes.NewInterfaceRegistry()
	crypto.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	cfg := staking.DefaultParams()
	cfg.HistoricalEntries = keep
	ctx := sdk.Context{}.WithBlockHeight(height)

	k := keeper.NewKeeper(cdc, m, accounts{}, nil, owner.String(),
		addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))
	must(k.SetParams(ctx, cfg))
	for _, v := range validators {
		must(k.SetValidator(ctx, v))
	}
	must(k.TrackHistoricalInfo(ctx))
}

var meter = meterstore.NewInfiniteGasMeter

type bankContext = context.Context

func delegationKeeper(bank staking.BankKeeper, params *bool) (*keeper.Keeper, sdk.Context) {
	return measuredKeeper(bank, params, nil)
}

func measuredKeeper(bank staking.BankKeeper, params *bool, reads *int) (*keeper.Keeper, sdk.Context) {
	m := memory{data: make(map[string][]byte), readTime: params, commissionReads: reads}
	if trace, ok := bank.(*powerTrace); ok {
		m.power = trace
		trace.data = m.data
	}
	if b, ok := bank.(*entryBank); ok {
		m.removals = &b.steps
		b.data = m.data
	}
	if t, ok := bank.(*slashTrace); ok {
		m.slashWrites = &t.writes
	}
	if t, ok := bank.(*redelegationTrace); ok {
		m.slashWrites = &t.writes
	}
	registry := codectypes.NewInterfaceRegistry()
	crypto.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	ctx := sdk.Context{}.WithBlockTime(deadline(5)).WithBlockHeight(42).WithEventManager(sdk.NewEventManager())
	cfg := staking.DefaultParams()
	cfg.UnbondingTime = 4 * time.Hour
	k := keeper.NewKeeper(cdc, m, accounts{}, bank, owner.String(), addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))
	must(k.SetParams(ctx, cfg))
	return k, ctx
}

func afterUnbond(op sdk.ValAddress, v staking.Validator, d staking.Delegation, shares string) (staking.Validator, bool) {
	k, ctx := delegationKeeper(nil, new(bool))
	must(k.SetValidator(ctx, v))
	must(k.SetDelegation(ctx, d))
	_, err := k.Unbond(ctx, owner, op, decimal(shares))
	must(err)
	after, err := k.GetValidator(ctx, op)
	if errors.Is(err, staking.ErrNoValidatorFound) {
		return staking.Validator{}, false
	}
	must(err)
	return after, true
}

func moveShares(src, dst staking.Validator, d staking.Delegation, to sdk.ValAddress, shares string, params *bool) (time.Time, int64, error) {
	k, ctx := delegationKeeper(nil, params)
	must(k.SetValidator(ctx, src))
	must(k.SetValidator(ctx, dst))
	must(k.SetDelegation(ctx, d))
	end, err := k.BeginRedelegation(ctx, owner, val, to, decimal(shares))
	if err != nil || end.IsZero() {
		return end, 0, err
	}
	red, err := k.GetRedelegation(ctx, owner, val, to)
	must(err)
	if len(red.Entries) != 1 || !red.Entries[0].CompletionTime.Equal(end) {
		panic("missing redelegation entry")
	}
	return end, red.Entries[0].CreationHeight, nil
}

func (m memory) changeDelegation(record staking.Delegation) {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())

	ctx := sdk.Context{}
	k := keeper.NewKeeper(cdc, m, accounts{}, nil, owner.String(), addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))
	must(k.SetDelegation(ctx, record))
	must(k.RemoveDelegation(ctx, record))
}

func (m memory) changeRecords(u staking.UnbondingDelegation, r staking.Redelegation) {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())

	ctx := sdk.Context{}
	k := keeper.NewKeeper(cdc, m, accounts{}, nil, owner.String(), addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))
	must(k.SetUnbondingDelegation(ctx, u))
	must(k.SetRedelegation(ctx, r))
	must(k.RemoveUnbondingDelegation(ctx, u))
	must(k.RemoveRedelegation(ctx, r))
}

func (m memory) checkMove(q precondition) error {
	registry := codectypes.NewInterfaceRegistry()
	crypto.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	ctx := sdk.Context{}.WithBlockTime(deadline(5)).WithBlockHeight(42).WithEventManager(sdk.NewEventManager())
	cfg := staking.DefaultParams()
	cfg.MaxEntries = 2
	k := keeper.NewKeeper(cdc, m, accounts{}, nil, owner.String(), addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))
	must(k.SetParams(ctx, cfg))
	if q.haveSource {
		must(k.SetValidator(ctx, makeValidator(val, staking.Bonded)))
	}
	if q.haveDestination {
		must(k.SetValidator(ctx, makeValidator(destination, staking.Bonded)))
	}
	if q.entries > 0 {
		record := staking.Redelegation{DelegatorAddress: owner.String(),
			ValidatorSrcAddress: val.String(), ValidatorDstAddress: destination.String()}
		for i := 0; i < q.entries; i++ {
			record.Entries = append(record.Entries, staking.RedelegationEntry{
				CreationHeight: int64(i + 1), CompletionTime: deadline(24),
				InitialBalance: number(1), SharesDst: decimal("1"),
			})
		}
		must(k.SetRedelegation(ctx, record))
	}
	to := destination
	if q.same {
		to = val
	}
	*m.checks = []string{}
	_, err := k.BeginRedelegation(ctx, owner, val, to, decimal("1"))
	return err
}

func (m memory) observeQueues(t time.Time, height int64) {
	ctx := sdk.Context{}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(cdc, m, accounts{}, nil, owner.String(),
		addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))
	u, err := k.UBDQueueIterator(ctx, t)
	must(err)
	must(u.Close())
	r, err := k.RedelegationQueueIterator(ctx, t)
	must(err)
	must(r.Close())
	v, err := k.ValidatorQueueIterator(ctx, t, height)
	must(err)
	must(v.Close())
}

func checkUnbondingLimit(record *staking.UnbondingDelegation, limit uint32) (bool, bool) {
	var read bool
	k, ctx := delegationKeeper(nil, &read)
	cfg := staking.DefaultParams()
	cfg.MaxEntries = limit
	must(k.SetParams(ctx, cfg))
	if record != nil {
		must(k.SetUnbondingDelegation(ctx, *record))
	}
	read = false
	full, err := k.HasMaxUnbondingDelegationEntries(ctx, owner, val)
	must(err)
	return full, read
}

func commissionKeeper(reads *int) (*keeper.Keeper, sdk.Context) {
	k, ctx := measuredKeeper(nil, nil, reads)
	cfg := staking.DefaultParams()
	cfg.MinCommissionRate = decimal("0.04")
	must(k.SetParams(ctx, cfg))
	return k, ctx
}

// Exercise the real queue iterator and the per-address writes. Omit
// distribution hooks here so the trace isolates staking mutations.
func (m memory) finishQueue(batch string) {
	registry := codectypes.NewInterfaceRegistry()
	crypto.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	ctx := sdk.Context{}.WithBlockTime(deadline(24)).WithBlockHeight(7)
	k := keeper.NewKeeper(cdc, m, accounts{}, nil, owner.String(), addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))
	var addrs []string
	for i, kind := range batch {
		v := queuedValidator(i, kind)
		if kind != 'p' {
			v.UnbondingIds = []uint64{uint64(100 + i), uint64(10 + i)}
		}
		if kind == 'h' {
			v.UnbondingOnHoldRefCount = 1
		}
		must(k.SetValidator(ctx, v))
		addrs = append(addrs, v.OperatorAddress)
	}
	must(k.SetUnbondingValidatorsQueue(ctx, deadline(24), 7, addrs))
	*m.completion = []string{}
	must(k.UnbondAllMatureValidators(ctx))
	for i, kind := range batch {
		if kind == 'z' {
			continue
		}
		addr := queueAddress(i)
		got, err := k.GetValidator(ctx, addr)
		must(err)
		if got.IsUnbonding() != (kind == 'h') || (kind != 'h' && !got.IsUnbonded()) {
			panic("stored status")
		}
		if kind != 'p' && fmt.Sprint(got.UnbondingIds) != fmt.Sprintf("[%d %d]", 100+i, 10+i) {
			panic("stored unbonding IDs")
		}
	}
}

func (m memory) removeValidator(v staking.Validator, op sdk.ValAddress, present bool) error {
	registry := codectypes.NewInterfaceRegistry()
	crypto.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	ctx := sdk.Context{}.WithBlockTime(deadline(24)).WithBlockHeight(7)
	k := keeper.NewKeeper(cdc, m, accounts{}, nil, owner.String(), addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))
	if present {
		must(k.SetValidator(ctx, v))
	}
	*m.removals = nil
	return k.RemoveValidator(ctx, op)
}

type slashDecimal = math.LegacyDec

func applySlash(t *slashTrace, v staking.Validator, power int64, factor slashDecimal) string {
	k, ctx := delegationKeeper(t, nil)
	ctx = ctx.WithLogger(log.NewNopLogger())
	k.SetHooks(t)
	must(k.SetValidator(ctx, v))
	must(k.SetValidatorByConsAddr(ctx, v))
	cons, err := v.GetConsAddr()
	must(err)
	burned, err := k.Slash(ctx, cons, ctx.BlockHeight(), power, factor)
	must(err)
	return burned.String()
}

func historicalCharge(t *slashTrace, v staking.Validator, u staking.UnbondingDelegation, r staking.Redelegation, height, power int64, factor slashDecimal) string {
	k, ctx := delegationKeeper(t, nil)
	ctx = ctx.WithLogger(log.NewNopLogger())
	k.SetHooks(t)
	must(k.SetValidator(ctx, v))
	must(k.SetValidatorByConsAddr(ctx, v))
	must(k.SetUnbondingDelegation(ctx, u))
	must(k.SetRedelegation(ctx, r))
	t.writes = nil
	cons, err := v.GetConsAddr()
	must(err)
	burned, err := k.Slash(ctx, cons, height, power, factor)
	must(err)
	return burned.String()
}

func applyUnbondingSlash(t *slashTrace, u staking.UnbondingDelegation, height int64, factor slashDecimal, held bool) string {
	k, ctx := delegationKeeper(t, nil)
	if held {
		u.Entries[0].UnbondingOnHoldRefCount = 1
		u.Entries[1].UnbondingOnHoldRefCount = 2
	}
	total, err := k.SlashUnbondingDelegation(ctx, u, height, factor)
	must(err)
	return total.String()
}

func applyRedelegationSlash(t *redelegationTrace, dst staking.Validator, d staking.Delegation, r staking.Redelegation, u staking.UnbondingDelegation, height int64, factor slashDecimal, held bool) (string, staking.Validator) {
	k, ctx := delegationKeeper(t, nil)
	src := makeValidator(operator, staking.Bonded)

	if held {
		r.Entries[0].UnbondingOnHoldRefCount = 2
		u.Entries[1].UnbondingOnHoldRefCount = 1
	}
	must(k.SetValidator(ctx, dst))
	if d.Shares.IsPositive() {
		must(k.SetDelegation(ctx, d))
	}
	must(k.SetUnbondingDelegation(ctx, u))
	t.writes = nil
	total, err := k.SlashRedelegation(ctx, src, r, height, factor)
	must(err)
	after, err := k.GetValidator(ctx, val)
	must(err)
	return total.String(), after
}

func setIdentity(u *staking.UnbondingDelegationEntry, r *staking.RedelegationEntry, id uint64, held bool) {
	u.UnbondingId = id
	r.UnbondingId = id
	if held {
		u.UnbondingOnHoldRefCount = 1
		r.UnbondingOnHoldRefCount = 1
	}
}
func seedEntries(k *keeper.Keeper, ctx sdk.Context, u staking.UnbondingDelegation, r staking.Redelegation) {
	must(k.SetUnbondingDelegation(ctx, u))
	must(k.SetRedelegation(ctx, r))
}

func (m memory) ReverseIterator(start, end []byte) (store.Iterator, error) {
	return m.ranked(start, end, true), nil
}
func seedPower(k *keeper.Keeper, ctx sdk.Context, v staking.Validator, op sdk.ValAddress, prior int64) {
	must(k.SetValidator(ctx, v))
	must(k.SetValidatorByPowerIndex(ctx, v))
	if prior >= 0 {
		must(k.SetLastValidatorPower(ctx, op, prior))
	}
}

func (m memory) bondSigningInfo(height int64, cons sdk.ConsAddress) {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())

	ctx := sdk.Context{}.WithBlockHeight(height)
	k := slashing.NewKeeper(cdc, codec.NewLegacyAmino(), m, nil, owner.String())

	must(k.Hooks().AfterValidatorBonded(ctx, cons, operator))
}

func (m memory) dequeue(v staking.Validator, batch []string) ([]string, error) {
	registry := codectypes.NewInterfaceRegistry()
	crypto.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	ctx := sdk.Context{}.WithBlockTime(deadline(24)).WithBlockHeight(7)
	k := keeper.NewKeeper(cdc, m, accounts{}, nil, owner.String(), addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))

	must(k.SetUnbondingValidatorsQueue(ctx, v.UnbondingTime, v.UnbondingHeight, batch))
	if err := k.DeleteValidatorQueue(ctx, v); err != nil {
		return nil, err
	}
	return k.GetUnbondingValidators(ctx, v.UnbondingTime, v.UnbondingHeight)
}

func (p *penalties) IsValidatorJailed(context.Context, sdk.ConsAddress) (bool, error) {
	return p.jailed, nil
}
func (*penalties) ValidatorByConsAddr(context.Context, sdk.ConsAddress) (staking.ValidatorI, error) {
	return staking.Validator{Status: staking.Bonded}, nil
}
func (p *penalties) SlashWithInfractionReason(_ context.Context, _ sdk.ConsAddress, height, power int64, _ math.LegacyDec, reason staking.Infraction) (math.Int, error) {
	if power != 10 || reason != staking.Infraction_INFRACTION_DOWNTIME {
		panic("unexpected slash")
	}
	p.distributed = height
	p.calls += "S"
	if p.failure == "slash" {
		return math.Int{}, errors.New("slash")
	}
	return number(1), nil
}

var penaltyFailures = []string{"ok", "slash", "jail"}

func (p *penalties) Jail(context.Context, sdk.ConsAddress) error {
	p.calls += "J"
	if p.failure == "jail" {
		return errors.New("jail")
	}
	p.jailed = true
	return nil
}

func (m memory) signatures(st *penalties, pub *ed25519.PubKey, votes string) error {
	ctx := sdk.Context{}.WithLogger(log.NewNopLogger()).WithEventManager(sdk.NewEventManager()).WithGasMeter(meterstore.NewInfiniteGasMeter())
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := slashing.NewKeeper(cdc, codec.NewLegacyAmino(), m, st, owner.String())
	must(k.SetParams(ctx, penaltyParams()))
	for i, v := range votes {
		h := 5 + int64(i)
		flag := comet.BlockIDFlagCommit
		if v == 'm' {
			flag = comet.BlockIDFlagAbsent
		}
		block := ctx.WithBlockHeight(h).WithBlockTime(time.Unix(1700000000+h, 123456789).UTC())
		// BeginBlocker dispatches to HandleValidatorSignatureWithParams on
		// Osmosis. Its convenience wrapper discards the returned error.
		block = block.WithVoteInfos([]abci.VoteInfo{{
			Validator:   abci.Validator{Address: pub.Address(), Power: 10},
			BlockIdFlag: flag,
		}})
		if err := slashingmodule.BeginBlocker(block, k); err != nil {
			return err
		}
		if st.jailed {
			break
		}
	}
	return nil
}

func (m memory) checkSlashing(p slashtypes.Params) string {
	if err := p.Validate(); err != nil {
		return err.Error()
	}
	ctx := sdk.Context{}.WithLogger(log.NewNopLogger()).WithGasMeter(meterstore.NewInfiniteGasMeter())
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := slashing.NewKeeper(cdc, codec.NewLegacyAmino(), m, &penalties{}, owner.String())
	must(k.SetParams(ctx, p))
	minimum, err := k.MinSignedPerWindow(ctx)
	must(err)
	return fmt.Sprint(minimum)
}

func tryUnjail(v staking.Validator, d staking.Delegation, delegated, exists bool, now time.Time, cons sdk.ConsAddress, info *slashtypes.ValidatorSigningInfo) error {
	k, ctx := delegationKeeper(nil, new(bool))
	ctx = ctx.WithBlockTime(now).WithLogger(log.NewNopLogger()).WithGasMeter(meterstore.NewInfiniteGasMeter())
	if exists {
		must(k.SetValidator(ctx, v))
		must(k.SetValidatorByConsAddr(ctx, v))
	}
	if delegated {
		must(k.SetDelegation(ctx, d))
	}
	m := memory{data: make(map[string][]byte)}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	sk := slashing.NewKeeper(cdc, codec.NewLegacyAmino(), m, k, owner.String())
	if info != nil {
		must(sk.SetValidatorSigningInfo(ctx, cons, *info))
	}
	err := sk.Unjail(ctx, operator)
	if err == nil {
		after, err := k.GetValidator(ctx, operator)
		must(err)
		if after.Jailed {
			panic("successful unjail did not release validator")
		}
	}
	return err
}

func tryEdit(v staking.Validator, msg staking.MsgEditValidator) (int, error) {
	var reads int
	k, ctx := commissionKeeper(&reads)
	ctx = ctx.WithLogger(log.NewNopLogger()).WithGasMeter(meterstore.NewInfiniteGasMeter())
	v.Commission.UpdateTime = ctx.BlockTime().Add(-24 * time.Hour)
	must(k.SetValidator(ctx, v))
	reads = 0
	_, err := keeper.NewMsgServerImpl(k).EditValidator(ctx, &msg)
	return reads, err
}

func tryCreate(v staking.Validator, msg staking.MsgCreateValidator) (int, error) {
	var reads int
	k, ctx := commissionKeeper(&reads)
	ctx = ctx.WithLogger(log.NewNopLogger()).WithGasMeter(meterstore.NewInfiniteGasMeter())
	must(k.SetValidator(ctx, v))
	reads = 0
	_, err := keeper.NewMsgServerImpl(k).CreateValidator(ctx, &msg)
	return reads, err
}
