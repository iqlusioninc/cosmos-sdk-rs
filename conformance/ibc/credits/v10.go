package main

import (
	"strings"

	storetypes "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/runtime"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/ibc-go/v10/modules/apps/transfer/keeper"
	transfer "github.com/cosmos/ibc-go/v10/modules/apps/transfer/types"
)

func execute(ctx sdk.Context, key storetypes.StoreKey, l *ledger, spec caseSpec, out *row) error {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	kvKey, ok := key.(*storetypes.KVStoreKey)
	if !ok {
		panic("expected a KVStoreKey")
	}
	k := keeper.NewKeeper(cdc, runtime.NewKVStoreService(kvKey), nil, nil, nil, nil, l, l, moduleAddr.String())
	k.SetParams(ctx, transfer.DefaultParams())

	effectiveDenom := ""
	var escrow sdk.AccAddress
	if spec.timeout {
		trace := transfer.ExtractDenomFromPath(spec.denom)
		effectiveDenom = trace.IBCDenom()
		escrow = transfer.GetEscrowAddress("transfer", "channel-2")
	} else if strings.HasPrefix(spec.denom, "transfer/channel-2/") {
		trace := transfer.ExtractDenomFromPath(strings.TrimPrefix(spec.denom, "transfer/channel-2/"))
		effectiveDenom = trace.IBCDenom()
		escrow = transfer.GetEscrowAddress("transfer", "channel-4")
	} else {
		trace := transfer.ExtractDenomFromPath("transfer/channel-4/" + spec.denom)
		effectiveDenom = trace.IBCDenom()
	}
	out.Denom = effectiveDenom
	if spec.escrowSeed > 0 {
		k.SetTotalEscrowForDenom(ctx, sdk.NewInt64Coin(effectiveDenom, spec.escrowSeed))
		l.add(escrow, effectiveDenom, spec.escrowSeed)
	}
	defer func() {
		out.EscrowBank = l.balance(escrow, effectiveDenom)
		out.EscrowTotal = k.GetTotalEscrowForDenom(ctx, effectiveDenom).Amount.Int64()
	}()

	sender, recipient := spec.parties()
	token := transfer.Token{Denom: transfer.ExtractDenomFromPath(spec.denom), Amount: "7"}
	data := transfer.NewInternalTransferRepresentation(token, sender.String(), recipient.String(), "")
	if spec.timeout {
		return k.OnTimeoutPacket(ctx, "transfer", "channel-2", data)
	}
	return k.OnRecvPacket(ctx, data, "transfer", "channel-2", "transfer", "channel-4")
}
