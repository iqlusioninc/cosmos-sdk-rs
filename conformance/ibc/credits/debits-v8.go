package main

import (
	storetypes "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	capability "github.com/cosmos/ibc-go/modules/capability/types"
	"github.com/cosmos/ibc-go/v8/modules/apps/transfer/keeper"
	transfer "github.com/cosmos/ibc-go/v8/modules/apps/transfer/types"
	client "github.com/cosmos/ibc-go/v8/modules/core/02-client/types"
	channel "github.com/cosmos/ibc-go/v8/modules/core/04-channel/types"
	port "github.com/cosmos/ibc-go/v8/modules/core/05-port/types"
	"github.com/cosmos/ibc-go/v8/modules/core/exported"
)

// The v8 keeper calls the channel and capability keepers before debiting
// the bank, and dispatches a packet only once the debit succeeds.
type route struct {
	transfer.ChannelKeeper
	exported.ScopedKeeper
	port.ICS4Wrapper
}

func (route) GetChannel(sdk.Context, string, string) (channel.Channel, bool) {
	return channel.Channel{Counterparty: channel.Counterparty{PortId: "transfer", ChannelId: "channel-4"}}, true
}
func (route) GetCapability(sdk.Context, string) (*capability.Capability, bool) {
	return &capability.Capability{Index: 1}, true
}
func (route) SendPacket(sdk.Context, *capability.Capability, string, string, client.Height, uint64, []byte) (uint64, error) {
	return 1, nil
}

func (o *outgoing) send(ctx sdk.Context, key storetypes.StoreKey, path string) error {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	r := route{}
	k := keeper.NewKeeper(cdc, key, nil, r, r, nil, o, o, r, moduleAddr.String())
	k.SetParams(ctx, transfer.DefaultParams())
	trace := transfer.ParseDenomTrace(path)
	if trace.Path != "" {
		k.SetDenomTrace(ctx, trace)
	}
	o.start(trace.IBCDenom(), transfer.GetEscrowAddress("transfer", "channel-2"))
	k.SetTotalEscrowForDenom(ctx, sdk.NewInt64Coin(o.denom, 11))
	defer func() { o.total = k.GetTotalEscrowForDenom(ctx, o.denom).Amount.Int64() }()
	_, err := k.Transfer(ctx, &transfer.MsgTransfer{
		SourcePort: "transfer", SourceChannel: "channel-2", Sender: senderAddr.String(), Receiver: receiverAddr.String(),
		Token: sdk.NewInt64Coin(o.denom, 7), TimeoutTimestamp: 100,
	})
	return err
}
