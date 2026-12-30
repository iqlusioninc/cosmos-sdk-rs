package main

import (
	"context"
	"github.com/cosmos/cosmos-sdk/x/bank/keeper"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

func validate(msg *bank.MsgMultiSend) error {
	if len(msg.Inputs) != 1 || len(msg.Outputs) == 0 {
		// Invalid counts must fail in the real message server before accessing a keeper.
		_, err := keeper.NewMsgServerImpl(nil).MultiSend(context.Background(), msg)
		return err
	}
	return bank.ValidateInputOutputs(msg.Inputs[0], msg.Outputs)
}
