package main

import (
	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	"github.com/cosmos/cosmos-sdk/runtime"
	sdk "github.com/cosmos/cosmos-sdk/types"
	client "github.com/cosmos/ibc-go/v10/modules/core/02-client/types"
	host "github.com/cosmos/ibc-go/v10/modules/core/24-host"
	tm "github.com/cosmos/ibc-go/v10/modules/light-clients/07-tendermint"
)

type delayMulti struct {
	store.MultiStore
	kv store.KVStore
}

func (m delayMulti) GetKVStore(store.StoreKey) store.KVStore { return m.kv }

func (c delayCase) verify(ctx sdk.Context, s *delayStore, cdc codec.BinaryCodec, membership bool) error {
	const id = "07-tendermint-1"
	ctx = ctx.WithMultiStore(delayMulti{kv: s}).WithGasMeter(store.NewInfiniteGasMeter())
	provider := client.NewStoreProvider(runtime.NewKVStoreService(store.NewKVStoreKey("ibc")))
	kv := provider.ClientStore(ctx, id)
	c.populate(kv)
	kv.Set(host.ClientStateKey(), client.MustMarshalClientState(cdc, &tm.ClientState{LatestHeight: proofHeight}))
	module := tm.NewLightClientModule(cdc, provider)
	if membership {
		return module.VerifyMembership(ctx, id, proofHeight, c.nanos, c.blocks, nil, nil, nil)
	}
	return module.VerifyNonMembership(ctx, id, proofHeight, c.nanos, c.blocks, nil, nil)
}
