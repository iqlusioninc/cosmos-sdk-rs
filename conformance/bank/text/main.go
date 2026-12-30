// Capture x/bank's CompactTextString for the metadata event, including
// unvalidated records to distinguish omitted fields from repeated values.
package main

import (
	"fmt"

	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

func main() {
	denom := "factory/alice/unit"
	cases := []struct {
		name   string
		record bank.Metadata
	}{
		{"empty", bank.Metadata{}},
		{"name", bank.Metadata{Name: "Atom"}},
		{"ascii", bank.Metadata{
			Description: "ordinary token", DenomUnits: []*bank.DenomUnit{
				{Denom: "uatom"}, {Denom: "atom", Exponent: 6},
			},
			Base: "uatom", Display: "atom", Name: "Atom", Symbol: "ATOM",
		}},
		{"rich", bank.Metadata{
			Description: "line one\nline two; quote=\"x\"; slash=\\; tab=\t; café",
			DenomUnits: []*bank.DenomUnit{
				{Denom: denom, Aliases: []string{"unit", "unit-alt", "micro-unit"}},
				{Denom: "microunit", Exponent: 6, Aliases: []string{"micro", "small-unit", "nano-unit"}},
			},
			Base: denom, Display: denom, Name: "Café \"unit\"", Symbol: "µ<Ω>",
			URI: "https://example.invalid/μ?x=1&y=2", URIHash: "hash\tvalue",
		}},
		{"units", bank.Metadata{DenomUnits: []*bank.DenomUnit{
			{}, {Exponent: 4294967295, Aliases: []string{"", "a", "", "a"}},
			{Denom: "über", Aliases: []string{"'", "\"", "Ω", "\n"}},
		}}},
		{"controls", bank.Metadata{Description: "\x00\x01\a\b\t\n\v\f\r\x1b\x1f \x7e\x7f", URIHash: "\u2028💡"}},
		{"uri", bank.Metadata{URI: "ipfs://root/a?x=1&y=2"}},
	}
	for _, c := range cases {
		fmt.Printf("%s\t[%s]\n", c.name, c.record.String())
	}
}
