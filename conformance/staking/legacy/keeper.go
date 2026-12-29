package main

import (
	"fmt"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	crypto "github.com/cosmos/cosmos-sdk/crypto/codec"
	"github.com/cosmos/cosmos-sdk/crypto/keys/ed25519"
	store "github.com/cosmos/cosmos-sdk/store/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	sdkerrors "github.com/cosmos/cosmos-sdk/types/errors"
	params "github.com/cosmos/cosmos-sdk/x/params/types"
	slashing "github.com/cosmos/cosmos-sdk/x/slashing/keeper"
	slashtypes "github.com/cosmos/cosmos-sdk/x/slashing/types"
	"github.com/cosmos/cosmos-sdk/x/staking/keeper"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
	"github.com/tendermint/tendermint/libs/log"
	"reflect"
	"time"
)

var number = sdk.NewInt
var abciError = sdkerrors.ABCIInfo
var decimal = sdk.MustNewDecFromStr

type powers struct {
	values map[string][]byte
	store.Iterator
	keys [][]byte
	pos  int
}

var prefixEnd = store.PrefixEndBytes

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

func (m memory) Get(key []byte) []byte { m.note("get", key); return m.data[string(key)] }
func (m memory) Set(key, value []byte) { m.record(key, value) }

type stores struct {
	store.MultiStore
	kv        memory
	transient memory
}

func (s stores) GetKVStore(key store.StoreKey) store.KVStore {
	// x/params marks changed keys in the transient store with empty values.
	if _, ok := key.(*store.TransientStoreKey); ok {
		return s.transient
	}
	return s.kv
}

func check(v staking.Validator, d staking.Delegation, n int64) (sdk.Dec, error) {
	ctx := sdk.Context{}.WithMultiStore(stores{kv: memory{data: make(map[string][]byte)}}).WithGasMeter(store.NewInfiniteGasMeter())
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	key := store.NewKVStoreKey("staking")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, nil, "staking")
	k := keeper.NewKeeper(cdc, key, accounts{}, nil, ps)
	k.SetValidator(ctx, v)
	k.SetDelegation(ctx, d)
	return k.ValidateUnbondAmount(ctx, owner, operator, number(n))
}

func unbond() {
	var writes []string
	storeMemory := memory{data: make(map[string][]byte), writes: &writes}
	ctx := sdk.Context{}.WithMultiStore(stores{kv: storeMemory}).WithGasMeter(store.NewInfiniteGasMeter())
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	key := store.NewKVStoreKey("staking")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, nil, "staking")
	k := keeper.NewKeeper(cdc, key, accounts{}, nil, ps)
	for _, q := range requests {
		writes = nil
		when := time.Unix(1720000000, q.nanos).UTC()
		ubd := k.SetUnbondingDelegationEntry(ctx, owner, val, q.height, when, number(q.amount))
		k.InsertUBDQueue(ctx, ubd, when)
		queue := k.GetUBDQueueTimeSlice(ctx, when)
		var entries []string
		for _, e := range ubd.Entries {
			entries = append(entries, fmt.Sprintf("%d:%d:%s:%s:%d", e.CreationHeight, e.CompletionTime.Nanosecond(), e.InitialBalance, e.Balance, 0))
		}
		emit(q, writes, entries, len(queue))
	}
}

func (m memory) Delete(key []byte)   { m.note("del", key); delete(m.data, string(key)) }
func (m memory) Has(key []byte) bool { _, ok := m.data[string(key)]; return ok }

func cancel(q request, v staking.Validator, u staking.UnbondingDelegation, msg staking.MsgCancelUnbondingDelegation) ([]staking.UnbondingDelegationEntry, error) {
	ctx := sdk.Context{}.WithMultiStore(stores{kv: memory{data: make(map[string][]byte)}, transient: memory{data: make(map[string][]byte)}}).WithGasMeter(store.NewInfiniteGasMeter())
	ctx = ctx.WithBlockTime(deadline(q.nanos)).WithEventManager(sdk.NewEventManager())
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	key := store.NewKVStoreKey("staking")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("t"), "staking")
	k := keeper.NewKeeper(cdc, key, accounts{}, nil, ps)
	k.SetParams(ctx, staking.DefaultParams())
	k.SetValidator(ctx, v)
	k.SetUnbondingDelegation(ctx, u)
	if _, err := keeper.NewMsgServerImpl(k).CancelUnbondingDelegation(sdk.WrapSDKContext(ctx), &msg); err != nil {
		return nil, err
	}
	updated, _ := k.GetUnbondingDelegation(ctx, owner, val)
	return updated.Entries, nil
}

