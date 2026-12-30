//go:build ignore

package main

import (
	"github.com/osmosis-labs/osmosis/v33/app"
	"github.com/osmosis-labs/osmosis/v33/app/params"
)

func accounts() (map[string]bool, map[string]bool) {
	params.SetAddressPrefixes()
	var node app.OsmosisApp
	return app.ModuleAccountAddrs(), node.BlockedAddrs()
}
