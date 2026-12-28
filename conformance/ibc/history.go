package main

import (
	"bytes"
	"fmt"
	"strings"
	"time"

	"cosmossdk.io/store/mem"
	storetypes "cosmossdk.io/store/types"
	tmproto "github.com/cometbft/cometbft/proto/tendermint/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	client "github.com/cosmos/ibc-go/v8/modules/core/02-client/types"
	host "github.com/cosmos/ibc-go/v8/modules/core/24-host"
	tm "github.com/cosmos/ibc-go/v8/modules/light-clients/07-tendermint"
)

type logStore struct {
	storetypes.KVStore
	stateKey []byte
	writes   []string
}

func (s *logStore) Set(key, value []byte) {
	var change string
	switch {
	case bytes.Equal(key, host.ClientStateKey()):
		change = "client"
	case bytes.Equal(key, s.stateKey):
		change = "consensus"
	default:
		change = fmt.Sprintf("%x=%x", key, value)
	}
	s.writes = append(s.writes, change)
	s.KVStore.Set(key, value)
}

func headerAt(height int64, nanos int64) *tm.Header {
	return &tm.Header{SignedHeader: &tmproto.SignedHeader{Header: &tmproto.Header{
		Height: height, ChainID: "remote-5", Time: time.Unix(0, nanos).UTC(),
		AppHash: bytes.Repeat([]byte{1}, 32), NextValidatorsHash: bytes.Repeat([]byte{2}, 32),
	}}}
}

// This oracle exercises the storage and time-order rules after header
// verification. The in-memory headers do not serve as signed test vectors.
func historyRows() {
	registry := codectypes.NewInterfaceRegistry()
	tm.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	ctx := sdk.Context{}.WithBlockHeight(64).WithChainID("host-9").WithBlockTime(time.Unix(0, 555).UTC())
	for _, c := range []struct {
		height, nanos int64
		conflict      bool
	}{
		{5, 99, false}, {5, 100, false},
		{10, 100, false}, {10, 100, true},
		{20, 99, false}, {20, 100, false}, {20, 101, false},
		{20, 200, false}, {20, 299, false}, {20, 300, false}, {20, 301, false},
		{30, 300, false}, {30, 300, true},
		{40, 299, false}, {40, 300, false}, {40, 301, false},
	} {
		store := mem.NewStore()
		cs := tm.ClientState{ChainId: "remote-5", TrustingPeriod: time.Hour}
		for _, h := range []int64{10, 30} {
			cs.LatestHeight = client.NewHeight(5, uint64(h))
			cs.UpdateState(ctx, cdc, store, headerAt(h, 10*h))
		}
		candidate := headerAt(c.height, c.nanos)
		if c.conflict {
			candidate.Header.AppHash[0]++
		}
		changes := &logStore{KVStore: store, stateKey: host.ConsensusStateKey(candidate.GetHeight())}
		status := "conflict"
		if !cs.CheckForMisbehaviour(ctx, cdc, changes, candidate) {
			status = "accepted"
			cs.UpdateState(ctx, cdc, changes, candidate)
		}
		latest := client.MustUnmarshalClientState(cdc, store.Get(host.ClientStateKey())).(*tm.ClientState).LatestHeight
		trace := strings.Join(changes.writes, ",")
		if trace == "" {
			trace = "-"
		}
		fmt.Printf("%d\t%d\t%t\t%s\t%s\t%s\n", c.height, c.nanos, c.conflict, status, latest, trace)
	}
}

type pruneStore struct {
	*logStore
	deleted []string
}

func (s *pruneStore) Delete(key []byte) {
	if len(s.writes) != 0 {
		panic("pruning after update writes")
	}
	s.deleted = append(s.deleted, fmt.Sprintf("%x", host.FullClientKey("07-tendermint-9", key)))
	s.KVStore.Delete(key)
}

// Exercise UpdateState with a duplicate of the oldest state, a duplicate of
// the tip, and a new tip. Even with both entries expired it prunes one.
func pruningRows() {
	registry := codectypes.NewInterfaceRegistry()
	tm.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	ctx := sdk.Context{}.WithBlockHeight(64).WithChainID("host-9").WithBlockTime(time.Unix(0, 0).UTC())
	for _, height := range []int64{10, 30, 40} {
		for _, now := range []int64{99, 149, 150, 151, 350, 500} {
			store := mem.NewStore()
			cs := tm.ClientState{ChainId: "remote-5", TrustingPeriod: 50 * time.Nanosecond}
			for _, h := range []int64{10, 30} {
				cs.LatestHeight = client.NewHeight(5, uint64(h))
				cs.UpdateState(ctx, cdc, store, headerAt(h, h*10))
			}
			update := headerAt(height, height*10)
			wrapped := &pruneStore{logStore: &logStore{KVStore: store, stateKey: host.ConsensusStateKey(update.GetHeight())}}
			block := ctx.WithBlockTime(time.Unix(0, now).UTC())
			expired := cs.IsExpired(time.Unix(0, 100).UTC(), block.BlockTime())
			cs.UpdateState(block, cdc, wrapped, update)
			keys := strings.Join(wrapped.deleted, ",")
			if keys == "" {
				keys = "-"
			}
			latest := client.MustUnmarshalClientState(cdc, store.Get(host.ClientStateKey())).(*tm.ClientState).LatestHeight
			fmt.Printf("%d\t%d\t%t\t%s\t%d\t%s\n", height, now, expired, latest, len(wrapped.writes), keys)
		}
	}
}
