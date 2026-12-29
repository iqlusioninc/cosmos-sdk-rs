// Compare native Wasm coin conversion in the two supported Go keepers.
package keeper

import (
	"fmt"
	"os"
	"strings"
	"testing"

	vm "github.com/CosmWasm/wasmvm/v2/types"
)

func TestNativeCoinLists(t *testing.T) {
	var results strings.Builder
	for _, row := range []string{
		"-", "uosmo=0", "uosmo=7", "uatom=7,uatom=0,uatom=1",
		"uosmo=1,uatom=2,ucoin=3,uosmo=4", "ubtc=0,uatom=3,ubtc=2,ueth=0",
		"factory/owner/test=1,ibc/A=5,uatom=9,factory/owner/test=3",
		"osmo=1,OSMO=2,Osmo=3", "coin=340282366920938463463374607431768211455,coin=1",
		"uosmo=0x10,uosmo=010,uatom=+2",
	} {
		var input []vm.Coin
		if row != "-" {
			for _, entry := range strings.Split(row, ",") {
				denom, amount, ok := strings.Cut(entry, "=")
				if !ok {
					t.Fatal(row)
				}
				input = append(input, vm.Coin{Denom: denom, Amount: amount})
			}
		}
		amounts, err := ConvertWasmCoinsToSdkCoins(input)
		if err != nil {
			t.Fatal(row, err)
		}
		var out []string
		for _, amount := range amounts {
			out = append(out, fmt.Sprintf("%s=%s", amount.Denom, amount.Amount))
		}
		if len(out) == 0 {
			out = append(out, "-")
		}
		fmt.Fprintf(&results, "%s\t%s\n", row, strings.Join(out, ","))
	}
	if err := os.WriteFile(os.Getenv("COSMOS_WASMD_OUT")+".coins", []byte(results.String()), 0644); err != nil {
		t.Fatal(err)
	}
}
