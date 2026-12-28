//go:build osmosis

package main

import "github.com/cosmos/cosmos-sdk/x/bank/keeper"

func installHooks(k *keeper.BaseKeeper, a *accounts) { k.SetHooks(a) }
