//go:build ignore

package main

import "github.com/celestiaorg/celestia-app/v11/app"

func accounts() (map[string]bool, map[string]bool) {
	var node app.App
	return node.ModuleAccountAddrs(), node.BlockedAddresses()
}
