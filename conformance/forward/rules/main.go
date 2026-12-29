// Record the duration and Next decoding used by the selected PFM keeper.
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
		`{}`, `[]`, `null`, `{"Forward":{}}`, `{"forward":null}`,
		`{"forward":true}`, `{"forward":false}`, `{"forward":{}}`,
		`{"forward":0,"forward":null}`, `{"forward":null,"forward":0}`,
		`{"forward":{},"ignored":[1e400]}`, `{"forward":[1e400],"forward":{}}`,
	} {
		var fields map[string]any
		err := json.Unmarshal([]byte(src), &fields)
		fmt.Printf("route\t%x\t%t\n", src, err == nil && fields["forward"] != nil)
	}
	for _, src := range []string{
		"0", "1", "-1", "-0.0", "1.9", "-1.9", "1e6", "1e-400",
		"9007199254740993", "9223372036854774784", "-9223372036854775808",
		"9223372036854775808", "-1e20", "1e400", "false", "null", "[]", "{}",
		`"0"`, `"2m30s"`, `"1.5s"`, `"-2ms"`, `"10µs"`, `"3us"`, `"1.000000001s"`, `"bad"`, `"1"`, `"999999999h"`,
	} {
		var d pfm.Duration
		err := json.Unmarshal([]byte(src), &d)
		result := strconv.FormatInt(int64(d), 10)
		if err != nil {
			result = "err:" + err.Error()
		}
		fmt.Printf("timeout\t%x\t%s\n", src, result)
	}
	for _, src := range []string{
		`null`, `{}`, `{"b":1.0, "a":2e1, "b":-0.0}`, `[]`, `[2.00, 0, "a<>"]`, `true`, `1.5`,
		`"{  \"a\": \"<>&\" }"`, `" { \"z\": 3.0, \"x\": 1 } "`, `"null"`, `""`, `"hello"`,
		`{"k":1e400, "b":0.1}`, `{"a":1.0,"x":{"x":4, "a":1},"a":2}`,
	} {
		var d pfm.ForwardMetadata
		if err := json.Unmarshal([]byte("{\"next\":"+src+"}"), &d); err != nil {
			panic(err)
		}
		result := "none"
		if d.Next != nil {
			if raw, ok := any(d.Next).(interface{ Memo() string }); ok {
				result = "bytes:" + hex.EncodeToString([]byte(raw.Memo()))
			} else {
				wire, err := json.Marshal(d.Next)
				if err != nil {
					result = "invalid"
				} else {
					result = "bytes:" + hex.EncodeToString(wire)
				}
			}
		}
		fmt.Printf("next\t%x\t%s\n", src, result)
	}
}
