package events_test

import (
	"fmt"
	"os"
	"testing"
	"time"

	sdk "github.com/cosmos/cosmos-sdk/types"
	client "github.com/cosmos/ibc-go/v8/modules/core/02-client/types"
	commitment "github.com/cosmos/ibc-go/v8/modules/core/23-commitment/types"
	tm "github.com/cosmos/ibc-go/v8/modules/light-clients/07-tendermint"
	ibctesting "github.com/cosmos/ibc-go/v8/testing"
)

func TestClientStatus(t *testing.T) {
	chain := ibctesting.NewCoordinator(t, 1).GetChain(ibctesting.GetChainID(1))
	k := chain.GetSimApp().GetIBCKeeper().ClientKeeper
	file, err := os.Create("client-status.tsv")
	if err != nil {
		t.Fatal(err)
	}
	const id = "07-tendermint-29"
	height := client.NewHeight(1, 8)
	current := tm.ClientState{
		ChainId: "source-1", LatestHeight: height,
		TrustingPeriod: time.Hour, UnbondingPeriod: 2 * time.Hour,
		MaxClockDrift: time.Minute, TrustLevel: tm.DefaultTrustLevel,
		ProofSpecs: commitment.GetSDKSpecs(), UpgradePath: []string{"upgrade", "state"},
	}
	for _, frozen := range []client.Height{client.ZeroHeight(), client.NewHeight(0, 1), client.NewHeight(1, 0)} {
		for _, age := range []time.Duration{-1, 0, time.Hour - 1, time.Hour, time.Hour + 1} {
			ctx, _ := chain.GetContext().CacheContext()
			cs := current
			cs.FrozenHeight = frozen
			k.SetClientState(ctx, id, &cs)
			if age >= 0 {
				k.SetClientConsensusState(ctx, id, height, &tm.ConsensusState{Timestamp: ctx.BlockTime().Add(-age)})
			}
			fmt.Fprintf(file, "status\t%s\t%d\t%s\n", frozen, age, k.GetClientStatus(ctx, &cs, id))
		}
	}
	for _, item := range []struct {
		field  string
		change func(*tm.ClientState)
	}{
		{"identical", func(*tm.ClientState) {}},
		{"chain", func(c *tm.ClientState) { c.ChainId = "new-2" }},
		{"frozen", func(c *tm.ClientState) { c.FrozenHeight = height }},
		{"latest", func(c *tm.ClientState) { c.LatestHeight = client.NewHeight(2, 1) }},
		{"trusting", func(c *tm.ClientState) { c.TrustingPeriod++ }},
		{"expiry-flag", func(c *tm.ClientState) { c.AllowUpdateAfterExpiry = true }},
		{"misbehaviour-flag", func(c *tm.ClientState) { c.AllowUpdateAfterMisbehaviour = true }},
		{"trust-numerator", func(c *tm.ClientState) { c.TrustLevel.Numerator++ }},
		{"trust-denominator", func(c *tm.ClientState) { c.TrustLevel.Denominator++ }},
		{"unbonding", func(c *tm.ClientState) { c.UnbondingPeriod++ }},
		{"clock", func(c *tm.ClientState) { c.MaxClockDrift++ }},
		{"proof-count", func(c *tm.ClientState) { c.ProofSpecs = c.ProofSpecs[:1] }},
		{"proof-order", func(c *tm.ClientState) {
			c.ProofSpecs = append(c.ProofSpecs[:0:0], current.ProofSpecs[1], current.ProofSpecs[0])
		}},
		{"upgrade-count", func(c *tm.ClientState) { c.UpgradePath = c.UpgradePath[:1] }},
		{"upgrade-order", func(c *tm.ClientState) { c.UpgradePath = []string{"state", "upgrade"} }},
	} {
		other := current
		item.change(&other)
		fmt.Fprintf(file, "matching\t%s\t%t\n", item.field, tm.IsMatchingClientState(current, other))
	}
	// Confirm the fields retained by a real keeper after a successful recovery.
	const otherID = "07-tendermint-30"
	for _, frozen := range []bool{false, true} {
		ctx, _ := chain.GetContext().CacheContext()
		subject, sub := current, current
		if frozen {
			subject.FrozenHeight = height
		}
		subject.AllowUpdateAfterExpiry = true
		sub.AllowUpdateAfterMisbehaviour = true
		sub.ChainId = "new-2"
		sub.LatestHeight = client.NewHeight(2, 1)
		sub.TrustingPeriod += time.Nanosecond
		k.SetClientState(ctx, id, &subject)
		k.SetClientState(ctx, otherID, &sub)
		k.SetClientConsensusState(ctx, id, height, &tm.ConsensusState{Timestamp: ctx.BlockTime().Add(-2 * time.Hour)})
		k.SetClientConsensusState(ctx, otherID, sub.LatestHeight, &tm.ConsensusState{Timestamp: ctx.BlockTime()})
		store := k.ClientStore(ctx, otherID)
		store.Set(tm.ProcessedTimeKey(sub.LatestHeight), sdk.Uint64ToBigEndian(23))
		store.Set(tm.ProcessedHeightKey(sub.LatestHeight), []byte("1-123"))
		if err := k.RecoverClient(ctx, id, otherID); err != nil {
			t.Fatal(err)
		}
		state, found := k.GetClientState(ctx, id)
		if !found {
			t.Fatal("client missing after recovery")
		}
		cs := state.(*tm.ClientState)
		fmt.Fprintf(file, "recovered\t%t\t%s\t%s\t%d\t%s\t%t\t%t\n", frozen, cs.ChainId, cs.LatestHeight, cs.TrustingPeriod, cs.FrozenHeight, cs.AllowUpdateAfterExpiry, cs.AllowUpdateAfterMisbehaviour)
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
}
