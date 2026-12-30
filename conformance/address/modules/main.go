// List the module-address portion of the application bank policy.
// Some policies retain removed accounts or contain non-SDK keys.
package main

import (
	"fmt"
	"sort"
	"strings"

	"github.com/cosmos/cosmos-sdk/types/bech32"
)

func main() {
	modules, blocked := accounts()
	keys := map[string]bool{}
	for k := range modules {
		keys[k] = true
	}
	for k := range blocked {
		keys[k] = true
	}
	rows := make([]string, 0, len(keys))
	for address := range keys {
		// The Osmosis map also contains raw hex strings, including
		// one with no x. These keys are outside the bank's Bech32 namespace.
		raw := strings.TrimPrefix(address, "0x")
		if !modules[address] && (len(raw) == 40 || len(raw) == 41) && strings.Trim(raw, "0123456789abcdefABCDEF") == "" {
			continue
		}
		_, b, err := bech32.DecodeAndConvert(address)
		if err != nil {
			panic(err)
		}
		if len(b) != 20 {
			panic("unexpected module address width")
		}
		rows = append(rows, fmt.Sprintf("%x\t%t\t%t", b, modules[address], blocked[address]))
	}
	sort.Strings(rows)
	for _, row := range rows {
		fmt.Println(row)
	}
}
