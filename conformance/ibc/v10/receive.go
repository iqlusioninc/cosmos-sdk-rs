package main

import (
	"encoding/json"
	"fmt"
	"strings"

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

// V10 checks the first stored hop, even when the base contains slashes.
func send(channel, path, base string) (string, bool) {
	d := transfer.Denom{Base: base}
	if path != "" {
		parts := strings.Split(path, "/")
		for i := 0; i < len(parts); i += 2 {
			d.Trace = append(d.Trace, transfer.NewHop(parts[i], parts[i+1]))
		}
	}
	return d.Path(), d.HasPrefix("transfer", channel)
}

// The decoded packet keeps its first hop when restoring local supply.
func refund(raw, src string) {
	d := transfer.ExtractDenomFromPath(raw)
	unescrow := !d.HasPrefix("transfer", src)
	fmt.Printf("%s\t%s\t%s\t%s\t%s\t%t\n", src, raw, d.Base, d.Path(), d.IBCDenom(), unescrow)
}

func decodePacketJSON(raw []byte) (*transfer.FungibleTokenPacketData, error) {
	var data any = &transfer.FungibleTokenPacketData{}
	if err := json.Unmarshal(raw, &data); err != nil || data == nil {
		return nil, err
	}
	return data.(*transfer.FungibleTokenPacketData), nil
}
