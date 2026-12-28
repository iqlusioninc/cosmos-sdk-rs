// Print the data roots used by CometBFT v0.38.27 in Gaia and Osmosis.
package main

import (
	"fmt"
	"strings"

	"github.com/cometbft/cometbft/types"
)

func main() {
	inner := types.Tx("stake")
	indexed := types.Tx("\x0a\x05stake\x1a\x04INDX")
	for _, txs := range []types.Txs{
		{}, {inner}, {indexed}, {inner, indexed},
		{indexed, inner, indexed}, {nil}, {nil, inner, {}, indexed},
	} {
		values := make([]string, 0, len(txs))
		for _, tx := range txs {
			values = append(values, fmt.Sprintf("0x%x", []byte(tx)))
		}
		fmt.Printf("%s\t%x\n", strings.Join(values, ","), txs.Hash())
	}
}
