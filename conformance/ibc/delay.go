package main

import (
	"bytes"
	"errors"
	"fmt"
	"math"
	"time"

	"cosmossdk.io/store/mem"
	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	client "github.com/cosmos/ibc-go/v8/modules/core/02-client/types"
	ibcerr "github.com/cosmos/ibc-go/v8/modules/core/errors"
	tm "github.com/cosmos/ibc-go/v8/modules/light-clients/07-tendermint"
)

var proofHeight = client.NewHeight(5, 77)

type delayStore struct {
	store.KVStore
	reads string
}

func (s *delayStore) Get(key []byte) []byte {
	switch {
	case bytes.HasSuffix(key, tm.ProcessedTimeKey(proofHeight)):
		s.reads += "t"
	case bytes.HasSuffix(key, tm.ProcessedHeightKey(proofHeight)):
		s.reads += "h"
	}
	return s.KVStore.Get(key)
}

type delayCase struct {
	nanos, blocks               uint64
	haveTime, haveHeight        bool
	processed, revision, height uint64
}

func (c delayCase) populate(s store.KVStore) {
	if c.haveTime {
		tm.SetProcessedTime(s, proofHeight, c.processed)
	}
	if c.haveHeight {
		tm.SetProcessedHeight(s, proofHeight, client.NewHeight(c.revision, c.height))
	}
}

// The time and block checks precede the path type check. Use an absent
// path as a stopping point and never treat it as a verified packet.
func delayResult(err error, reads string) string {
	switch {
	case errors.Is(err, ibcerr.ErrInvalidType):
		return "ready"
	case errors.Is(err, tm.ErrProcessedTimeNotFound):
		return "missing-time"
	case errors.Is(err, tm.ErrProcessedHeightNotFound):
		return "missing-height"
	case errors.Is(err, tm.ErrDelayPeriodNotPassed):
		if reads == "t" {
			return "time"
		}
		return "height"
	default:
		panic(fmt.Sprintf("unexpected client outcome: %v", err))
	}
}

func delayRows() {
	registry := codectypes.NewInterfaceRegistry()
	tm.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	ctx := sdk.Context{}.WithChainID("host-9").WithBlockHeight(64).WithBlockTime(time.Unix(0, 555).UTC())
	for _, c := range []delayCase{
		{0, 0, false, false, 0, 0, 0},
		{1, 0, false, false, 0, 0, 0},
		{0, 1, false, false, 0, 0, 0},
		{1, 1, false, true, 0, 9, 64},
		{1, 1, true, false, 554, 0, 0},
		{1, 1, true, false, 555, 0, 0},
		{5, 0, true, false, 549, 0, 0},
		{5, 0, true, false, 550, 0, 0},
		{5, 0, true, false, 551, 0, 0},
		{0, 5, false, true, 0, 9, 58},
		{0, 5, false, true, 0, 9, 59},
		{0, 5, false, true, 0, 9, 60},
		{1, 1, true, true, 555, 9, 64},
		{1, 1, true, true, 554, 9, 64},
		{1, 1, true, true, 554, 9, 63},
		{1, 1, true, true, 554, 8, 99},
		{1, 1, true, true, 554, 10, 1},
		{2, 0, true, false, math.MaxUint64, 0, 0},
		{0, 2, false, true, 0, 9, math.MaxUint64},
		{2, 2, true, true, math.MaxUint64, 9, math.MaxUint64},
		{math.MaxUint64, 1 << 63, true, true, 1, 9, 1},
	} {
		var expected string
		for _, membership := range []bool{true, false} {
			s := &delayStore{KVStore: mem.NewStore()}
			err := c.verify(ctx, s, cdc, membership)
			result := fmt.Sprintf("%s\t%s", s.reads, delayResult(err, s.reads))
			if membership {
				expected = result
			} else if expected != result {
				panic("different delay checks")
			}
		}
		fmt.Printf("%d\t%d\t%t\t%t\t%d\t%d\t%d\t%s\n", c.nanos, c.blocks, c.haveTime, c.haveHeight, c.processed, c.revision, c.height, expected)
	}
}

// Use the same runtime expression as ibc-go's connection keeper. The
// out-of-range float conversion is architecture dependent in Go.
func blockRows() {
	for _, tc := range [][2]uint64{
		{0, 0}, {1, 0}, {0, 1}, {1, 5}, {10, 5}, {11, 5},
		{1<<53 + 1, 1 << 53}, {1<<53 + 2, 1 << 53},
		{1<<63 - 1, 1}, {1 << 63, 1}, {math.MaxUint64 - 1024, 1},
		{math.MaxUint64 - 1023, 1}, {math.MaxUint64, 1},
		{math.MaxUint64, 2}, {math.MaxUint64, 3}, {math.MaxUint64, math.MaxUint64},
	} {
		timeDelay, expectedTimePerBlock := tc[0], tc[1]
		var blocks uint64
		if expectedTimePerBlock != 0 {
			blocks = uint64(math.Ceil(float64(timeDelay) / float64(expectedTimePerBlock)))
		}
		fmt.Printf("%d\t%d\t%d\n", timeDelay, expectedTimePerBlock, blocks)
	}
}
