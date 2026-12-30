package main

import (
	"github.com/cosmos/cosmos-sdk/codec"
	store "github.com/cosmos/cosmos-sdk/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/auth/keeper"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
	v "github.com/cosmos/cosmos-sdk/x/auth/vesting/types"
	params "github.com/cosmos/cosmos-sdk/x/params/types"
)

type bankContext = sdk.Context

func setup(cdc *codec.ProtoCodec) (keeper.AccountKeeper, sdk.Context) {
	key := store.NewKVStoreKey("auth")
	transient := store.NewTransientStoreKey("transient")
	ctx := testutil.DefaultContext(key, transient)
	space := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, transient, "auth")
	accounts := keeper.NewAccountKeeper(cdc, key, space, auth.ProtoBaseAccount, nil, "cosmos")
	return accounts, ctx
}

func validatePeriodic(msg *v.MsgCreatePeriodicVestingAccount) error { return msg.ValidateBasic() }
