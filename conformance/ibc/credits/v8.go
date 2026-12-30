package main

import (
	"strings"

	storetypes "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/ibc-go/v8/modules/apps/transfer/keeper"
	transfer "github.com/cosmos/ibc-go/v8/modules/apps/transfer/types"
	channel "github.com/cosmos/ibc-go/v8/modules/core/04-channel/types"
)

func execute(ctx sdk.Context, key storetypes.StoreKey, l *ledger, spec caseSpec, out *row) error {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(cdc, key, nil, nil, nil, nil, l, l, nil, moduleAddr.String())
	k.SetParams(ctx, transfer.DefaultParams())

	effectiveDenom := ""
	var escrow sdk.AccAddress
	if spec.timeout {
		trace := transfer.ParseDenomTrace(spec.denom)
		effectiveDenom = trace.IBCDenom()
		escrow = transfer.GetEscrowAddress("transfer", "channel-2")
	} else if strings.HasPrefix(spec.denom, "transfer/channel-2/") {
		base := strings.TrimPrefix(spec.denom, "transfer/channel-2/")
		trace := transfer.ParseDenomTrace(base)
		effectiveDenom = trace.IBCDenom()
		escrow = transfer.GetEscrowAddress("transfer", "channel-4")
	} else {
		trace := transfer.ParseDenomTrace("transfer/channel-4/" + spec.denom)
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

	from, to := spec.parties()
	data := transfer.FungibleTokenPacketData{Denom: spec.denom, Amount: "7", Sender: from.String(), Receiver: to.String()}
	packet := channel.Packet{SourcePort: "transfer", SourceChannel: "channel-2", DestinationPort: "transfer", DestinationChannel: "channel-4"}
	if spec.timeout {
		return k.OnTimeoutPacket(ctx, packet, data)
	}
	return k.OnRecvPacket(ctx, packet, data)
}
