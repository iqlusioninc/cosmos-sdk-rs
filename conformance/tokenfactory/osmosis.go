//go:build osmosis

package main

import (
	"errors"

	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	params "github.com/cosmos/cosmos-sdk/x/params/types"
	"github.com/osmosis-labs/osmosis/v33/x/tokenfactory/keeper"
	"github.com/osmosis-labs/osmosis/v33/x/tokenfactory/types"
)

func newKeeper(key *store.KVStoreKey, t *trace, _ bool) keeper.Keeper {
	perms := map[string][]string{"fixture": nil}
	if t.force {
		perms = forcePermissions()
	}
	return keeper.NewKeeper(key, params.NewSubspace(nil, nil, key, nil, "tokenfactory"), perms, t, t, nil)
}

func disabledForce(error) bool { return false }

func forceProviders() []forceProvider { return []forceProvider{{name: "osmosis-v33"}} }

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

func registrationKeeper(ctx sdk.Context, key *store.KVStoreKey, transient *store.TransientStoreKey, r *registry, p types.Params) keeper.Keeper {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	space := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, transient, "tokenfactory")
	k := keeper.NewKeeper(key, space, nil, r, r, r)
	k.SetParams(ctx, p)
	return k
}
