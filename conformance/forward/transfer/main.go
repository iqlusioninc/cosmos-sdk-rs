package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"time"

	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	pfmkeeper "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward/keeper"
	pfmtypes "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward/types"
	transfertypes "github.com/cosmos/ibc-go/v8/modules/apps/transfer/types"
	clienttypes "github.com/cosmos/ibc-go/v8/modules/core/02-client/types"
	channeltypes "github.com/cosmos/ibc-go/v8/modules/core/04-channel/types"
)

type transferRecorder struct {
	pfmtypes.TransferKeeper
	sequence uint64
	fail     bool
	calls    int
	message  *transfertypes.MsgTransfer
}

func (r *transferRecorder) Transfer(_ context.Context, message *transfertypes.MsgTransfer) (*transfertypes.MsgTransferResponse, error) {
	r.calls++
	copy := *message
	r.message = &copy
	if r.fail {
		return nil, errors.New("synthetic transfer send failure")
	}
	return &transfertypes.MsgTransferResponse{Sequence: r.sequence}, nil
}

func main() {
	for _, name := range []string{
		"default", "override", "nonrefundable", "failed", "retry", "failed-retry", "exhausted",
	} {
		run(name)
	}
}

func run(name string) {
	key := store.NewKVStoreKey(pfmtypes.StoreKey)
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient")).WithBlockTime(time.Unix(123, 456))
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	recorder := &transferRecorder{sequence: 73}
	k := pfmkeeper.NewKeeper(cdc, key, recorder, nil, nil, nil, "")
	defaultTimeout := pfmkeeper.DefaultForwardTransferPacketTimeoutTimestamp
	timeout := defaultTimeout
	maxRetries := uint8(4)
	nonrefundable := false
	metadata := &pfmtypes.ForwardMetadata{Receiver: "remote-receiver", Port: "transfer", Channel: "channel-9"}
	if name == "override" {
		timeout = 23 * time.Second
		maxRetries = 7
		metadata.Next = nextObject(`{ "z": 1.0, "a": [true, {"x":"<>&"}] }`)
	}
	if name == "nonrefundable" {
		nonrefundable = true
	}
	if name == "failed" {
		recorder.fail = true
	}
	if name == "retry" || name == "failed-retry" {
		metadata.Next = nextObject(`{"retry": { "z":2.0, "a":"<>&" }}`)
	}

	packetData := transfertypes.FungibleTokenPacketData{
		Denom: "uatom", Amount: "25", Sender: "source-sender", Receiver: "original-receiver", Memo: "original-memo",
	}
	packetDataBytes := transfertypes.ModuleCdc.MustMarshalJSON(&packetData)
	srcPacket := channeltypes.Packet{
		Data: packetDataBytes, Sequence: 41,
		SourcePort: "transfer", SourceChannel: "channel-1",
		DestinationPort: "transfer", DestinationChannel: "channel-2",
		TimeoutHeight: clienttypes.NewHeight(2, 99), TimeoutTimestamp: 9876543210,
	}
	token := sdk.NewInt64Coin("uatom", 25)
	if name == "exhausted" {
		maxRetries = 0
	}
	err := k.ForwardTransferPacket(ctx, nil, srcPacket, packetData.Sender, "override-receiver", metadata, token, maxRetries, timeout, nil, nonrefundable)
	stored := ctx.KVStore(key)
	target := pfmtypes.RefundPacketKey(metadata.Channel, metadata.Port, recorder.sequence)
	if name == "retry" || name == "failed-retry" || name == "exhausted" {
		if err != nil {
			panic(err)
		}
		packet := channeltypes.Packet{SourcePort: metadata.Port, SourceChannel: metadata.Channel, Sequence: recorder.sequence}
		original, checkErr := k.TimeoutShouldRetry(ctx, packet)
		if name == "exhausted" {
			if checkErr == nil || !stored.Has(target) {
				panic("invalid exhausted retry")
			}
			err = checkErr
		} else {
			if checkErr != nil {
				panic(checkErr)
			}
			k.RemoveInFlightPacket(ctx, packet)
			first := recorder.message
			recorder.calls, recorder.message = 0, nil
			recorder.sequence = 74
			recorder.fail = name == "failed-retry"
			data := transfertypes.FungibleTokenPacketData{
				Denom: first.Token.Denom, Amount: first.Token.Amount.String(),
				Sender: first.Sender, Receiver: first.Receiver, Memo: first.Memo,
			}
			err = k.RetryTimeout(ctx, "channel-10", "transfer", data, original)
			target = pfmtypes.RefundPacketKey("channel-10", "transfer", recorder.sequence)
		}
	}
	fields := "-"
	if msg := recorder.message; msg != nil {
		fields = fmt.Sprintf("%s/%s %s %s %s %s %s %d <%x>", msg.SourcePort, msg.SourceChannel, msg.Token.Denom, msg.Token.Amount, msg.Sender, msg.Receiver, msg.TimeoutHeight.String(), msg.TimeoutTimestamp, msg.Memo)
	}
	keyHex, recordHex := "-", "-"
	if stored.Has(target) {
		keyHex = fmt.Sprintf("%x", target)
		recordHex = fmt.Sprintf("%x", stored.Get(target))
	}
	status := "ok"
	if err != nil {
		status = err.Error()
	}
	fmt.Printf("%s\t%s\t%d\t%s\t%s\t%s\n", name, status, recorder.calls, fields, keyHex, recordHex)
}

func nextObject(raw string) *pfmtypes.JSONObject {
	var next pfmtypes.JSONObject
	if err := json.Unmarshal([]byte(raw), &next); err != nil {
		panic(err)
	}
	return &next
}
