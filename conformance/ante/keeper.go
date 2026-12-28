package main

import (
	"context"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
)

func (k *keeper) GetParams(context.Context) auth.Params {
	k.reads++
	return auth.Params{MaxMemoCharacters: k.limit}
}
