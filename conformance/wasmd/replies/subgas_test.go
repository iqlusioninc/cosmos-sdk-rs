// Observe both the threshold and the deferred parent charge in the real
// dispatcher. A recovered out-of-gas panic need not spend the child limit.
package keeper

import (
	"fmt"
	"math"
	"os"
	"strings"
	"testing"

	"cosmossdk.io/log"
	store "cosmossdk.io/store/types"
	vm "github.com/CosmWasm/wasmvm/v2/types"
	codec "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
)

type observedGas struct {
	store.GasMeter
	descriptor string
}

func (m *observedGas) ConsumeGas(cost store.Gas, descriptor string) {
	m.descriptor = descriptor
	m.GasMeter.ConsumeGas(cost, descriptor)
}

type observedDispatch struct {
	observedCall
	mode     string
	parent   *observedGas
	isolated bool
	used     uint64
}

func (d *observedDispatch) DispatchMsg(ctx sdk.Context, _ sdk.AccAddress, _ string, _ vm.CosmosMsg) ([]sdk.Event, [][]byte, [][]*codec.Any, error) {
	meter := ctx.GasMeter()
	d.isolated = meter != d.parent
	before := meter.GasConsumed()
	defer func() { d.used = meter.GasConsumed() - before }()
	if d.mode == "recover" {
		var childErr error
		func() {
			defer func() {
				if recovered := recover(); recovered != nil {
					if _, ok := recovered.(store.ErrorOutOfGas); ok {
						childErr = fmt.Errorf("child recovered out of gas")
						return
					}
					panic(recovered)
				}
			}()
			meter.ConsumeGas(3, "direct")
		}()
		if childErr == nil {
			childErr = fmt.Errorf("ordinary child error")
		}
		return nil, nil, nil, childErr
	}
	meter.ConsumeGas(3, "direct")
	switch d.mode {
	case "error":
		return nil, nil, nil, fmt.Errorf("child error")
	case "early":
		panic(store.ErrorOutOfGas{Descriptor: "early"})
	case "panic":
		panic("other")
	}
	return nil, nil, nil, nil
}

func observeSettlement(ctx sdk.Context, call *observedDispatch, cap *uint64) (status string) {
	defer func() {
		switch recover().(type) {
		case nil:
		case store.ErrorOutOfGas:
			status = "exhausted"
		default:
			status = "panic"
		}
	}()
	handler := NewMessageDispatcher(call, call)
	_, err := handler.DispatchSubmessages(ctx, sdk.AccAddress(make([]byte, 20)), "", []vm.SubMsg{{GasLimit: cap, ReplyOn: vm.ReplyNever}})
	if err != nil {
		return "error"
	}
	return "ok"
}

func TestSubmessageGas(t *testing.T) {
	var out strings.Builder
	n := func(x uint64) *uint64 { return &x }
	for _, test := range []struct {
		limit *uint64
		prior uint64
		cap   *uint64
	}{
		{n(10), 5, nil}, {n(10), 5, n(0)}, {n(10), 5, n(2)}, {n(10), 5, n(3)},
		{n(10), 5, n(4)}, {n(10), 5, n(5)}, {n(10), 5, n(6)},
		{n(10), 8, n(2)}, {n(10), 10, n(0)},
		{nil, 7, n(math.MaxUint64 - 8)}, {nil, 7, n(math.MaxUint64 - 7)}, {nil, 7, n(math.MaxUint64)},
		{n(math.MaxUint64), 7, n(math.MaxUint64 - 7)},
	} {
		for _, mode := range []string{"ok", "error", "early", "panic"} {
			m := store.NewInfiniteGasMeter()
			if test.limit != nil {
				m = store.NewGasMeter(*test.limit)
			}
			m.ConsumeGas(test.prior, "prior")
			parent := &observedGas{GasMeter: m}
			ctx := sdk.Context{}.WithMultiStore(&observedCache{}).WithLogger(log.NewNopLogger()).
				WithEventManager(sdk.NewEventManager()).WithGasMeter(parent)
			call := &observedDispatch{mode: mode, parent: parent}
			status := observeSettlement(ctx, call, test.cap)
			option := func(n *uint64) string {
				if n == nil {
					return "-"
				}
				return fmt.Sprint(*n)
			}
			fmt.Fprintf(&out, "%s\t%d\t%s\t%s\t%t\t%d\t%d\t%s\t%s\n", option(test.limit), test.prior,
				option(test.cap), mode, call.isolated, call.used, parent.GasConsumed()-test.prior, parent.descriptor, status)
		}
	}
	if err := os.WriteFile(os.Getenv("COSMOS_WASMD_OUT")+".gas", []byte(out.String()), 0644); err != nil {
		t.Fatal(err)
	}
}

func TestRecoveredSubmessageGas(t *testing.T) {
	var out strings.Builder
	n := func(x uint64) *uint64 { return &x }
	cases := []struct {
		name  string
		limit *uint64
		prior uint64
		cap   *uint64
	}{
		{"cap-zero-parent-room", n(10), 5, n(0)},
		{"cap-zero-parent-near-limit", n(10), 8, n(0)},
		{"cap-one-two-step-charge", n(10), 8, n(1)},
		{"cap-two-borrowed-exact", n(10), 8, n(2)},
		{"cap-three-borrowed-exact", n(10), 7, n(3)},
		{"cap-four-isolated", n(10), 5, n(4)},
		{"unlimited-uncapped", nil, 7, nil},
		{"cap-above-parent-remaining", n(10), 8, n(3)},
	}
	option := func(value *uint64) string {
		if value == nil {
			return "-"
		}
		return fmt.Sprint(*value)
	}
	fmt.Fprintln(&out, "case\tparent_limit\tprior\tcap\tisolated\tchild_used\tparent_raw\tparent_to_limit\tparent_increment_raw\tparent_increment_charged\tdescriptor\tstatus")
	for _, test := range cases {
		meter := store.NewInfiniteGasMeter()
		if test.limit != nil {
			meter = store.NewGasMeter(*test.limit)
		}
		meter.ConsumeGas(test.prior, "prior")
		parent := &observedGas{GasMeter: meter}
		ctx := sdk.Context{}.WithMultiStore(&observedCache{}).WithLogger(log.NewNopLogger()).
			WithEventManager(sdk.NewEventManager()).WithGasMeter(parent)
		call := &observedDispatch{mode: "recover", parent: parent}
		status := observeSettlement(ctx, call, test.cap)
		raw := parent.GasConsumed()
		toLimit := parent.GasConsumedToLimit()
		fmt.Fprintf(&out, "%s\t%s\t%d\t%s\t%t\t%d\t%d\t%d\t%d\t%d\t%s\t%s\n",
			test.name, option(test.limit), test.prior, option(test.cap), call.isolated, call.used,
			raw, toLimit, raw-test.prior, toLimit-test.prior, parent.descriptor, status)
	}
	if err := os.WriteFile(os.Getenv("COSMOS_WASMD_OUT")+".recover", []byte(out.String()), 0644); err != nil {
		t.Fatal(err)
	}
}
