//go:build ignore

package main

import (
	"github.com/celestiaorg/celestia-app/v4/app"
	sdk "github.com/cosmos/cosmos-sdk/types"
)

func accounts() (map[string]bool, map[string]bool) {
	// The v4 to v6 bank maps use the encoded address as a new module name.
	config := sdk.GetConfig()
	if config.GetBech32AccountAddrPrefix() != "celestia" {
		config.SetBech32PrefixForAccount("celestia", "celestiapub")
	}
	var node app.App
	return node.ModuleAccountAddrs(), node.BlockedAddresses()
}
