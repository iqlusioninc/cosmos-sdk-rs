package keeper

import (
	"fmt"
	"math"
	"os"
	"testing"

	sdk "github.com/cosmos/cosmos-sdk/types"
	client "github.com/cosmos/ibc-go/v8/modules/core/02-client/types"
	channel "github.com/cosmos/ibc-go/v8/modules/core/04-channel/types"
)

// Run the unmodified private emitters from this application's events.go.
// Hex protects arbitrary Go strings, including non-UTF-8 payload bytes.
func TestClassicPacketEvents(t *testing.T) {
	file, err := os.Create("packet-events.tsv")
	if err != nil {
		t.Fatal(err)
	}
	defer file.Close()
	for n, order := range []channel.Order{channel.UNORDERED, channel.ORDERED} {
		ch := channel.Channel{Ordering: order, ConnectionHops: []string{"connection-7"}}
		packet := channel.Packet{
			Sequence: 42, SourcePort: "transfer", SourceChannel: "channel-0",
			DestinationPort: "remote", DestinationChannel: "channel-19", Data: []byte("data"),
			TimeoutHeight: client.NewHeight(4, 9), TimeoutTimestamp: 0,
		}
		ack := []byte("ack")
		if n == 1 {
			packet.Data = []byte{0xff, 0, 0x0a}
			packet.Sequence = math.MaxUint64
			packet.TimeoutHeight = client.ZeroHeight()
			packet.TimeoutTimestamp = math.MaxUint64
			ack = []byte{0, 0xfd}
		}
		ctx := sdk.Context{}.WithEventManager(sdk.NewEventManager())
		emitSendPacketEvent(ctx, packet, ch, packet.TimeoutHeight)
		emitRecvPacketEvent(ctx, packet, ch)
		emitWriteAcknowledgementEvent(ctx, packet, ch, ack)
		emitAcknowledgePacketEvent(ctx, packet, ch)
		emitTimeoutPacketEvent(ctx, packet, ch)
		events := ctx.EventManager().Events()
		if len(events) != 10 {
			t.Fatalf("unexpected events: %d", len(events))
		}
		for i, event := range events {
			fmt.Fprintf(file, "%d\t%d\t%s", n, i, event.Type)
			for _, attr := range event.Attributes {
				fmt.Fprintf(file, "\t%s=%x", attr.Key, attr.Value)
			}
			fmt.Fprintln(file)
		}
	}
}
