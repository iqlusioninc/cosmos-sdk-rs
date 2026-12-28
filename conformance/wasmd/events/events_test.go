// Generate results alongside the exact keeper events.go from each release.
package keeper

import (
	"fmt"
	"os"
	"strings"
	"testing"

	"github.com/CosmWasm/wasmd/x/wasm/types"
	vm "github.com/CosmWasm/wasmvm/v2/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
)

func TestEvents(t *testing.T) {
	address := sdk.AccAddress([]byte("01234567890123456789"))
	var out strings.Builder
	for _, kind := range []string{"", " ab ", "é", "猫", " swap ", "\talpha\n"} {
		for _, key := range []string{"", " \u00a0", " _key", "_", " amount ", " α\u3000"} {
			for _, value := range []string{"", " \tA\r", " β "} {
				event := vm.Event{Type: kind, Attributes: []vm.EventAttribute{{Key: key, Value: value}}}
				events, err := newCustomEvents(vm.Array[vm.Event]{event}, address)
				fmt.Fprintf(&out, "x%x\tx%x\tx%x\t", kind, key, value)
				if err != nil {
					fmt.Fprintf(&out, "error\tx%x\n", strings.TrimSuffix(err.Error(), ": "+types.ErrInvalidEvent.Error()))
					continue
				}
				e := events[0]
				if len(e.Attributes) != 2 || e.Attributes[0].Key != "_contract_address" || e.Attributes[0].Value != address.String() {
					t.Fatal("missing contract address")
				}
				fmt.Fprintf(&out, "ok\tx%x\tx%x\tx%x\n", e.Type, e.Attributes[1].Key, e.Attributes[1].Value)
			}
		}
	}
	g := types.NewDefaultWasmGasRegister()
	for _, n := range []int{0, 1, 30, 48, 49, 50, 98, 99, 100, 101, 500} {
		text := strings.Repeat("a", n)
		a := vm.EventAttribute{Key: "k", Value: text}
		for count := 0; count <= 3; count++ {
			events := vm.Array[vm.Event]{
				{Type: " swap ", Attributes: []vm.EventAttribute{a}},
				{Type: "猫", Attributes: []vm.EventAttribute{a, a}},
				{Type: "more"},
			}[:count]
			reply := vm.Reply{Result: vm.SubMsgResult{Ok: &vm.SubMsgResponse{Events: events, Data: []byte(text)}}}
			fmt.Fprintf(&out, "gas\t%d\t%d\t%d\t%d\t%d\n", n, count,
				g.EventCosts([]vm.EventAttribute{a}, events), g.ReplyCosts(true, reply), g.ReplyCosts(false, reply))
		}
	}
	if err := os.WriteFile(os.Getenv("COSMOS_WASMD_OUT"), []byte(out.String()), 0600); err != nil {
		t.Fatal(err)
	}
}
