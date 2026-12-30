package main

import (
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	store "github.com/cosmos/cosmos-sdk/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
	"github.com/cosmos/cosmos-sdk/x/bank/keeper"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
	params "github.com/cosmos/cosmos-sdk/x/params/types"
)

type bankGasMeter = store.GasMeter

type moduleAccounts struct {
	bank.AccountKeeper
	observe func(string, sdk.AccAddress) bool
}

func (moduleAccounts) GetModuleAccount(sdk.Context, string) auth.ModuleAccountI {
	return auth.NewEmptyModuleAccount("factory", auth.Minter, auth.Burner)
}
func (m moduleAccounts) GetAccount(_ sdk.Context, b sdk.AccAddress) auth.AccountI {
	if m.observe == nil || !m.observe("account", b) {
		return nil
	}
	return auth.NewBaseAccountWithAddress(b)
}
func moduleKeeper() (sdk.Context, store.StoreKey, keeper.BaseKeeper) {
	return observedKeeper("", nil)
}
func observedKeeper(scenario string, observe func(string, sdk.AccAddress) bool) (sdk.Context, store.StoreKey, keeper.BaseKeeper) {
	key := store.NewKVStoreKey(bank.StoreKey)
	tmp := store.NewTransientStoreKey("transient")
	ctx := testutil.DefaultContext(key, tmp)
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	subspace := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, tmp, bank.ModuleName)
	k := keeper.NewBaseKeeper(cdc, key, moduleAccounts{observe: observe}, subspace, map[string]bool{})
	return ctx, key, k
}
func coins(n int) sdk.Coins { return sdk.NewCoins(sdk.NewInt64Coin("utest", int64(n))) }
