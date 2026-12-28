// Compare the SDK's bank SendAuthorization.Accept result and gas consumption.
package main

import (
	"errors"
	"fmt"
	"strings"

	store "cosmossdk.io/store/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	sdkerrors "github.com/cosmos/cosmos-sdk/types/errors"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

func main() {
	a := func(n int64) sdk.Coin { return sdk.NewInt64Coin("uatom", n) }
	b := func(n int64) sdk.Coin { return sdk.NewInt64Coin("uosmo", n) }
	cases := []struct{ limit, amount sdk.Coins }{
		{sdk.Coins{a(8)}, sdk.Coins{a(1)}},
		{sdk.Coins{a(8)}, sdk.Coins{a(8)}},
		{sdk.Coins{a(8)}, sdk.Coins{a(9)}},
		{sdk.Coins{a(8)}, sdk.Coins{b(1)}},
		{sdk.Coins{a(8), b(4)}, sdk.Coins{a(8)}},
		{sdk.Coins{a(8), b(4)}, sdk.Coins{a(3), b(2)}},
		{sdk.Coins{a(8), b(4)}, sdk.Coins{a(8), b(4)}},
		{sdk.Coins{a(8), b(4)}, sdk.Coins{a(8), b(5)}},
		{sdk.Coins{a(3), a(5), b(4)}, sdk.Coins{a(8)}},
	}
	for _, tc := range cases {
		for _, list := range [][]string{nil, {"A"}, {"B", "C"}, {"A", "B", "A", "C"}} {
			for _, to := range []string{"A", "C", "X"} {
				ctx := sdk.Context{}.WithGasMeter(store.NewInfiniteGasMeter())
				auth := bank.SendAuthorization{SpendLimit: tc.limit, AllowList: list}
				msg := bank.MsgSend{ToAddress: to, Amount: tc.amount}
				result, err := auth.Accept(ctx, &msg)
				var status, remainder string
				switch {
				case errors.Is(err, sdkerrors.ErrInsufficientFunds):
					status = "exceeded"
				case errors.Is(err, sdkerrors.ErrUnauthorized):
					status = "denied"
				case err != nil || !result.Accept:
					panic(fmt.Sprintf("unexpected result: %v, %v", result, err))
				case result.Delete:
					status = "delete"
				default:
					status = "update"
					updated := result.Updated.(*bank.SendAuthorization)
					if strings.Join(updated.AllowList, ",") != strings.Join(list, ",") {
						panic("allow list changed")
					}
					remainder = updated.SpendLimit.String()
				}
				fmt.Printf("%s\t%s\t%s\t%s\t%s\t%s\t%d\n", tc.limit, tc.amount, strings.Join(list, ","), to,
					status, remainder, ctx.GasMeter().GasConsumed())
			}
		}
	}
}
