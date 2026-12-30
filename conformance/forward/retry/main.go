// Exercise TimeoutShouldRetry and RetryTimeout in the release's real store.
// The transfer recorder only supplies the new sequence and saves MsgTransfer.
package main

import (
	"context"
	"fmt"
	"math"
	"time"

	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	keeper "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward/keeper"
	types "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward/types"
	transfer "github.com/cosmos/ibc-go/v8/modules/apps/transfer/types"
	channel "github.com/cosmos/ibc-go/v8/modules/core/04-channel/types"
)

type recorder struct {
	types.TransferKeeper
	msg *transfer.MsgTransfer
}

func (r *recorder) Transfer(_ context.Context, msg *transfer.MsgTransfer) (*transfer.MsgTransferResponse, error) {
	if r.msg != nil {
		panic("unexpected second transfer")
	}
	r.msg = msg
	return &transfer.MsgTransferResponse{Sequence: 73}, nil
}

func main() {
	key := store.NewKVStoreKey(types.StoreKey)
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient")).WithBlockTime(time.Unix(123, 456))
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	rec := new(recorder)
	k := keeper.NewKeeper(cdc, key, rec, nil, nil, nil, "")
	p := channel.Packet{SourceChannel: "channel-19", SourcePort: "transfer", Sequence: 72}
	oldKey := types.RefundPacketKey(p.SourceChannel, p.SourcePort, p.Sequence)
	newKey := types.RefundPacketKey(p.SourceChannel, p.SourcePort, 73)
	db := ctx.KVStore(key)
	if old, err := k.TimeoutShouldRetry(ctx, p); err != nil || old != nil {
		panic("missing packet")
	}
	for _, n := range []int32{math.MinInt32, -1, 0, 1, 2, 255, 256, math.MaxInt32} {
		original := &types.InFlightPacket{
			RefundChannelId: "channel-7", RefundPortId: "transfer", RefundSequence: 13,
			OriginalSenderAddress: "sender", RetriesRemaining: n, Timeout: 9876543210,
		}
		db.Set(oldKey, cdc.MustMarshal(original))
		got, err := k.TimeoutShouldRetry(ctx, p)
		if got == nil || got.RetriesRemaining != n {
			panic("missing route")
		}
		if err != nil {
			fmt.Printf("stop\t%d\t%x\n", n, err.Error())
			continue
		}
		for _, memo := range []string{
			"", "null", "false", "1.50", "1e400", "broken", "\"hello\"", "\"{}\"",
			"{\"a\":1,\"b\":2,\"a\":3}", " {\"a\":\"<>&\"} ", "[ 1.0, true ]",
			"{\"key\":", "\"\\ud800\"", "\"\\\"hello\\\"\"", "{\"k\":\"\xff\"}",
		} {
			rec.msg = nil
			retry := *got
			data := transfer.FungibleTokenPacketData{Denom: "uatom", Amount: "1", Sender: "sender", Receiver: "receiver", Memo: memo}
			err := k.RetryTimeout(ctx, p.SourceChannel, p.SourcePort, data, &retry)
			if err != nil {
				if db.Has(newKey) || rec.msg != nil || retry.RetriesRemaining != n {
					panic("changed failed retry")
				}
				fmt.Printf("error\t%d\t%x\t%x\n", n, memo, err.Error())
				continue
			}
			if rec.msg == nil || !db.Has(newKey) {
				panic("retry not sent")
			}
			var written types.InFlightPacket
			cdc.MustUnmarshal(db.Get(newKey), &written)
			db.Delete(newKey)
			fmt.Printf("sent\t%d\t%x\t%x\t%d\t%d\n", n, memo, rec.msg.Memo, written.RetriesRemaining, rec.msg.TimeoutTimestamp)
		}
	}
}
