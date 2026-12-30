// Run the actual error acknowledgement keeper. Record the bank operations,
// total escrow writes and acknowledgement order on both versions of ICS-20.
package main

import (
	"bytes"
	"context"
	"fmt"
	"os"
	"strings"

	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	keeper "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward/keeper"
	types "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward/types"
	capability "github.com/cosmos/ibc-go/modules/capability/types"
	transfer "github.com/cosmos/ibc-go/v8/modules/apps/transfer/types"
	channel "github.com/cosmos/ibc-go/v8/modules/core/04-channel/types"
	port "github.com/cosmos/ibc-go/v8/modules/core/05-port/types"
	"github.com/cosmos/ibc-go/v8/modules/core/exported"
)

type refunds struct {
	types.BankKeeper
	types.ChannelKeeper
	types.TransferKeeper
	port.ICS4Wrapper
	sent, refund sdk.AccAddress
	denom        string
	steps        []string
	original     *types.InFlightPacket
	ack          []byte
	lookedUp     bool
}

func (r *refunds) LookupModuleByChannel(sdk.Context, string, string) (string, *capability.Capability, error) {
	r.lookedUp = true
	return "transfer", nil, nil
}

func (r *refunds) GetChannel(sdk.Context, string, string) (channel.Channel, bool) {
	r.lookedUp = true
	return channel.Channel{}, true
}

func (r *refunds) WriteAcknowledgement(_ sdk.Context, _ *capability.Capability, packet exported.PacketI, ack exported.Acknowledgement) error {
	if w := r.original; w != nil {
		if packet.GetSequence() != w.RefundSequence ||
			packet.GetSourcePort() != w.PacketSrcPortId || packet.GetSourceChannel() != w.PacketSrcChannelId ||
			packet.GetDestPort() != w.RefundPortId || packet.GetDestChannel() != w.RefundChannelId ||
			packet.GetTimeoutHeight().String() != w.PacketTimeoutHeight ||
			packet.GetTimeoutTimestamp() != w.PacketTimeoutTimestamp || !bytes.Equal(packet.GetData(), w.PacketData) {
			panic("incorrect restored packet")
		}
		r.ack = ack.Acknowledgement()
	} else if packet.GetSequence() != 7 || ack.Success() {
		panic("wrong inbound acknowledgement")
	}
	r.steps = append(r.steps, "ack")
	return nil
}

func (r *refunds) record(step string, coins sdk.Coins, ok bool) error {
	if !ok || len(coins) != 1 || coins[0].Amount.Int64() != 3 {
		panic("unexpected bank operation")
	}
	if r.denom != "" && r.denom != coins[0].Denom {
		panic("denom changed")
	}
	r.denom = coins[0].Denom
	r.steps = append(r.steps, step)
	return nil
}

func (r *refunds) SendCoins(_ context.Context, src, dst sdk.AccAddress, coins sdk.Coins) error {
	return r.record("move", coins, bytes.Equal(src, r.sent) && bytes.Equal(dst, r.refund))
}
func (r *refunds) SendCoinsFromAccountToModule(_ context.Context, src sdk.AccAddress, dst string, coins sdk.Coins) error {
	return r.record("deposit", coins, bytes.Equal(src, r.sent) && dst == "transfer")
}
func (r *refunds) SendCoinsFromModuleToAccount(_ context.Context, src string, dst sdk.AccAddress, coins sdk.Coins) error {
	return r.record("withdraw", coins, src == "transfer" && bytes.Equal(dst, r.refund))
}
func (r *refunds) BurnCoins(_ context.Context, module string, coins sdk.Coins) error {
	return r.record("burn", coins, module == "transfer")
}
func (r *refunds) MintCoins(_ context.Context, module string, coins sdk.Coins) error {
	return r.record("mint", coins, module == "transfer")
}
func (r *refunds) GetTotalEscrowForDenom(_ sdk.Context, denom string) sdk.Coin {
	if r.denom != denom {
		panic("escrow read for wrong token")
	}
	r.steps = append(r.steps, "read")
	return sdk.NewInt64Coin(denom, 10)
}
func (r *refunds) SetTotalEscrowForDenom(_ sdk.Context, coin sdk.Coin) {
	if r.denom != coin.Denom {
		panic("escrow write for wrong token")
	}
	r.steps = append(r.steps, coin.Amount.String())
}

