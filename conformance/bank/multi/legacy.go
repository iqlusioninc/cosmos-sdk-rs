package main

import bank "github.com/cosmos/cosmos-sdk/x/bank/types"

func validate(msg *bank.MsgMultiSend) error { return msg.ValidateBasic() }
