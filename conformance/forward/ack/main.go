// Capture actual middleware error acknowledgements for rejected routes.
// Pass the validate driver's table on stdin. A valid route needs a keeper
// and never enters this comparison.
package main

import (
	"bufio"
	"context"
	"encoding/hex"
	"fmt"
	"os"
	"strings"

	"cosmossdk.io/log"
	sdk "github.com/cosmos/cosmos-sdk/types"
	pfm "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward"
	"github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward/keeper"
	transfer "github.com/cosmos/ibc-go/v8/modules/apps/transfer/types"
	channel "github.com/cosmos/ibc-go/v8/modules/core/04-channel/types"
)

func main() {
	rows := bufio.NewScanner(os.Stdin)
	for rows.Scan() {
		doc, decision, ok := strings.Cut(rows.Text(), "\t")
		if !ok {
			panic("missing routing decision")
		}
		if decision == hex.EncodeToString([]byte("ok")) {
			fmt.Println("-")
			continue
		}
		memo, err := hex.DecodeString(doc)
		if err != nil {
			panic(err)
		}
		ctx := sdk.Context{}.WithContext(context.Background()).WithLogger(log.NewNopLogger()).
			WithEventManager(sdk.NewEventManager())
		m := pfm.NewIBCMiddleware(nil, &keeper.Keeper{}, 0, 0)
		data := transfer.FungibleTokenPacketData{
			Denom: "uatom", Amount: "1", Sender: "remote", Receiver: "pfm", Memo: string(memo),
		}
		packet := channel.Packet{
			SourcePort: "transfer", SourceChannel: "channel-0",
			DestinationPort: "transfer", DestinationChannel: "channel-1",
			Data: data.GetBytes(),
		}
		ack := m.OnRecvPacket(ctx, packet, nil)
		if ack == nil || ack.Success() {
			panic("expected a synchronous error acknowledgement")
		}
		fmt.Printf("%x\n", channel.CommitAcknowledgement(ack.Acknowledgement()))
	}
	if err := rows.Err(); err != nil {
		panic(err)
	}
}