// dispositions exercises both acknowledgement outcomes and the stored
// nonrefundable flag through the keeper. Check which account receives funds
// in addition to recording the ordered bank calls and acknowledgement bytes.
func dispositions(ctx sdk.Context, k *keeper.Keeper, r *refunds) {
	packet := channel.Packet{SourceChannel: "channel-19", SourcePort: "transfer", Sequence: 11}
	account := sdk.AccAddress(bytes.Repeat([]byte{3}, 20))
	original := &types.InFlightPacket{
		RefundChannelId: "channel-7", RefundPortId: "transfer", RefundSequence: 7,
		PacketSrcPortId: "source", PacketSrcChannelId: "channel-27",
		PacketTimeoutHeight: "1-22", PacketTimeoutTimestamp: 1234,
		PacketData: transfer.ModuleCdc.MustMarshalJSON(&transfer.FungibleTokenPacketData{Receiver: account.String()}),
	}
	for _, input := range []struct {
		name string
		ack  channel.Acknowledgement
	}{
		{"result", channel.NewResultAcknowledgement([]byte{1, 2})},
		{"nil", channel.Acknowledgement{Response: &channel.Acknowledgement_Result{}}},
		{"error", channel.Acknowledgement{Response: &channel.Acknowledgement_Error{Error: "rejected <&>"}}},
		{"empty", channel.Acknowledgement{}},
	} {
		for _, flag := range []bool{false, true} {
			for _, denom := range []string{"uatom", "transfer/channel-7/uatom", "transfer/channel-19/uatom"} {
				original.Nonrefundable = flag
				*r = refunds{
					sent:     transfer.GetEscrowAddress("transfer", "channel-19"),
					refund:   transfer.GetEscrowAddress("transfer", "channel-7"),
					original: original,
				}
				if flag {
					r.refund = account
				}
				status := "ok"
				data := transfer.FungibleTokenPacketData{Denom: denom, Amount: "3"}
				if err := k.WriteAcknowledgementForForwardedPacket(ctx, packet, data, original, input.ack); err != nil {
					status = err.Error()
				}
				if !r.lookedUp {
					panic("missing channel lookup")
				}
				fmt.Printf("%s\t%t\t%s\t%s\t%x\t%s\n", input.name, flag, denom, strings.Join(r.steps, ","), r.ack, status)
			}
		}
	}
}

func main() {
	key := store.NewKVStoreKey(types.StoreKey)
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient"))
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	r := new(refunds)
	k := keeper.NewKeeper(cdc, key, r, r, r, r, "")
	if len(os.Args) == 2 && os.Args[1] == "ack" {
		dispositions(ctx, k, r)
		return
	}
	ack := channel.Acknowledgement{Response: &channel.Acknowledgement_Error{Error: "rejected"}}
	for _, pair := range [][2]string{
		{"channel-19", "channel-7"}, {"channel-19", "channel-19"},
		// Exercise keeper prefix rules directly, before host validation.
		{"link", "channel-7"}, {"channel-7", "link"},
		{"07-tendermint-2", "channel-7"}, {"channel-7", "07-tendermint-2"},
	} {
		packet := channel.Packet{SourceChannel: pair[0], SourcePort: "transfer", Sequence: 11}
		original := &types.InFlightPacket{
			RefundChannelId: pair[1], RefundPortId: "transfer", RefundSequence: 7,
			PacketTimeoutHeight: "0-0",
		}
		for _, denom := range []string{
			"uatom", "factory/osmo1issuer/share", "transfer/link/uatom", "transfer/channel-19/uatom",
			"transfer/channel-7/uatom", "other/channel-7/uatom", "transfer/channel-70/uatom",
			"transfer/channel-19/transfer/channel-7/uatom", "transfer/channel-7/transfer/channel-19/uatom",
			"transfer/07-tendermint-2/uatom", "transfer/channel-7/07-tendermint-2",
		} {
			*r = refunds{sent: transfer.GetEscrowAddress("transfer", pair[0]), refund: transfer.GetEscrowAddress("transfer", pair[1])}
			data := transfer.FungibleTokenPacketData{Denom: denom, Amount: "3"}
			if err := k.WriteAcknowledgementForForwardedPacket(ctx, packet, data, original, ack); err != nil {
				panic(err)
			}
			fmt.Printf("%s\t%s\t%s\t%s\t%s\n", pair[0], pair[1], denom, r.denom, strings.Join(r.steps, ","))
		}
	}
}
