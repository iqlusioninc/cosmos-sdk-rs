package main

import (
	sdk "github.com/cosmos/cosmos-sdk/types"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
)

func (k *keeper) GetParams(sdk.Context) auth.Params {
	k.reads++
	return auth.Params{MaxMemoCharacters: k.limit}
}
