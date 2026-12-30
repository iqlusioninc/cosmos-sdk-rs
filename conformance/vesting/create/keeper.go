package main

import (
	"context"
	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	"github.com/cosmos/cosmos-sdk/runtime"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	authcodec "github.com/cosmos/cosmos-sdk/x/auth/codec"
	"github.com/cosmos/cosmos-sdk/x/auth/keeper"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
	v "github.com/cosmos/cosmos-sdk/x/auth/vesting/types"
)

type bankContext = context.Context

func setup(cdc *codec.ProtoCodec) (keeper.AccountKeeper, sdk.Context) {
	key := store.NewKVStoreKey("auth")
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient"))
	accounts := keeper.NewAccountKeeper(cdc, runtime.NewKVStoreService(key), auth.ProtoBaseAccount, nil, authcodec.NewBech32Codec("cosmos"), "cosmos", auth.NewModuleAddress("gov").String())
	return accounts, ctx
}

func validatePeriodic(*v.MsgCreatePeriodicVestingAccount) error { return nil }
