// Trace error ordering through the SDK transaction wrapper.
package main

import (
	"bytes"
	"fmt"
	"strings"

	sdk "github.com/cosmos/cosmos-sdk/types"
	sdkerrors "github.com/cosmos/cosmos-sdk/types/errors"
	tx "github.com/cosmos/cosmos-sdk/types/tx"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

type wrapper interface {
	GetProtoTx() *tx.Tx
	ValidateBasic() error
}

// Include the reason when the SDK uses one error code for both cases.
func classify(err error) string {
	switch {
	case err == nil:
		return "ok"
	case err.Error() == "missing fee":
		return "missing"
	case sdkerrors.ErrInvalidRequest.Is(err):
		return "gas"
	case sdkerrors.ErrInsufficientFee.Is(err):
		if strings.Contains(err.Error(), "invalid fee provided: null") {
			return "nil"
		}
		return "negative"
	case sdkerrors.ErrInvalidAddress.Is(err):
		return "address"
	case sdkerrors.ErrNoSignatures.Is(err):
		return "unsigned"
	case sdkerrors.ErrUnauthorized.Is(err):
		for _, expected := range []int{1, 2} {
			if strings.Contains(err.Error(), fmt.Sprintf("wrong number of signers; expected %d,", expected)) {
				return fmt.Sprintf("expected%d", expected)
			}
		}
	}
	panic(err)
}

func main() {
	cfg := config()
	from := sdk.AccAddress(bytes.Repeat([]byte{1}, 20)).String()
	to := sdk.AccAddress(bytes.Repeat([]byte{2}, 20)).String()
	one := sdk.NewInt64Coin("utest", 1)
	neg := one
	neg.Amount = one.Amount.Neg()
	missing := sdk.Coin{Denom: "uatom"}
	inputs := []struct {
		name  string
		coins sdk.Coins
	}{
		{"none", nil}, {"one", sdk.Coins{one}}, {"zero", sdk.Coins{sdk.NewInt64Coin("utest", 0)}},
		{"nil", sdk.Coins{missing}}, {"negative", sdk.Coins{neg}}, {"both", sdk.Coins{neg, missing}},
	}
	validate := func(fee *tx.Fee, signatures int) string {
		b := cfg.NewTxBuilder()
		if err := b.SetMsgs(&bank.MsgSend{FromAddress: from, ToAddress: to, Amount: sdk.Coins{one}}); err != nil {
			panic(err)
		}
		w := b.GetTx().(wrapper)
		raw := w.GetProtoTx()
		raw.AuthInfo.Fee = fee
		raw.Signatures = make([][]byte, signatures)
		return classify(w.ValidateBasic())
	}
	fmt.Printf("missing\t0\tnone\t0\t%s\n", validate(nil, 0))
	payers := []struct{ name, text string }{{"none", ""}, {"same", from}, {"upper", strings.ToUpper(from)}, {"other", to}, {"invalid", "invalid"}}
	for _, a := range inputs {
		for _, gas := range []uint64{0, tx.MaxGasWanted, tx.MaxGasWanted + 1} {
			for _, payer := range payers {
				for signatures := 0; signatures <= 2; signatures++ {
					fee := &tx.Fee{GasLimit: gas, Amount: a.coins, Payer: payer.text}
					fmt.Printf("%s\t%d\t%s\t%d\t%s\n", a.name, gas, payer.name, signatures, validate(fee, signatures))
				}
			}
		}
	}
}
