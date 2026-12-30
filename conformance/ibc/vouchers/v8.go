package main

import (
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/ibc-go/v8/modules/apps/transfer/keeper"
	transfer "github.com/cosmos/ibc-go/v8/modules/apps/transfer/types"
	channel "github.com/cosmos/ibc-go/v8/modules/core/04-channel/types"
)

func receive(ctx sdk.Context, l *ledger, raw string, prior bool) (string, string, error) {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(cdc, l.key, nil, nil, nil, nil, l, l, nil, module.String())
	k.SetParams(ctx, transfer.DefaultParams())
	trace := transfer.ParseDenomTrace("transfer/channel-4/" + raw)
	l.traceKey = append([]byte{transfer.DenomTraceKey[0]}, trace.Hash()...)
	if prior {
		ctx.KVStore(l.key).Set(l.traceKey, []byte("saved"))
	}
	data := transfer.FungibleTokenPacketData{Denom: raw, Amount: "7", Sender: "sender", Receiver: user.String()}
	packet := channel.Packet{SourcePort: "transfer", SourceChannel: "channel-2", DestinationPort: "transfer", DestinationChannel: "channel-4"}
	return trace.Path, trace.BaseDenom, k.OnRecvPacket(ctx, packet, data)
}
