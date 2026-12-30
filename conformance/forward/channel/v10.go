package main

import (
	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	"github.com/cosmos/cosmos-sdk/runtime"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/ibc-go/v10/modules/core/04-channel/keeper"
	channel "github.com/cosmos/ibc-go/v10/modules/core/04-channel/types"
)

func newKeeper(cdc codec.BinaryCodec, key *store.KVStoreKey) *keeper.Keeper {
	return keeper.NewKeeper(cdc, runtime.NewKVStoreService(key), nil, nil)
}

func call(ctx sdk.Context, k *keeper.Keeper, pkt channel.Packet) (error, error) {
	_, err := k.RecvPacket(ctx, pkt, nil, nil)
	return err, k.WriteAcknowledgement(ctx, pkt, nil)
}
