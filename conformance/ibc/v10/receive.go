package main

import (
	"fmt"

	transfer "github.com/cosmos/ibc-go/v10/modules/apps/transfer/types"
)

// v10 operates on the structured denomination from the decoded packet.
func receive(raw, src, dst string) {
	d := transfer.ExtractDenomFromPath(raw)
	returning := d.HasPrefix("transfer", src)
	if returning {
		d.Trace = d.Trace[1:]
	} else {
		d.Trace = append([]transfer.Hop{transfer.NewHop("transfer", dst)}, d.Trace...)
	}
	fmt.Printf("%s\t%s\t%s\t%s\t%s\t%s\t%t\n", src, dst, raw, d.Base, d.Path(), d.IBCDenom(), returning)
}
