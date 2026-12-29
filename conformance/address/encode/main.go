// Compare raw ConvertAndEncode with the SDK account and address codec.
package main

import (
	"fmt"

	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/types/bech32"
)

func main() {
	for index, prefix := range []string{"celestia", "cosmos", "osmo", "osmovaloper", "cosmosvalcons", "celestiavaloper"} {
		sdk.GetConfig().SetBech32PrefixForAccount(prefix, prefix+"pub")
		for _, n := range []int{0, 1, 2, 19, 20, 21, 31, 32, 33, 63, 64, 127, 128, 254, 255, 256} {
			// Give each prefix distinct bytes, including short addresses, so the
			// SDK's process-wide AccAddress cache cannot reuse a different prefix.
			data := make([]byte, n)
			for pos := range data {
				data[pos] = byte(17*index + 37*pos)
			}
			raw, err := bech32.ConvertAndEncode(prefix, data)
			if err != nil {
				panic(err)
			}
			account := sdk.AccAddress(data).String()
			checkCodec(prefix, data, account)
			if account == "" {
				account = "-"
			}
			fmt.Printf("%s\t%d\t%s\t%s\n", prefix, n, raw, account)
		}
	}
}
