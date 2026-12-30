//go:build osmosis

package main

import (
	"errors"

	store "cosmossdk.io/store/types"
	params "github.com/cosmos/cosmos-sdk/x/params/types"
	"github.com/osmosis-labs/osmosis/v33/x/tokenfactory/keeper"
	"github.com/osmosis-labs/osmosis/v33/x/tokenfactory/types"
)

func newKeeper(key *store.KVStoreKey, t *trace, _ bool) keeper.Keeper {
	return keeper.NewKeeper(key, params.NewSubspace(nil, nil, key, nil, "tokenfactory"), map[string][]string{"fixture": nil}, t, t, nil)
}

func classify(err error, scenario string) string {
	switch {
	case errors.Is(err, types.ErrBurnFromModuleAccount), errors.Is(err, types.ErrMintToModuleAccount):
		return "module"
	case scenario == "invalid" && addressError(err):
		return "address"
	default:
		panic(err)
	}
}
