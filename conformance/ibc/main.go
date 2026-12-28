// Compare classic ICS-04, ICS-07, ICS-20 and ICS-24 encodings.
package main

import (
	"fmt"
	"math"

	transfer "github.com/cosmos/ibc-go/v8/modules/apps/transfer/types"
	client "github.com/cosmos/ibc-go/v8/modules/core/02-client/types"
	channel "github.com/cosmos/ibc-go/v8/modules/core/04-channel/types"
	host "github.com/cosmos/ibc-go/v8/modules/core/24-host"
	tm "github.com/cosmos/ibc-go/v8/modules/light-clients/07-tendermint"
)

func main() {
	const id, port, ch = "07-tendermint-12", "transfer", "channel-141"
	const max = math.MaxUint64
	for i, v := range [][4]uint64{{0, 0, 0, 0}, {0, 1, 1, 1}, {4, 10, 1798466495198840600, 4667860}, {9, 0, 0, 10}, {1, max, max, 12345}, {max, max, max, max}} {
		put := func(name string, b []byte) { fmt.Printf("%d\t%s\t%x\n", i, name, b) }
		h := client.NewHeight(v[0], v[1])
		p := channel.Packet{TimeoutHeight: h, TimeoutTimestamp: v[2], Data: []byte{0, byte(i), 0xff}}
		put("packet", channel.CommitPacket(nil, p))
		put("ack", channel.CommitAcknowledgement(p.Data))
		put("client", host.FullClientStateKey(id))
		put("consensus", host.FullConsensusStateKey(id, h))
		put("connection", host.ConnectionKey("connection-7"))
		put("connections", host.ClientConnectionsKey(id))
		put("channel", host.ChannelKey(port, ch))
		put("nextSend", host.NextSequenceSendKey(port, ch))
		put("nextRecv", host.NextSequenceRecvKey(port, ch))
		put("nextAck", host.NextSequenceAckKey(port, ch))
		put("commitment", host.PacketCommitmentKey(port, ch, v[3]))
		put("ackKey", host.PacketAcknowledgementKey(port, ch, v[3]))
		put("receipt", host.PacketReceiptKey(port, ch, v[3]))
		put("processedTime", tm.ProcessedTimeKey(h))
		put("processedHeight", tm.ProcessedHeightKey(h))
		put("index", tm.IterationKey(h))
		denom := []string{"uosmo", "transfer/channel-0/uatom", "transfer/channel-7/transfer/channel-9/factory/a/token", "factory/a/b", "transfer/channel-10/ibc/AB", "transfer/channel-42/gamm/pool/8"}[i]
		d := transfer.ParseDenomTrace(denom)
		put("denom", []byte(d.IBCDenom()))
		put("denomHash", []byte(d.Hash()))
		put("escrow", []byte(transfer.GetEscrowAddress(port, ch)))
		put("total", transfer.TotalEscrowForDenomKey(d.IBCDenom()))
	}
}
