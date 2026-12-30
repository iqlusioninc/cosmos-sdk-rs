// Capture legacy PFM v6 identifier errors through the real IBC receive path.
package main

import (
	"context"
	"encoding/json"
	"fmt"
	"strings"

	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v6/packetforward"
	pfkeeper "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v6/packetforward/keeper"
	pfmtypes "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v6/packetforward/types"
	transfertypes "github.com/cosmos/ibc-go/v6/modules/apps/transfer/types"
	channeltypes "github.com/cosmos/ibc-go/v6/modules/core/04-channel/types"
	"github.com/tendermint/tendermint/libs/log"
	tmproto "github.com/tendermint/tendermint/proto/tendermint/types"
)

func main() {
	ctx := sdk.NewContext(nil, tmproto.Header{}, false, log.NewNopLogger()).
		WithContext(context.Background()).WithEventManager(sdk.NewEventManager())
	middleware := packetforward.NewIBCMiddleware(nil, &pfkeeper.Keeper{}, 0, 0, 0)

	for _, route := range []struct{ receiver, port, channel string }{
		{"", "transfer", "channel-0"},
		{"", "/", ""},
		{"alice", "", "channel-0"},
		{"alice", "transfer", ""},
		{"alice", "x", "channel-0"},
		{"alice", strings.Repeat("p", 129), "channel-0"},
		{"alice", "transfer", "chan-00"},
		{"alice", "transfer", strings.Repeat("c", 65)},
		{"alice", "transfer/channel", "channel-0"},
		{"alice", "/", ""},
		{"alice", "transfer", "channel/0"},
		{"alice", "bad!port", "channel-0"},
		{"alice", "transfer", "channel@0"},
		{"alice", "é", "channel-0"},
	} {
		metadata := pfmtypes.PacketMetadata{
			Forward: &pfmtypes.ForwardMetadata{
				Receiver: route.receiver,
				Port:     route.port,
				Channel:  route.channel,
			},
		}
		memo, err := json.Marshal(metadata)
		if err != nil {
			panic(err)
		}
		data := transfertypes.FungibleTokenPacketData{
			Denom: "uatom", Amount: "1", Sender: "sender", Receiver: "receiver", Memo: string(memo),
		}
		packet := channeltypes.Packet{
			SourcePort: "transfer", SourceChannel: "channel-0",
			DestinationPort: "transfer", DestinationChannel: "channel-1",
			Data: data.GetBytes(),
		}
		ack := middleware.OnRecvPacket(ctx, packet, nil)
		if ack == nil || ack.Success() {
			panic("expected a synchronous error acknowledgement")
		}
		fmt.Printf("%x\t%s\n", memo, ack.Acknowledgement())
	}
}
