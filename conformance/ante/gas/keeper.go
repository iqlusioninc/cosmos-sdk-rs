package main

import (
	"context"
	store "cosmossdk.io/store/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
)

type sdkMeter = store.GasMeter

func (k *keeper) GetParams(context.Context) auth.Params                   { return k.params }
func (k *keeper) GetAccount(context.Context, sdk.AccAddress) sdk.AccountI { return k.account }
func (transaction) GetSigners() ([][]byte, error)                         { return [][]byte{{1}}, nil }