func (m memory) Iterator(start, end []byte) store.Iterator { return m.last(start, end) }
func (m memory) track(height int64, keep uint32, validators []staking.Validator) {
	registry := codectypes.NewInterfaceRegistry()
	crypto.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	cfg := staking.DefaultParams()
	cfg.HistoricalEntries = keep
	ctx := sdk.Context{}.WithBlockHeight(height)

	ctx = ctx.WithMultiStore(stores{kv: m, transient: memory{data: make(map[string][]byte)}}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("staking")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("t"), "staking")
	k := keeper.NewKeeper(cdc, key, accounts{}, nil, ps)
	k.SetParams(ctx, cfg)
	for _, v := range validators {
		k.SetValidator(ctx, v)
	}
	k.TrackHistoricalInfo(ctx)
}

var meter = store.NewInfiniteGasMeter

type bankContext = sdk.Context

func delegationKeeper(bank staking.BankKeeper, read *bool) (*keeper.Keeper, sdk.Context) {
	return measuredKeeper(bank, read, nil)
}

func measuredKeeper(bank staking.BankKeeper, read *bool, reads *int) (*keeper.Keeper, sdk.Context) {
	m := memory{data: make(map[string][]byte), readTime: read, commissionReads: reads}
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
	ctx = ctx.WithMultiStore(stores{kv: m, transient: memory{data: make(map[string][]byte)}}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("staking")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("t"), "staking")
	k := keeper.NewKeeper(cdc, key, accounts{}, bank, ps)
	k.SetParams(ctx, cfg)
	return &k, ctx
}

func afterUnbond(op sdk.ValAddress, v staking.Validator, d staking.Delegation, shares string) (staking.Validator, bool) {
	k, ctx := delegationKeeper(nil, new(bool))
	k.SetValidator(ctx, v)
	k.SetDelegation(ctx, d)
	_, err := k.Unbond(ctx, owner, op, decimal(shares))
	must(err)
	return k.GetValidator(ctx, op)
}

func moveShares(src, dst staking.Validator, d staking.Delegation, to sdk.ValAddress, shares string, read *bool) (time.Time, int64, error) {
	k, ctx := delegationKeeper(nil, read)
	k.SetValidator(ctx, src)
	k.SetValidator(ctx, dst)
	k.SetDelegation(ctx, d)
	end, err := k.BeginRedelegation(ctx, owner, val, to, decimal(shares))
	if err != nil || end.IsZero() {
		return end, 0, err
	}
	red, _ := k.GetRedelegation(ctx, owner, val, to)
	if len(red.Entries) != 1 || !red.Entries[0].CompletionTime.Equal(end) {
		panic("missing redelegation entry")
	}
	return end, red.Entries[0].CreationHeight, nil
}

func (m memory) changeDelegation(record staking.Delegation) {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())

	ctx := sdk.Context{}.WithMultiStore(stores{kv: m}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("staking")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, nil, "staking")
	k := keeper.NewKeeper(cdc, key, accounts{}, nil, ps)
	k.SetDelegation(ctx, record)
	must(k.RemoveDelegation(ctx, record))
}

func (m memory) changeRecords(u staking.UnbondingDelegation, r staking.Redelegation) {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())

	ctx := sdk.Context{}.WithMultiStore(stores{kv: m}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("staking")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, nil, "staking")
	k := keeper.NewKeeper(cdc, key, accounts{}, nil, ps)
	k.SetUnbondingDelegation(ctx, u)
	k.SetRedelegation(ctx, r)
	k.RemoveUnbondingDelegation(ctx, u)
	k.RemoveRedelegation(ctx, r)
}

