package main

import (
	"encoding/json"

	"github.com/osmosis-labs/osmosis/v33/wasmbinding/bindings"
)

const releaseName = "osmosis-v33"

func decodeMessage(input []byte) decoded {
	var msg bindings.OsmosisMsg
	if err := json.Unmarshal(input, &msg); err != nil {
		return decoded{selection: "decode_error", err: err}
	}
	// Keep this order aligned with wasmbinding.CustomMessenger.DispatchMsg.
	switch {
	case msg.CreateDenom != nil:
		return decoded{selection: "create_denom", body: msg.CreateDenom}
	case msg.MintTokens != nil:
		return decoded{selection: "mint_tokens", body: msg.MintTokens}
	case msg.ChangeAdmin != nil:
		return decoded{selection: "change_admin", body: msg.ChangeAdmin}
	case msg.BurnTokens != nil:
		return decoded{selection: "burn_tokens", body: msg.BurnTokens}
	default:
		return decoded{selection: "unrecognized"}
	}
}

func decodeQuery(input []byte) decoded {
	var query bindings.OsmosisQuery
	if err := json.Unmarshal(input, &query); err != nil {
		return decoded{selection: "decode_error", err: err}
	}
	switch {
	case query.FullDenom != nil:
		return decoded{selection: "full_denom", body: query.FullDenom}
	case query.DenomAdmin != nil:
		return decoded{selection: "denom_admin", body: query.DenomAdmin}
	default:
		return decoded{selection: "unrecognized"}
	}
}
