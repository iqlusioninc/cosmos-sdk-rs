package events_test

import (
	"bytes"
	"fmt"
	"os"
	"testing"
	"time"

	errorsmod "cosmossdk.io/errors"
	sdk "github.com/cosmos/cosmos-sdk/types"
	client "github.com/cosmos/ibc-go/v8/modules/core/02-client/types"
	tm "github.com/cosmos/ibc-go/v8/modules/light-clients/07-tendermint"
	ibctesting "github.com/cosmos/ibc-go/v8/testing"
)

func TestRecovery(t *testing.T) {
	chain := ibctesting.NewCoordinator(t, 1).GetChain(ibctesting.GetChainID(1))
	k := chain.GetSimApp().GetIBCKeeper().ClientKeeper
	file, err := os.Create("recovery.tsv")
	if err != nil {
		t.Fatal(err)
	}
	write := func(input string, err error) {
		if err == nil {
			fmt.Fprintf(file, "%s\tok\n", input)
			return
		}
		space, code, _ := errorsmod.ABCIInfo(err, false)
		fmt.Fprintf(file, "%s\t%s/%d\t%s\n", input, space, code, err.Error())
	}

	const subject = "07-tendermint-71"
	const substitute = "07-tendermint-72"
	signer := sdk.AccAddress(bytes.Repeat([]byte{0x55}, 20)).String()
	for _, pair := range [][2]string{
		{subject, substitute}, {subject, subject},
		{"a", "a"}, {"short-1", "short-2"}, {"bad/id", subject},
		{"", ""}, {subject, ""}, {subject, "a"},
		{subject, "invalid-client/id"}, {"", "invalid-client/id"},
		{"09-localhost", "07-tendermint-0"},
	} {
		msg := client.MsgRecoverClient{Signer: signer, SubjectClientId: pair[0], SubstituteClientId: pair[1]}
		write(fmt.Sprintf("ids\t%s\t%s", pair[0], pair[1]), msg.ValidateBasic())
	}

	// Start with two in-memory Tendermint clients. The keeper's admission
	// order is visible when both the status and the height would fail.
	statuses := []string{"Active", "Frozen", "Expired"}
	for _, old := range statuses {
		for _, next := range statuses {
			for _, h := range []client.Height{
				client.NewHeight(1, 7), client.NewHeight(1, 8), client.NewHeight(1, 9), client.NewHeight(2, 1),
			} {
				ctx, _ := chain.GetContext().CacheContext()
				create := func(id, status string, height client.Height) {
					state := &tm.ClientState{
						ChainId:        fmt.Sprintf("source-%d", height.RevisionNumber),
						TrustingPeriod: time.Hour, LatestHeight: height,
					}
					current := ctx.BlockTime()
					if status == "Frozen" {
						state.FrozenHeight = height
					}
					if status == "Expired" {
						current = current.Add(-2 * time.Hour)
					}
					k.SetClientState(ctx, id, state)
					k.SetClientConsensusState(ctx, id, height, &tm.ConsensusState{Timestamp: current})
					store := k.ClientStore(ctx, id)
					store.Set(tm.ProcessedTimeKey(height), sdk.Uint64ToBigEndian(1))
					store.Set(tm.ProcessedHeightKey(height), []byte("1-1"))
				}
				create(subject, old, client.NewHeight(1, 8))
				create(substitute, next, h)
				write(fmt.Sprintf("keeper\t%s\t%s\t%s", old, next, h), k.RecoverClient(ctx, subject, substitute))
			}
		}
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
}
