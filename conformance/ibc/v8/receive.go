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

// V8 decides from the complete packet denomination.
func send(channel, path, base string) (string, bool) {
	full := transfer.DenomTrace{Path: path, BaseDenom: base}.GetFullDenomPath()
	return full, !transfer.SenderChainIsSource("transfer", channel, full)
}

// Refunds reconstruct the original coin and reverse the packet movement.
func refund(raw, src string) {
	d := transfer.ParseDenomTrace(raw)
	unescrow := transfer.SenderChainIsSource("transfer", src, raw)
	fmt.Printf("%s\t%s\t%s\t%s\t%s\t%t\n", src, raw, d.BaseDenom, d.GetFullDenomPath(), d.IBCDenom(), unescrow)
}

func decodePacketJSON(raw []byte) (*transfer.FungibleTokenPacketData, error) {
	var d transfer.FungibleTokenPacketData
	err := transfer.ModuleCdc.UnmarshalJSON(raw, &d)
	return &d, err
}
