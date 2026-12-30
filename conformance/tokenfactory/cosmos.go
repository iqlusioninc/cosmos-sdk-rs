//go:build !osmosis

package main

import (
	"errors"
	"strings"

	store "cosmossdk.io/store/types"
	"github.com/cosmos/tokenfactory/x/tokenfactory/keeper"
	"github.com/cosmos/tokenfactory/x/tokenfactory/types"
)

func newKeeper(key *store.KVStoreKey, t *trace, enabled bool) keeper.Keeper {
	var caps []string
	if enabled {
		caps = append(caps, types.EnableBurnFrom)
	}
	return keeper.NewKeeper(nil, key, nil, t, t, nil, caps, "")
}

func classify(err error, scenario string) string {
	switch {
	case errors.Is(err, types.ErrCapabilityNotEnabled):
		return "capability"
	case strings.Contains(err.Error(), "blocked address"):
		return "blocked"
	case scenario == "invalid" && addressError(err):
		return "address"
	default:
		panic(err)
	}
}
