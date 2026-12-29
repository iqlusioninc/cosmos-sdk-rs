// Compare the typed PacketMetadata decoding performed after the map check.
package main

import (
	"encoding/hex"
	"encoding/json"
	"fmt"
	"strconv"

	pfm "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward/types"
)

func main() {
	for _, src := range []string{
		`null`, `0`, `"route"`, `[]`,
		`{}`, `{"forward":null}`, `{"forward":{}}`, `{"Forward":{}}`,
		`{"FORWARD":{"Receiver":"alice","PORT":"transfer","CHANNEL":"channel-9","TIMEOUT":"1m","RETRIEſ":2,"NeXt":true}}`,
		`{"forward":{"receiver":"bob","port":"transfer","channel":"channel-0","timeout":19.8,"retries":0,"next":{"z":1,"z":3,"a":-0}}}`,
		`{"forward":{"receiver":"b","timeout":100,"retries":255},"FORWARD":{"receiver":null,"port":"c","retries":null}}`,
		`{"forward":{"receiver":"x","next":{"a":0}},"Forward":null,"forward":{"channel":"y"}}`,
		`{"forward":{"receiver":"a"},"Forward":null}`,
		`{"forward":{"retries":1,"RETRIES":null,"retries":2,"next":"x","next":null}}`,
		`{"forward":{"next":{"a":1},"next":{"b":2}}}`,
		`{"forward":{"next":" hello "}}`, `{"forward":{"next":"{ \"x\": 2 }"}}`,
		`{"forward":{"next":[ 2.0, 3e2 ]}}`, `{"forward":{"next":false}}`,
		`{"forward":{"next":"bad","next":{"ok":1}}}`,
		`{"forward":{"receiver":"\ud800","port":"\u0000","channel":"\ufeff"}}`,
		`{"forward":{"memo":"ignored","other":-0.125,"channel":"ch","timeout":"0","retries":null}}`,
		`{"forward":false}`, `{"forward":0}`, `{"forward":[]}`, `{"FORWARD":"bad"}`,
		`{"forward":{"receiver":1}}`, `{"forward":{"channel":{}}}`,
		`{"forward":{"port":true}}`, `{"forward":{"port":false,"receiver":2}}`,
		`{"forward":{"retries":-0}}`, `{"forward":{"retries":256}}`, `{"forward":{"retries":{}}}`,
		`{"forward":{"retries":"3"}}`, `{"forward":{"retries":1.0}}`, `{"forward":{"retries":1e2}}`,
		`{"forward":{"retries":true,"timeout":"nonsense"}}`,
		`{"forward":{"timeout":null}}`, `{"forward":{"receiver":2,"timeout":"1x"}}`,
		`{"forward":true,"Forward":{"timeout":"1s"}}`,
		`{"forward":{"retries":-1},"forward":{"retries":1}}`,
		`{"forward":{"port":"abc","channel":"ch","retries":2},"forward":{"receiver":"alice"}}`,
		`{"forward":{"receiver":"世界","channel":"channel-3","port":"transfer","timeout":"1µs","next":null}}`,
	} {
		var meta pfm.PacketMetadata
		err := json.Unmarshal([]byte(src), &meta)
		if err != nil {
			fmt.Printf("%x\terr:%s\n", src, err)
			continue
		}
		d := meta.Forward
		if d == nil {
			fmt.Printf("%x\tnil\n", src)
			continue
		}
		retries, next := "none", "none"
		if d.Retries != nil {
			retries = strconv.Itoa(int(*d.Retries))
		}
		if d.Next != nil {
			if raw, ok := any(d.Next).(interface{ Memo() string }); ok {
				next = "bytes:" + hex.EncodeToString([]byte(raw.Memo()))
			} else if out, err := json.Marshal(d.Next); err != nil {
				next = "invalid"
			} else {
				next = "bytes:" + hex.EncodeToString(out)
			}
		}
		fmt.Printf("%x\t%x,%x,%x,%d,%s,%s\n", src, d.Receiver, d.Port, d.Channel, d.Timeout, retries, next)
	}
}
