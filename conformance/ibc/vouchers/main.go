// Drive the real transfer keeper and capture its trace and bank records.
// A saved history row makes any unexpected rewrite observable.
package main

import (
	"bytes"
	"context"
	"fmt"
	"strings"

	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
	transfer "github.com/cosmos/ibc-go/v8/modules/apps/transfer/types"
)

type ledger struct {
	transfer.AccountKeeper
	transfer.BankKeeper
	key      *store.KVStoreKey
	traceKey []byte
	saved    bool
	metadata *bank.Metadata
	denom    string
	calls    []string
}

var module = sdk.AccAddress(bytes.Repeat([]byte{1}, 20))
var user = sdk.AccAddress(bytes.Repeat([]byte{2}, 20))

func (l *ledger) GetModuleAddress(name string) sdk.AccAddress {
	if name != transfer.ModuleName {
		panic(name)
	}
	return module
}
func (l *ledger) BlockedAddr(sdk.AccAddress) bool { return false }
func (l *ledger) HasDenomMetaData(ctx context.Context, denom string) bool {
	if !sdk.UnwrapSDKContext(ctx).KVStore(l.key).Has(l.traceKey) {
		panic("metadata before trace")
	}
	l.denom = denom
	l.calls = append(l.calls, "has")
	return l.saved
}
func (l *ledger) SetDenomMetaData(_ context.Context, metadata bank.Metadata) {
	if l.saved || metadata.Base != l.denom || l.metadata != nil {
		panic("unexpected metadata")
	}
	l.metadata = &metadata
	l.calls = append(l.calls, "set")
}
func (l *ledger) check(amt sdk.Coins) {
	if len(amt) != 1 || amt[0].Denom != l.denom || !amt[0].Amount.Equal(sdk.NewInt64Coin(l.denom, 7).Amount) {
		panic("unexpected amount")
	}
}
func (l *ledger) MintCoins(_ context.Context, name string, amt sdk.Coins) error {
	if name != transfer.ModuleName {
		panic(name)
	}
	l.check(amt)
	l.calls = append(l.calls, "mint")
	return nil
}
func (l *ledger) SendCoins(_ context.Context, from, to sdk.AccAddress, amt sdk.Coins) error {
	if !from.Equals(module) || !to.Equals(user) {
		panic("unexpected payment")
	}
	l.check(amt)
	l.calls = append(l.calls, "send")
	return nil
}
func (l *ledger) SendCoinsFromModuleToAccount(ctx context.Context, name string, to sdk.AccAddress, amt sdk.Coins) error {
	return l.SendCoins(ctx, l.GetModuleAddress(name), to, amt)
}

func run(raw string, trace, metadata bool) {
	key := store.NewKVStoreKey(transfer.StoreKey)
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient"))
	l := &ledger{key: key, saved: metadata}
	path, base, err := receive(ctx, l, raw, trace)
	if err != nil {
		panic(fmt.Sprintf("%q: %v", raw, err))
	}
	row := ctx.KVStore(key).Get(l.traceKey)
	if len(row) == 0 || trace != bytes.Equal(row, []byte("saved")) {
		panic("wrong trace write")
	}
	if metadata != (l.metadata == nil) {
		panic("wrong metadata write")
	}
	var encoded []byte
	if l.metadata != nil {
		m := l.metadata
		if len(m.DenomUnits) != 1 || m.DenomUnits[0].Denom != base || m.DenomUnits[0].Exponent != 0 || len(m.DenomUnits[0].Aliases) > 0 {
			panic("unexpected unit")
		}
		encoded, err = m.Marshal()
		if err != nil {
			panic(err)
		}
	}
	bankBytes := "-"
	if encoded != nil {
		bankBytes = fmt.Sprintf("%x", encoded)
	}
	fmt.Printf("%s\t%x\t%t\t%t\t%s\t%x\t%x\t%s\t%s\n", path, base, trace, metadata, l.denom, l.traceKey, row, strings.Join(l.calls, ","), bankBytes)
}
func main() {
	for _, coin := range []string{"uatom", "factory/alice/vault/share", "transfer/channel-77/transfer/channel-5/ucoin", "ußᾀ", "utest/𐐨Kſǳ", "u\xf0\x90"} {
		for _, existing := range []bool{false, true} {
			for _, metadata := range []bool{false, true} {
				run(coin, existing, metadata)
			}
		}
	}
}
