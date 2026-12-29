package events_test

import (
	"fmt"
	"math"
	"os"
	"testing"

	errorsmod "cosmossdk.io/errors"
	sdk "github.com/cosmos/cosmos-sdk/types"
	channel "github.com/cosmos/ibc-go/v8/modules/core/04-channel/types"
	host "github.com/cosmos/ibc-go/v8/modules/core/24-host"
	ibctesting "github.com/cosmos/ibc-go/v8/testing"
)

// RecvPacketReCheckTx calls the same applyReplayProtection as RecvPacket.
// Keep the actual keeper's error code, duplicate event, keys and final bytes.
func TestReplay(t *testing.T) {
	chain := ibctesting.NewCoordinator(t, 1).GetChain(ibctesting.GetChainID(1))
	app := chain.GetSimApp()
	keeper := app.GetIBCKeeper().ChannelKeeper
	file, err := os.Create("replay.tsv")
	if err != nil {
		t.Fatal(err)
	}
	const port, id = "transfer", "channel-71"
	const ordered = channel.ORDERED
	const unordered = channel.UNORDERED
	for _, tc := range []struct {
		order           channel.Order
		sequence, start uint64
		next            uint64
		received        bool
	}{
		{unordered, 7, 0, 0, false},
		{unordered, 7, 0, 0, true},
		{unordered, 7, 8, 0, false},
		{unordered, 7, 8, 0, true},
		{unordered, 7, 7, 0, false},
		{unordered, 7, 7, 0, true},
		{unordered, 7, 6, 8, false},
		{ordered, 7, 0, 0, false},
		{ordered, 7, 0, 6, false},
		{ordered, 7, 0, 7, false},
		{ordered, 7, 0, 8, false},
		{ordered, 7, 7, 7, true},
		{ordered, 7, 8, 0, false},
		{ordered, 7, 8, 7, false},
		{ordered, math.MaxUint64, 7, math.MaxUint64, false},
		{channel.NONE, 7, 0, 7, false},
		{channel.NONE, 7, 8, 7, true},
	} {
		ctx, _ := chain.GetContext().CacheContext()
		store := ctx.KVStore(app.GetKey("ibc"))
		keeper.SetChannel(ctx, port, id, channel.Channel{
			State: channel.OPEN, Ordering: tc.order, ConnectionHops: []string{"connection-0"},
		})
		packet := channel.Packet{Sequence: tc.sequence, SourcePort: port, SourceChannel: "channel-3", DestinationPort: port, DestinationChannel: id, Data: []byte("test"), TimeoutTimestamp: 1}
		start := host.RecvStartSequenceKey(port, id)
		next := host.NextSequenceRecvKey(port, id)
		receipt := host.PacketReceiptKey(port, id, tc.sequence)
		if tc.start != 0 {
			store.Set(start, sdk.Uint64ToBigEndian(tc.start))
		}
		if tc.next != 0 {
			keeper.SetNextSequenceRecv(ctx, port, id, tc.next)
		}
		if tc.received {
			keeper.SetPacketReceipt(ctx, port, id, tc.sequence)
		}
		ctx = ctx.WithEventManager(sdk.NewEventManager())
		err := keeper.RecvPacketReCheckTx(ctx, packet)
		_, code, _ := errorsmod.ABCIInfo(err, false)
		events := 0
		for _, ev := range ctx.EventManager().Events() {
			if ev.Type == "recv_packet" {
				events++
			}
		}
		fmt.Fprintf(file, "%d\t%d\t%d\t%d\t%t\t%d\t%d\t%s\t%s\t0x%x\t%s\t0x%x\n", tc.order, tc.sequence, tc.start, tc.next, tc.received, code, events, start, next, store.Get(next), receipt, store.Get(receipt))
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
}
