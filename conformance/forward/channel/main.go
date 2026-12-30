// Probe the inbound channel state gates with an in-memory channel keeper.
// Each call stops at a known error just beyond the gate, before proof reads.
package main

import (
	"errors"
	"fmt"
	"math"

	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	channel "github.com/cosmos/ibc-go/v8/modules/core/04-channel/types"
)

func passed(err, next error) bool {
	switch {
	case errors.Is(err, channel.ErrInvalidChannelState):
		return false
	case errors.Is(err, next):
		return true
	default:
		panic(fmt.Sprintf("unexpected result %v, expected invalid state or %v", err, next))
	}
}

func main() {
	key := store.NewKVStoreKey("ibc")
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient"))
	k := newKeeper(codec.NewProtoCodec(codectypes.NewInterfaceRegistry()), key)
	packet := channel.Packet{SourcePort: "other", DestinationPort: "transfer", DestinationChannel: "channel-4", Sequence: 1}
	fmt.Println("state\trecv\tack")
	for _, state := range []int32{math.MinInt32, -1, 0, 1, 2, 3, 4, 5, 6, 7, 999, math.MaxInt32} {
		ch := channel.Channel{State: channel.State(state), Counterparty: channel.Counterparty{PortId: "transfer", ChannelId: "channel-2"}}
		k.SetChannel(ctx, packet.DestinationPort, packet.DestinationChannel, ch)
		recv, ack := call(ctx, k, packet)
		fmt.Printf("%d\t%t\t%t\n", state, passed(recv, channel.ErrInvalidPacket), passed(ack, channel.ErrInvalidAcknowledgement))
	}
}