func (m memory) checkMove(q precondition) error {
	registry := codectypes.NewInterfaceRegistry()
	crypto.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	ctx := sdk.Context{}.WithBlockTime(deadline(5)).WithBlockHeight(42).WithEventManager(sdk.NewEventManager())
	cfg := staking.DefaultParams()
	cfg.MaxEntries = 2
	ctx = ctx.WithMultiStore(stores{kv: m, transient: memory{data: make(map[string][]byte)}}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("staking")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("t"), "staking")
	k := keeper.NewKeeper(cdc, key, accounts{}, nil, ps)
	k.SetParams(ctx, cfg)
	if q.haveSource {
		k.SetValidator(ctx, makeValidator(val, staking.Bonded))
	}
	if q.haveDestination {
		k.SetValidator(ctx, makeValidator(destination, staking.Bonded))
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
		k.SetRedelegation(ctx, record)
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
	ctx := sdk.Context{}.WithMultiStore(stores{kv: m}).WithGasMeter(store.NewInfiniteGasMeter())
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	key := store.NewKVStoreKey("staking")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, nil, "staking")
	k := keeper.NewKeeper(cdc, key, accounts{}, nil, ps)
	must(k.UBDQueueIterator(ctx, t).Close())
	must(k.RedelegationQueueIterator(ctx, t).Close())
	must(k.ValidatorQueueIterator(ctx, t, height).Close())
}

func checkUnbondingLimit(record *staking.UnbondingDelegation, limit uint32) (bool, bool) {
	var read bool
	k, ctx := delegationKeeper(nil, &read)
	cfg := staking.DefaultParams()
	cfg.MaxEntries = limit
	k.SetParams(ctx, cfg)
	if record != nil {
		k.SetUnbondingDelegation(ctx, *record)
	}
	read = false
	full := k.HasMaxUnbondingDelegationEntries(ctx, owner, val)
	return full, read
}

func commissionKeeper(reads *int) (*keeper.Keeper, sdk.Context) {
	k, ctx := measuredKeeper(nil, nil, reads)
	cfg := staking.DefaultParams()
	cfg.MinCommissionRate = decimal("0.04")
	k.SetParams(ctx, cfg)
	return k, ctx
}

func (m memory) finishQueue(batch string) {
	registry := codectypes.NewInterfaceRegistry()
	crypto.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	ctx := sdk.Context{}.WithBlockTime(deadline(24)).WithBlockHeight(7)
	ctx = ctx.WithMultiStore(stores{kv: m, transient: memory{data: make(map[string][]byte)}}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("staking")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("t"), "staking")
	k := keeper.NewKeeper(cdc, key, accounts{}, nil, ps)
	var addrs []string
	for i, kind := range batch {
		v := queuedValidator(i, kind)
		k.SetValidator(ctx, v)
		addrs = append(addrs, v.OperatorAddress)
	}
	k.SetUnbondingValidatorsQueue(ctx, deadline(24), 7, addrs)
	*m.completion = []string{}
	k.UnbondAllMatureValidators(ctx)
	for i, kind := range batch {
		if kind == 'z' {
			continue
		}
		got, found := k.GetValidator(ctx, queueAddress(i))
		if !found || !got.IsUnbonded() {
			panic("stored status")
		}
	}
}

func (m memory) removeValidator(v staking.Validator, op sdk.ValAddress, present bool) error {
	registry := codectypes.NewInterfaceRegistry()
	crypto.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	ctx := sdk.Context{}.WithBlockTime(deadline(24)).WithBlockHeight(7)
	ctx = ctx.WithMultiStore(stores{kv: m, transient: memory{data: make(map[string][]byte)}}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("staking")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("t"), "staking")
	k := keeper.NewKeeper(cdc, key, accounts{}, nil, ps)
	if present {
		k.SetValidator(ctx, v)
	}
	*m.removals = nil
	k.RemoveValidator(ctx, op)
	return nil
}

type slashDecimal = sdk.Dec

func applySlash(t *slashTrace, v staking.Validator, power int64, factor slashDecimal) string {
	k, ctx := delegationKeeper(t, nil)
	ctx = ctx.WithLogger(log.NewNopLogger())
	k.SetHooks(t)
	k.SetValidator(ctx, v)
	must(k.SetValidatorByConsAddr(ctx, v))
	cons, err := v.GetConsAddr()
	must(err)
	return k.Slash(ctx, cons, ctx.BlockHeight(), power, factor).String()
}

