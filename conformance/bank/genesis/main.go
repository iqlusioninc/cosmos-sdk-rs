// Compare x/bank GenesisState.Validate's metadata exception across SDKs.
package main

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"strings"

	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

const trace = "transfer/channel-7"

func voucher(path, denom string) bank.Metadata {
	display := path + "/" + denom
	hash := sha256.Sum256([]byte(display))
	return bank.Metadata{
		Name: display + " IBC token", Symbol: strings.ToUpper(denom),
		Description: "IBC token from " + display,
		Base:        "ibc/" + strings.ToUpper(hex.EncodeToString(hash[:])), Display: display,
		DenomUnits: []*bank.DenomUnit{{Denom: denom, Exponent: 0}},
	}
}

func main() {
	for _, name := range []string{
		"ordinary-valid", "ibc-valid", "ibc-wrong-hash", "ibc-wrong-description",
		"ibc-uri", "ibc-uri-hash", "ibc-alias", "ibc-exponent", "ibc-bad-path",
		"ibc-leading-channel", "ibc-extra-unit", "ibc-simple-uppercase", "ibc-channel-plus",
		"ibc-empty-base",
		"ibc-two-hops",
		"ibc-channel-max",
		"ibc-channel-overflow",
		"ibc-channel-leading-zero",
		"ibc-empty-port",
		"ibc-invalid-port",
		"ibc-unit-pair",
		"ibc-symbol",
		"ibc-name",
	} {
		var metadata bank.Metadata
		switch name {
		case "ordinary-valid":
			metadata = bank.Metadata{
				Name: "Atom", Symbol: "ATOM", Base: "uatom", Display: "uatom",
				DenomUnits: []*bank.DenomUnit{{Denom: "uatom", Exponent: 0}},
			}
		default:
			path, denom := trace, "uatom"
			if name == "ibc-bad-path" {
				path = "transfer/notchannel"
			}
			if name == "ibc-leading-channel" {
				denom = "transfer/channel-9/uatom"
			}
			if name == "ibc-simple-uppercase" {
				denom = "\u1f80foo"
			}
			if name == "ibc-channel-plus" {
				path = "transfer/channel-+1"
			}
			switch name {
			case "ibc-empty-base":
				path, denom = "transfer/channel-7", ""
			case "ibc-two-hops":
				path, denom = "transfer/channel-7/port._+-#[]<>/channel-4", "factory/alice/token"
			case "ibc-channel-max":
				path, denom = "transfer/channel-18446744073709551615", "uatom"
			case "ibc-channel-overflow":
				path, denom = "transfer/channel-18446744073709551616", "uatom"
			case "ibc-channel-leading-zero":
				path, denom = "transfer/channel-00000000000000000007", "uatom"
			case "ibc-empty-port":
				path, denom = "/channel-1", "uatom"
			case "ibc-invalid-port":
				path, denom = "p@rt/channel-2", "uatom"
			case "ibc-unit-pair":
				path, denom = "transfer/channel-7", "burn/channel-7"
			}
			metadata = voucher(path, denom)
		}
		if name == "ibc-name" {
			metadata.Name = "wrong"
		}
		if name == "ibc-symbol" {
			metadata.Symbol = "wrong"
		}
		if name == "ibc-wrong-hash" {
			metadata.Base = "ibc/" + strings.Repeat("A", 64)
		}
		if name == "ibc-wrong-description" {
			metadata.Description = "IBC token"
		}
		if name == "ibc-uri" {
			metadata.URI = "https://example.invalid/token"
		}
		if name == "ibc-uri-hash" {
			metadata.URIHash = "deadbeef"
		}
		if name == "ibc-alias" {
			metadata.DenomUnits[0].Aliases = []string{"atom"}
		}
		if name == "ibc-exponent" {
			metadata.DenomUnits[0].Exponent = 1
		}
		if name == "ibc-extra-unit" {
			metadata.DenomUnits = append(metadata.DenomUnits, &bank.DenomUnit{Denom: "atom", Exponent: 6})
		}

		genesis := bank.DefaultGenesisState()
		genesis.DenomMetadata = []bank.Metadata{metadata}
		result := "ok"
		if err := genesis.Validate(); err != nil {
			result = "error"
		}
		fmt.Printf("%s\t%s\n", name, result)
	}
}
