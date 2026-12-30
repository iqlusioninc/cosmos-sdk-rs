//go:build !osmosis

package main

import (
	"errors"
	"strings"

	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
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

func registrationKeeper(ctx sdk.Context, key *store.KVStoreKey, transient *store.TransientStoreKey, r *registry, p types.Params) keeper.Keeper {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	var caps []string
	if !strings.HasPrefix(r.scenario, "disabled") {
		caps = append(caps, types.EnableSetMetadata)
	}
	if r.scenario != "burn" && r.scenario != "burn-error" {
		caps = append(caps, types.EnableCommunityPoolFeeFunding)
	}
	k := keeper.NewKeeper(cdc, key, nil, r, r, r, caps, "")
	if err := k.SetParams(ctx, p); err != nil {
		panic(err)
	}
	return k
}
