// Capture identifier diagnostics and next-hop validation in the host's Go build.
package main

import (
	"encoding/json"
	"fmt"
	"strings"

	pfm "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward/types"
)

func main() {
	for _, route := range []struct{ receiver, port, channel, next string }{
		{"", "", "", "null"},
		{"alice", "", "", "null"},
		{"alice", " \t", "channel-7", "null"},
		{"alice", "x", "channel-7", "null"},
		{"alice", "a/b", "channel-7", "null"},
		{"alice", "p!", "channel-7", "null"},
		{"alice", "é", "channel-7", "null"},
		{"alice", strings.Repeat("p", 128), "channel-7", "null"},
		{"alice", strings.Repeat("p", 129), "channel-7", "null"},
		{"alice", "transfer", "", "null"},
		{"alice", "transfer", "ch", "null"},
		{"alice", "transfer", "ch/", "null"},
		{"alice", "transfer", "channel!", "null"},
		{"alice", "transfer", strings.Repeat("c", 64), "null"},
		{"alice", "transfer", strings.Repeat("c", 65), "null"},
		{"alice", "transfer", "channel-7", "null"},
		{"alice", "transfer", "channel-7", `"not json"`},
		{"alice", "transfer", "channel-7", `""`},
		{"alice", "transfer", "channel-7", `" {} "`},
		{"alice", "transfer", "channel-7", `{"a":0}`},
		{"alice", "transfer", "channel-7", `false`},
		{"alice", "transfer", "channel-7", `["x"]`},
		{"alice", "transfer", "channel-7", `"1e999"`},
		{"alice", "transfer", "channel-7", `"\u0000"`},
		{"alice", "1+", ".+_-#[]<>", `1.5`},
		{"alice", "transfer", "c/x", `"bad"`},
	} {
		doc := fmt.Sprintf(`{"forward":{"receiver":%q,"port":%q,"channel":%q,"next":%s}}`, route.receiver, route.port, route.channel, route.next)
		var meta pfm.PacketMetadata
		if err := json.Unmarshal([]byte(doc), &meta); err != nil {
			panic(err)
		}
		result := "ok"
		if err := meta.Forward.Validate(); err != nil {
			result = err.Error()
		}
		fmt.Printf("%x\t%x\n", doc, result)
	}
}
