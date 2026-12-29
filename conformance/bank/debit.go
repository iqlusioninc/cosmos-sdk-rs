package main

import (
	"context"
	"cosmossdk.io/log"
	store "cosmossdk.io/store/types"
	"fmt"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/runtime"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
	vesting "github.com/cosmos/cosmos-sdk/x/auth/vesting/types"
	"github.com/cosmos/cosmos-sdk/x/bank/keeper"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

type debitAccounts struct {
	*accounts
	locked int
}

func (a debitAccounts) GetAccount(context.Context, sdk.AccAddress) sdk.AccountI {
	return &vesting.PermanentLockedAccount{BaseVestingAccount: &vesting.BaseVestingAccount{
		BaseAccount: auth.NewBaseAccountWithAddress(addr(5)), OriginalVesting: coins(a.locked),
	}}
}

func debitCase(balance, locked, amount int) (func() error, func() string, func() string) {
	key := store.NewKVStoreKey(bank.StoreKey)
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient"))
	a := debitAccounts{&accounts{ctx: ctx}, locked}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewBaseKeeper(cdc, runtime.NewKVStoreService(key), a, map[string]bool{}, addr(5).String(), log.NewNopLogger())
	installHooks(&k, a.accounts)
	if balance > 0 {
		balanceKey := append(append([]byte{2, 20}, addr(5)...), []byte("utest")...)
		ctx.KVStore(key).Set(balanceKey, []byte(fmt.Sprint(balance)))
	}
	return func() error { return k.SendCoins(ctx, addr(5), addr(6), coins(amount)) },
		func() string { return k.GetBalance(ctx, addr(5), "utest").Amount.String() },
		func() string { return k.SpendableCoin(ctx, addr(5), "utest").Amount.String() }
}
