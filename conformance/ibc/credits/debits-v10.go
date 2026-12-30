package main

import (
	storetypes "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/runtime"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/ibc-go/v10/modules/apps/transfer/keeper"
	transfer "github.com/cosmos/ibc-go/v10/modules/apps/transfer/types"
)

func (o *outgoing) send(ctx sdk.Context, key storetypes.StoreKey, path string) error {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(cdc, runtime.NewKVStoreService(key.(*storetypes.KVStoreKey)), nil, nil, nil, nil, o, o, moduleAddr.String())
	k.SetParams(ctx, transfer.DefaultParams())
	denom := transfer.ExtractDenomFromPath(path)
	o.start(denom.IBCDenom(), transfer.GetEscrowAddress("transfer", "channel-2"))
	k.SetTotalEscrowForDenom(ctx, sdk.NewInt64Coin(o.denom, 11))
	defer func() { o.total = k.GetTotalEscrowForDenom(ctx, o.denom).Amount.Int64() }()
	return k.SendTransfer(ctx, "transfer", "channel-2", transfer.Token{Denom: denom, Amount: "7"}, senderAddr)
}
