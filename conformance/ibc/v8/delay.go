package main

import (
	"github.com/cosmos/cosmos-sdk/codec"
	sdk "github.com/cosmos/cosmos-sdk/types"
	tm "github.com/cosmos/ibc-go/v8/modules/light-clients/07-tendermint"
)

func (c delayCase) verify(ctx sdk.Context, s *delayStore, cdc codec.BinaryCodec, membership bool) error {
	c.populate(s)
	state := tm.ClientState{LatestHeight: proofHeight}
	if membership {
		return state.VerifyMembership(ctx, s, cdc, proofHeight, c.nanos, c.blocks, nil, nil, nil)
	}
	return state.VerifyNonMembership(ctx, s, cdc, proofHeight, c.nanos, c.blocks, nil, nil)
}
