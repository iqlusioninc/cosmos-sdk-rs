// Record Tx.GetSigners over real bank messages for the selected SDK.
package main

import (
	"bytes"
	"fmt"
	"strings"
	"unicode"

	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	tx "github.com/cosmos/cosmos-sdk/types/tx"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

// A letter is a distinct account. Uppercase letters encode the same
// bytes with a different spelling of the Bech32 address.
func address(label rune) string {
	raw := bytes.Repeat([]byte{byte(unicode.ToLower(label))}, 20)
	s := sdk.AccAddress(raw).String()
	if unicode.IsUpper(label) {
		return strings.ToUpper(s)
	}
	return s
}

func message(label string) *codectypes.Any {
	var msg sdk.Msg
	if len(label) == 1 {
		msg = &bank.MsgSend{FromAddress: address(rune(label[0])), ToAddress: address('z')}
	} else {
		m := &bank.MsgMultiSend{}
		for _, ch := range label {
			m.Inputs = append(m.Inputs, bank.Input{Address: address(ch)})
		}
		msg = m
	}
	a, err := codectypes.NewAnyWithValue(msg)
	if err != nil {
		panic(err)
	}
	return a
}

func main() {
	for _, group := range []string{"", "a", "b,a", "a,a,a", "a,A,b", "cba", "bac,ac,b", "ac,bA,a,c"} {
		var messages []*codectypes.Any
		if group != "" {
			for _, label := range strings.Split(group, ",") {
				messages = append(messages, message(label))
			}
		}
		for _, payer := range []string{"", "a", "A", "b", "c", "d"} {
			fee := &tx.Fee{}
			if payer != "" {
				fee.Payer = address(rune(payer[0]))
			}
			t := &tx.Tx{Body: &tx.TxBody{Messages: messages}, AuthInfo: &tx.AuthInfo{Fee: fee}}
			var result []byte
			for _, s := range signers(t) {
				if len(s) != 20 || !bytes.Equal(s, bytes.Repeat(s[:1], 20)) {
					panic("unexpected account")
				}
				result = append(result, s[0])
			}
			fmt.Printf("%s\t%s\t%s\n", group, payer, result)
		}
	}
}
