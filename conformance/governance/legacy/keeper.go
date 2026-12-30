package main

import (
	sdkerrors "github.com/cosmos/cosmos-sdk/types/errors"
	types "github.com/cosmos/cosmos-sdk/x/gov/types"
	gov "github.com/cosmos/cosmos-sdk/x/gov/types/v1"
)

const legacy = true

var abci = sdkerrors.ABCIInfo

// v0.46 checks options in ValidateBasic before the message server.
func apply(b ballot) ([]byte, []byte, error) {
	var err error
	opts := b.options
	if b.single {
		err = b.vote().ValidateBasic()
		opts = gov.NewNonSplitVoteOption(b.options[0].Option)
	} else {
		err = b.weighted().ValidateBasic()
	}
	if err != nil {
		return nil, nil, err
	}
	value := gov.NewVote(proposal, voter, opts, metadata)
	raw, err := value.Marshal()
	return types.VoteKey(proposal, voter), raw, err
}