func historicalCharge(t *slashTrace, v staking.Validator, u staking.UnbondingDelegation, r staking.Redelegation, height, power int64, factor slashDecimal) string {
	k, ctx := delegationKeeper(t, nil)
	ctx = ctx.WithLogger(log.NewNopLogger())
	k.SetHooks(t)
	k.SetValidator(ctx, v)
	must(k.SetValidatorByConsAddr(ctx, v))
	k.SetUnbondingDelegation(ctx, u)
	k.SetRedelegation(ctx, r)
	t.writes = nil
	cons, err := v.GetConsAddr()
	must(err)
	return k.Slash(ctx, cons, height, power, factor).String()
}

func applyUnbondingSlash(t *slashTrace, u staking.UnbondingDelegation, height int64, factor slashDecimal, _ bool) string {
	k, ctx := delegationKeeper(t, nil)
	return k.SlashUnbondingDelegation(ctx, u, height, factor).String()
}

func applyRedelegationSlash(t *redelegationTrace, dst staking.Validator, d staking.Delegation, r staking.Redelegation, u staking.UnbondingDelegation, height int64, factor slashDecimal, held bool) (string, staking.Validator) {
	k, ctx := delegationKeeper(t, nil)
	src := makeValidator(operator, staking.Bonded)

	k.SetValidator(ctx, dst)
	if d.Shares.IsPositive() {
		k.SetDelegation(ctx, d)
	}
	k.SetUnbondingDelegation(ctx, u)
	t.writes = nil
	total := k.SlashRedelegation(ctx, src, r, height, factor)
	after, ok := k.GetValidator(ctx, val)
	if !ok {
		panic("missing destination")
	}
	return total.String(), after
}

// SDK 0.46 stores neither the hold counter nor the ID.
func setIdentity(_ *staking.UnbondingDelegationEntry, _ *staking.RedelegationEntry, _ uint64, _ bool) {
}

func seedEntries(k *keeper.Keeper, ctx sdk.Context, u staking.UnbondingDelegation, r staking.Redelegation) {
	k.SetUnbondingDelegation(ctx, u)
	k.SetRedelegation(ctx, r)
}

func (m memory) ReverseIterator(start, end []byte) store.Iterator { return m.ranked(start, end, true) }
func seedPower(k *keeper.Keeper, ctx sdk.Context, v staking.Validator, op sdk.ValAddress, prior int64) {
	k.SetValidator(ctx, v)
	k.SetValidatorByPowerIndex(ctx, v)
	if prior >= 0 {
		k.SetLastValidatorPower(ctx, op, prior)
	}
}

func (m memory) bondSigningInfo(height int64, cons sdk.ConsAddress) {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())

	ctx := sdk.Context{}.WithBlockHeight(height).WithMultiStore(stores{kv: m}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("slashing")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, nil, "slashing")
	k := slashing.NewKeeper(cdc, key, nil, ps)

	must(k.Hooks().AfterValidatorBonded(ctx, cons, operator))
}

func (m memory) dequeue(v staking.Validator, batch []string) ([]string, error) {
	registry := codectypes.NewInterfaceRegistry()
	crypto.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	ctx := sdk.Context{}.WithBlockTime(deadline(24)).WithBlockHeight(7)
	ctx = ctx.WithMultiStore(stores{kv: m, transient: memory{data: make(map[string][]byte)}}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("staking")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("t"), "staking")
	k := keeper.NewKeeper(cdc, key, accounts{}, nil, ps)

	k.SetUnbondingValidatorsQueue(ctx, v.UnbondingTime, v.UnbondingHeight, batch)
	k.DeleteValidatorQueue(ctx, v)
	return k.GetUnbondingValidators(ctx, v.UnbondingTime, v.UnbondingHeight), nil
}

func (*penalties) ValidatorByConsAddr(sdk.Context, sdk.ConsAddress) staking.ValidatorI {
	return staking.Validator{Status: staking.Bonded}
}
func (p *penalties) Slash(_ sdk.Context, _ sdk.ConsAddress, height, power int64, _ sdk.Dec) sdk.Int {
	if power != 10 {
		panic("unexpected power")
	}
	p.distributed = height
	p.calls += "S"
	return number(1)
}

