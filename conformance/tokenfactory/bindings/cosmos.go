package main

import (
	"encoding/json"

	"github.com/cosmos/tokenfactory/x/tokenfactory/bindings/types"
)

const releaseName = "gaia-tokenfactory-v0.53.5"

func decodeMessage(input []byte) decoded {
	var msg types.TokenFactoryMsg
	if err := json.Unmarshal(input, &msg); err != nil {
		return decoded{selection: "decode_error", err: err}
	}
	// Keep this order aligned with x/tokenfactory/bindings/message_plugin.go.
	switch {
	case msg.CreateDenom != nil:
		return decoded{selection: "create_denom", body: msg.CreateDenom}
	case msg.MintTokens != nil:
		return decoded{selection: "mint_tokens", body: msg.MintTokens}
	case msg.ChangeAdmin != nil:
		return decoded{selection: "change_admin", body: msg.ChangeAdmin}
	case msg.BurnTokens != nil:
		return decoded{selection: "burn_tokens", body: msg.BurnTokens}
	case msg.SetMetadata != nil:
		return decoded{selection: "set_metadata", body: msg.SetMetadata}
	case msg.ForceTransfer != nil:
		return decoded{selection: "force_transfer", body: msg.ForceTransfer}
	default:
		return decoded{selection: "unrecognized"}
	}
}
