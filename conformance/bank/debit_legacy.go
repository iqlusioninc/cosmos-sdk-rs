package main

import (
	"bytes"
	"fmt"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	store "github.com/cosmos/cosmos-sdk/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
	vesting "github.com/cosmos/cosmos-sdk/x/auth/vesting/types"
	"github.com/cosmos/cosmos-sdk/x/bank/keeper"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
	params "github.com/cosmos/cosmos-sdk/x/params/types"
)

func addr(n byte) sdk.AccAddress { return bytes.Repeat([]byte{n}, 20) }
func coins(n int) sdk.Coins      { return sdk.NewCoins(sdk.NewInt64Coin("utest", int64(n))) }

type debitAccounts struct {
	bank.AccountKeeper
	locked int
}

func (a debitAccounts) HasAccount(sdk.Context, sdk.AccAddress) bool { return true }
func (a debitAccounts) GetAccount(sdk.Context, sdk.AccAddress) auth.AccountI {
	return &vesting.PermanentLockedAccount{BaseVestingAccount: &vesting.BaseVestingAccount{
		BaseAccount: auth.NewBaseAccountWithAddress(addr(5)), OriginalVesting: coins(a.locked),
	}}
}

func debitCase(balance, locked, amount int) (func() error, func() string, func() string) {
	key := store.NewKVStoreKey(bank.StoreKey)
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient"))
	a := debitAccounts{locked: locked}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewBaseSendKeeper(cdc, key, a, params.Subspace{}, map[string]bool{})
	if balance > 0 {
		balanceKey := append(append([]byte{2, 20}, addr(5)...), []byte("utest")...)
		ctx.KVStore(key).Set(balanceKey, []byte(fmt.Sprint(balance)))
	}
	return func() error { return k.SendCoins(ctx, addr(5), addr(6), coins(amount)) },
		func() string { return k.GetBalance(ctx, addr(5), "utest").Amount.String() },
		func() string {
			// This release predates SpendableCoin. Call its Coin.SubAmount
			// primitive directly on the keeper balance and vesting lock.
			coin := k.GetBalance(ctx, addr(5), "utest")
			return coin.SubAmount(k.LockedCoins(ctx, addr(5)).AmountOf("utest")).Amount.String()
		}
}
