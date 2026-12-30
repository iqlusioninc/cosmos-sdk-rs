//go:build ignore

package main

import "github.com/cosmos/gaia/v29/app"

func accounts() (map[string]bool, map[string]bool) {
	var node gaia.GaiaApp
	// The Gaia method changes the map it receives.
	return node.ModuleAccountAddrs(), node.BlockedModuleAccountAddrs(node.ModuleAccountAddrs())
}
