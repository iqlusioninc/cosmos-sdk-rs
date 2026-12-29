// Exercise the real wasmd dispatcher with an observed cache and reply target.
package keeper

import (
	"bytes"
	"fmt"
	"os"
	"strings"
	"testing"

	errorsmod "cosmossdk.io/errors"
	"cosmossdk.io/log"
	store "cosmossdk.io/store/types"
	"github.com/CosmWasm/wasmd/x/wasm/types"
	vm "github.com/CosmWasm/wasmvm/v2/types"
	codec "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
)

type embeddedCache = store.CacheMultiStore
type observedCache struct {
	embeddedCache
	commits int
}

func (c *observedCache) CacheMultiStore() store.CacheMultiStore { return c }
func (c *observedCache) Write()                                 { c.commits++ }

type observedCall struct {
	failure    error
	withEvents bool
	replies    []vm.Reply
}

func (c *observedCall) DispatchMsg(ctx sdk.Context, _ sdk.AccAddress, _ string, _ vm.CosmosMsg) ([]sdk.Event, [][]byte, [][]*codec.Any, error) {
	if c.withEvents {
		ctx.EventManager().EmitEvents(sdk.Events{
			sdk.NewEvent("child", sdk.NewAttribute("z", "3"), sdk.NewAttribute("a", "2"), sdk.NewAttribute("a", "1")),
			sdk.NewEvent("message", sdk.NewAttribute("skip", "manager")),
			sdk.NewEvent("Message"),
		})
		return []sdk.Event{
			sdk.NewEvent("message", sdk.NewAttribute("skip", "returned")),
			sdk.NewEvent("returned", sdk.NewAttribute("Ω", "4"), sdk.NewAttribute("z", "5")),
		}, nil, nil, c.failure
	}
	ctx.EventManager().EmitEvent(sdk.NewEvent("child"))
	return nil, nil, nil, c.failure
}
func (c *observedCall) reply(_ sdk.Context, _ sdk.AccAddress, r vm.Reply) ([]byte, error) {
	c.replies = append(c.replies, r)
	return []byte("handled"), nil
}

func TestSubmessageVectors(t *testing.T) {
	deterministic := types.MarkErrorDeterministic(errorsmod.Wrap(types.ErrExecuteFailed, "rejected"))
	var out strings.Builder
	for _, msg := range []vm.SubMsg{
		{ReplyOn: vm.ReplyNever}, {ReplyOn: vm.ReplySuccess},
		{ReplyOn: vm.ReplyError}, {ReplyOn: vm.ReplyAlways},
	} {
		msg.ID = 17
		msg.Payload = []byte{4, 5, 6}
		for _, sample := range []struct {
			name    string
			failure error
		}{
			{"success", nil},
			{"execution", deterministic},
			{"reply", errorsmod.Wrap(deterministic, "reply")},
			{"ordinary", errorsmod.Wrap(types.ErrExecuteFailed, "redacted")},
			{"unknown", fmt.Errorf("other")},
		} {
			cache := &observedCache{}
			ctx := sdk.Context{}.WithMultiStore(cache).WithLogger(log.NewNopLogger()).
				WithEventManager(sdk.NewEventManager()).WithGasMeter(store.NewInfiniteGasMeter())
			call := &observedCall{failure: sample.failure}
			dispatcher := NewMessageDispatcher(call, call)
			data, err := dispatcher.DispatchSubmessages(ctx, sdk.AccAddress(bytes.Repeat([]byte{1}, 20)), "", []vm.SubMsg{msg})
			if cache.commits != len(ctx.EventManager().Events()) {
				t.Fatal("child events and cache diverged")
			}
			action, text := "continue", "-"
			switch {
			case err != nil:
				if len(call.replies) != 0 || sample.failure == nil {
					t.Fatal("unexpected abort")
				}
				action = "abort"
			case len(call.replies) > 0:
				if len(call.replies) != 1 || string(data) != "handled" {
					t.Fatal("missing reply data")
				}
				r := call.replies[0]
				if r.ID != msg.ID || !bytes.Equal(r.Payload, msg.Payload) || r.GasUsed != 0 {
					t.Fatal("unexpected reply envelope")
				}
				action = "success"
				if r.Result.Ok == nil {
					action, text = "error", r.Result.Err
				}
			}
			fmt.Fprintf(&out, "%s\t%s\t%d\t%s\t%s\n", msg.ReplyOn.String(), sample.name, cache.commits, action, text)
		}
	}
	if err := os.WriteFile(os.Getenv("COSMOS_WASMD_OUT"), []byte(out.String()), 0644); err != nil {
		t.Fatal(err)
	}
}

// TestEventVectors keeps the event manager's view separate from the
// contract's view, including the messenger's returned events.
func TestEventVectors(t *testing.T) {
	var out strings.Builder
	for _, kind := range []string{"bank", "wasm"} {
		for _, success := range []bool{true, false} {
			cache := &observedCache{}
			ctx := sdk.Context{}.WithMultiStore(cache).WithLogger(log.NewNopLogger()).
				WithEventManager(sdk.NewEventManager()).WithGasMeter(store.NewInfiniteGasMeter())
			call := &observedCall{withEvents: true}
			if !success {
				call.failure = types.ErrExecuteFailed
			}
			msg := vm.SubMsg{ReplyOn: vm.ReplyAlways}
			if kind == "wasm" {
				msg.Msg.Wasm = &vm.WasmMsg{}
			} else {
				msg.Msg.Bank = &vm.BankMsg{}
			}
			dispatcher := NewMessageDispatcher(call, call)
			_, err := dispatcher.DispatchSubmessages(ctx, sdk.AccAddress(bytes.Repeat([]byte{1}, 20)), "", []vm.SubMsg{msg})
			if err != nil || len(call.replies) != 1 || (cache.commits == 1) != success {
				t.Fatal("unexpected child result", err)
			}
			var committed, reply strings.Builder
			for _, e := range ctx.EventManager().Events() {
				fmt.Fprintf(&committed, "%s", e.Type)
				for _, a := range e.Attributes {
					fmt.Fprintf(&committed, ",%s=%s", a.Key, a.Value)
				}
				committed.WriteString("|")
			}
			ok := call.replies[0].Result.Ok
			if (ok != nil) != success {
				t.Fatal("unexpected reply result")
			}
			if ok != nil {
				for _, e := range ok.Events {
					fmt.Fprintf(&reply, "%s", e.Type)
					for _, a := range e.Attributes {
						fmt.Fprintf(&reply, ",%s=%s", a.Key, a.Value)
					}
					reply.WriteString("|")
				}
			}
			fmt.Fprintf(&out, "%s\t%t\t[%s]\t[%s]\n", kind, success, committed.String(), reply.String())
		}
	}
	if err := os.WriteFile(os.Getenv("COSMOS_WASMD_OUT")+".events", []byte(out.String()), 0644); err != nil {
		t.Fatal(err)
	}
}
