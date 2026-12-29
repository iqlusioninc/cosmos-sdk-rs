// Print the JSON bytes that packet forwarding stores in the next packet.
// Use the middleware and orderedmap selected by the application's go.mod.
package main

import (
	"encoding/json"
	"fmt"

	pfm "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward/types"
)

func main() {
	for _, raw := range []string{
		`"{ \"y\": 2.0, \"x\": [true, null] }"`, `" \n {\"x\": \"<>&\"} "`,
		`"1.50"`, `"\"a b\""`, `"not json"`, `""`, `"{}{}"`,
		`null`, `false`, `true`, `1.50`, `1e400`,
		`[1.50, {"y": 1, "x": -0.0}, "<>&"]`, `[]`, `{}`,
		`{"a":1,"b":2,"c":3,"b":4,"a":5}`,
		`{"k":{"x":1,"y":2},"\u006b":{"z":3,"b":1}}`,
		`{"c":{"q":1},"b":"a","c":1}`,
		`{"a":1,"a":{"z":0,"b":2}}`,
		`{"z":{"y":1.0,"x":1e21},"b":[3.0,{"y":0,"x":false}]}`,
		`{"z":[[{"z":"<>&","a":"\u2028\u2029"}],["é",null]]}`,
		`{"z":[-0.0,1.50,1e-6,1e-7,1e20,1e21,1000000000000000.25]}`,
		`{"a":1e400,"z":1.50}`, `{"a":1e400,"z":1.50,"a":2}`,
		`{"wasm":{"msg":{"swap":{}},"contract":"dest"}}`,
		`{"forward":{"receiver":"dest","port":"transfer","channel":"channel-0"}}`,
		`{"<>&":"\u003c\u003e\u0026","a":"\"\\\b\f\r\n\t"}`,
		`{"z":"\ud800","a":"\ud83d\ude00"}`,
	} {
		var value pfm.JSONObject
		if err := json.Unmarshal([]byte(raw), &value); err != nil {
			panic(err)
		}
		wire, err := json.Marshal(&value)
		if err != nil {
			fmt.Printf("%x\terr:%s\n", raw, err)
		} else {
			fmt.Printf("%x\t%x\n", raw, wire)
		}
	}
}
