package main

import (
	"fmt"
	"strings"

	transfer "github.com/cosmos/ibc-go/v8/modules/apps/transfer/types"
)

// In v8 the receiver chooses the direction on the wire string, then parses.
func receive(raw, src, dst string) {
	returning := transfer.ReceiverChainIsSource("transfer", src, raw)
	local := transfer.GetPrefixedDenom("transfer", dst, raw)
	if returning {
		local = strings.TrimPrefix(raw, transfer.GetDenomPrefix("transfer", src))
	}
	d := transfer.ParseDenomTrace(local)
	fmt.Printf("%s\t%s\t%s\t%s\t%s\t%s\t%t\n", src, dst, raw, d.BaseDenom, d.GetFullDenomPath(), d.IBCDenom(), returning)
}
