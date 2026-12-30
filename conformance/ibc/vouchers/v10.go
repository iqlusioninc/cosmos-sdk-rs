package main

import (
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/runtime"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/ibc-go/v10/modules/apps/transfer/keeper"
	transfer "github.com/cosmos/ibc-go/v10/modules/apps/transfer/types"
	"strings"
)

func receive(ctx sdk.Context, l *ledger, raw string, prior bool) (string, string, error) {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(cdc, runtime.NewKVStoreService(l.key), nil, nil, nil, nil, l, l, module.String())
	k.SetParams(ctx, transfer.DefaultParams())
	trace := transfer.ExtractDenomFromPath("transfer/channel-4/" + raw)
	l.traceKey = append([]byte{transfer.DenomKey[0]}, trace.Hash()...)
	if prior {
		ctx.KVStore(l.key).Set(l.traceKey, []byte("saved"))
	}
	token := transfer.Token{Denom: transfer.ExtractDenomFromPath(raw), Amount: "7"}
	data := transfer.NewInternalTransferRepresentation(token, "sender", user.String(), "")
	return strings.TrimSuffix(trace.Path(), "/"+trace.Base), trace.Base, k.OnRecvPacket(ctx, data, "transfer", "channel-2", "transfer", "channel-4")
}
