package main

import (
	"github.com/cosmos/cosmos-sdk/client"
	"github.com/cosmos/cosmos-sdk/codec/testutil"
	authtx "github.com/cosmos/cosmos-sdk/x/auth/tx"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

func config() client.TxConfig {
	cdc := testutil.CodecOptions{}.NewCodec()
	bank.RegisterInterfaces(cdc.InterfaceRegistry())
	return authtx.NewTxConfig(cdc, authtx.DefaultSignModes)
}
