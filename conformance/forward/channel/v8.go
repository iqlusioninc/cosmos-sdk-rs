package main

import (
	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	sdk "github.com/cosmos/cosmos-sdk/types"
	captypes "github.com/cosmos/ibc-go/modules/capability/types"
	"github.com/cosmos/ibc-go/v8/modules/core/04-channel/keeper"
	channel "github.com/cosmos/ibc-go/v8/modules/core/04-channel/types"
	"github.com/cosmos/ibc-go/v8/modules/core/exported"
)

type scoped struct{ exported.ScopedKeeper }

func (scoped) AuthenticateCapability(sdk.Context, *captypes.Capability, string) bool {
	return true
}

func newKeeper(cdc codec.BinaryCodec, key store.StoreKey) keeper.Keeper {
	return keeper.NewKeeper(cdc, key, nil, nil, nil, scoped{})
}

func call(ctx sdk.Context, k keeper.Keeper, pkt channel.Packet) (error, error) {
	return k.RecvPacket(ctx, nil, pkt, nil, nil), k.WriteAcknowledgement(ctx, nil, pkt, nil)
}
