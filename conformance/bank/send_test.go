package main

import (
	"fmt"
	"os"
	"strings"
	"testing"

	sdk "github.com/cosmos/cosmos-sdk/types"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

// Keep the keeper and store real. Observe only Has and Get operations,
// independent of the size of the Go graph's parameter encoding.
type bankReads struct {
	bankGasMeter
	calls strings.Builder
}

func (g *bankReads) ConsumeGas(amount uint64, desc string) {
	switch desc {
	case "ReadFlat":
		g.calls.WriteByte('G')
	case "Has":
		g.calls.WriteByte('H')
	}
	g.bankGasMeter.ConsumeGas(amount, desc)
}

func TestSendChecks(t *testing.T) {
	var rows strings.Builder
	for _, fallback := range []bool{true, false} {
		for _, first := range []bool{true, false} {
			ctx, _, k := moduleKeeper()
			k.SetParams(ctx, bank.Params{DefaultSendEnabled: fallback, SendEnabled: []*bank.SendEnabled{
				{Denom: "uaa", Enabled: first}, {Denom: "ucc", Enabled: !first},
			}})
			for _, denoms := range [][]string{nil, {"uaa"}, {"ubb"}, {"ucc"}, {"uaa", "ubb", "ucc"}, {"ucc", "uaa"}, {"uaa", "uaa"}} {
				var request sdk.Coins
				for _, denom := range denoms {
					request = append(request, sdk.NewInt64Coin(denom, 1))
				}
				reads := &bankReads{bankGasMeter: ctx.GasMeter()}
				err := k.IsSendEnabledCoins(ctx.WithGasMeter(reads), request...)
				denied := "-"
				if err != nil {
					var found bool
					denied, _, found = strings.Cut(err.Error(), " transfers are currently disabled")
					if !found {
						t.Fatal(err)
					}
				}
				fmt.Fprintf(&rows, "%t\t%t\t%s\t%s\t%s\n", fallback, first, strings.Join(denoms, ","), reads.calls.String(), denied)
			}
		}
	}
	if err := os.WriteFile(os.Getenv("SEND_FIXTURE"), []byte(rows.String()), 0600); err != nil {
		t.Fatal(err)
	}
}
