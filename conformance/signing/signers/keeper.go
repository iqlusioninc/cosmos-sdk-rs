package main

import (
	"github.com/cosmos/cosmos-sdk/codec/testutil"
	tx "github.com/cosmos/cosmos-sdk/types/tx"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

func signers(t *tx.Tx) [][]byte {
	cdc := testutil.CodecOptions{}.NewCodec()
	bank.RegisterInterfaces(cdc.InterfaceRegistry())
	result, _, err := t.GetSigners(cdc)
	if err != nil {
		panic(err)
	}
	return result
}
