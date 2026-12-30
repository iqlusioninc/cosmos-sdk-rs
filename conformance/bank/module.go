package main

import (
	"context"
	"cosmossdk.io/log"
	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/runtime"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
	"github.com/cosmos/cosmos-sdk/x/bank/keeper"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

type bankGasMeter = store.GasMeter

type moduleAccounts struct{ *accounts }

func (moduleAccounts) GetModuleAccount(context.Context, string) sdk.ModuleAccountI {
	return auth.NewEmptyModuleAccount("factory", auth.Minter, auth.Burner)
}

func moduleKeeper() (sdk.Context, store.StoreKey, keeper.BaseKeeper) {
	key := store.NewKVStoreKey(bank.StoreKey)
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient"))
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	acc := &accounts{ctx: ctx}
	k := keeper.NewBaseKeeper(cdc, runtime.NewKVStoreService(key), moduleAccounts{acc}, map[string]bool{}, addr(5).String(), log.NewNopLogger())
	installHooks(&k, acc)
	return ctx, key, k
}
