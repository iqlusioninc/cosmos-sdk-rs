package main

import (
	sdk "github.com/cosmos/cosmos-sdk/types"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
)

type sdkMeter = sdk.GasMeter

func (k *keeper) GetParams(sdk.Context) auth.Params                    { return k.params }
func (k *keeper) GetAccount(sdk.Context, sdk.AccAddress) auth.AccountI { return k.account }
func (transaction) GetSigners() []sdk.AccAddress                       { return []sdk.AccAddress{{1}} }