// Legacy Slash and Jail have no error return.
var penaltyFailures = []string{"ok"}

func (p *penalties) Jail(sdk.Context, sdk.ConsAddress) { p.calls += "J"; p.jailed = true }

func (m memory) signatures(st *penalties, pub *ed25519.PubKey, votes string) error {
	registry := codectypes.NewInterfaceRegistry()
	crypto.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	ctx := sdk.Context{}.WithLogger(log.NewNopLogger()).WithEventManager(sdk.NewEventManager()).WithMultiStore(stores{kv: m, transient: memory{data: make(map[string][]byte)}}).WithGasMeter(store.NewInfiniteGasMeter())
	key := store.NewKVStoreKey("slashing")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("params"), "slashing")
	k := slashing.NewKeeper(cdc, key, st, ps)
	k.SetParams(ctx, penaltyParams())
	must(k.AddPubkey(ctx, pub))
	for i, v := range votes {
		h := 5 + int64(i)
		block := ctx.WithBlockHeight(h).WithBlockTime(time.Unix(1700000000+h, 123456789).UTC())
		k.HandleValidatorSignature(block, pub.Address(), 10, v == 's')
		if st.jailed {
			break
		}
	}
	return nil
}

// The legacy subspace validates concrete values in ParamSetPairs order.
func (m memory) checkSlashing(p slashtypes.Params) string {
	for _, pair := range p.ParamSetPairs() {
		if err := pair.ValidatorFn(reflect.ValueOf(pair.Value).Elem().Interface()); err != nil {
			return err.Error()
		}
	}
	ctx := sdk.Context{}.WithLogger(log.NewNopLogger()).WithMultiStore(stores{kv: m, transient: memory{data: make(map[string][]byte)}}).WithGasMeter(store.NewInfiniteGasMeter())
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	key := store.NewKVStoreKey("slashing")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("params"), "slashing")
	k := slashing.NewKeeper(cdc, key, &penalties{}, ps)
	k.SetParams(ctx, p)
	return fmt.Sprint(k.MinSignedPerWindow(ctx))
}

func tryUnjail(v staking.Validator, d staking.Delegation, delegated, exists bool, now time.Time, cons sdk.ConsAddress, info *slashtypes.ValidatorSigningInfo) error {
	k, ctx := delegationKeeper(nil, new(bool))
	ctx = ctx.WithBlockTime(now).WithLogger(log.NewNopLogger())
	if exists {
		k.SetValidator(ctx, v)
		must(k.SetValidatorByConsAddr(ctx, v))
	}
	if delegated {
		k.SetDelegation(ctx, d)
	}
	key := store.NewKVStoreKey("slashing")
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("params"), "slashing")
	sk := slashing.NewKeeper(cdc, key, k, ps)
	if info != nil {
		sk.SetValidatorSigningInfo(ctx, cons, *info)
	}
	err := sk.Unjail(ctx, operator)
	if err == nil {
		after, ok := k.GetValidator(ctx, operator)
		if !ok || after.Jailed {
			panic("successful unjail did not release validator")
		}
	}
	return err
}

func tryEdit(v staking.Validator, msg staking.MsgEditValidator) (int, error) {
	if err := msg.ValidateBasic(); err != nil {
		return 0, err
	}
	var reads int
	k, ctx := commissionKeeper(&reads)
	ctx = ctx.WithLogger(log.NewNopLogger())
	v.Commission.UpdateTime = ctx.BlockTime().Add(-24 * time.Hour)
	k.SetValidator(ctx, v)
	reads = 0
	_, err := keeper.NewMsgServerImpl(*k).EditValidator(sdk.WrapSDKContext(ctx), &msg)
	return reads, err
}

func tryCreate(v staking.Validator, msg staking.MsgCreateValidator) (int, error) {
	if err := msg.ValidateBasic(); err != nil {
		return 0, err
	}
	var reads int
	k, ctx := commissionKeeper(&reads)
	ctx = ctx.WithLogger(log.NewNopLogger())
	k.SetValidator(ctx, v)
	reads = 0
	_, err := keeper.NewMsgServerImpl(*k).CreateValidator(sdk.WrapSDKContext(ctx), &msg)
	return reads, err
}
