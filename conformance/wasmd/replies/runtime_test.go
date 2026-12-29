package keeper

import (
	"fmt"
	"math"
	"os"
	"testing"

	"cosmossdk.io/log"
	wasmvm "github.com/CosmWasm/wasmvm/v2"
	vm "github.com/CosmWasm/wasmvm/v2/types"

	store "cosmossdk.io/store/types"
	"github.com/CosmWasm/wasmd/x/wasm/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
)

func runtimeFailure(f func()) (failure string) {
	defer func() {
		switch v := recover().(type) {
		case nil:
		case store.ErrorOutOfGas:
			failure = "out-of-gas:" + v.Descriptor
		case store.ErrorGasOverflow:
			failure = "overflow:" + v.Descriptor
		default:
			panic(v)
		}
	}()
	f()
	return "ok"
}

func TestRuntimeCharges(t *testing.T) {
	f, err := os.Create(os.Getenv("COSMOS_WASMD_OUT") + ".runtime")
	if err != nil {
		t.Fatal(err)
	}
	defer func() {
		if err := f.Close(); err != nil {
			t.Fatal(err)
		}
	}()
	k := Keeper{gasRegister: types.NewDefaultWasmGasRegister()}
	const max = math.MaxUint64
	const m = 140_000
	for _, c := range []struct {
		limit, prior, vm uint64
		infinite         bool
	}{
		{0, 0, 0, false}, {1, 0, m - 1, false}, {1, 0, m, false}, {1, 0, 2 * m, false},
		{2, 0, m + 1, false}, {5, 5, 0, false}, {5, 4, m + 1, false}, {9, 4, 5*m - 1, false},
		{176171, 121282, 1372 * m, false}, {176171, 176171, 1372 * m, false},
		{max / m, 0, max, false}, {max/m + 1, 0, 0, false}, {max/m + 2, 0, 0, false},
		{max / 2, 3, 17, false}, {max - 1, 100, m, false}, {max, 0, 0, false},
		{max, max, 0, false}, {max, max - 1, m, false}, {max, max - 1, 2 * m, false},
		{0, 0, max, true}, {0, 17, m + 1, true},
	} {
		meter := store.NewGasMeter(c.limit)
		if c.infinite {
			meter = store.NewInfiniteGasMeter()
		}
		ctx := sdk.Context{}.WithGasMeter(meter)
		meter.ConsumeGas(c.prior, "setup")
		var budget uint64
		start := runtimeFailure(func() { budget = k.runtimeGasForContract(ctx) })
		end := runtimeFailure(func() { k.consumeRuntimeGas(ctx, c.vm) })
		if _, err := fmt.Fprintf(f, "%t\t%d\t%d\t%d\t%d\t%s\t%d\t%s\n", c.infinite, c.limit, c.prior, c.vm, budget, start, meter.GasConsumed(), end); err != nil {
			t.Fatal(err)
		}
	}
}

func TestSubQueryGas(t *testing.T) {
	f, err := os.Create(os.Getenv("COSMOS_WASMD_OUT") + ".query")
	if err != nil {
		t.Fatal(err)
	}
	defer func() {
		if err := f.Close(); err != nil {
			t.Fatal(err)
		}
	}()
	const m = 140_000
	const max = math.MaxUint64
	for _, tc := range []struct {
		outer, prior, vmLimit, cost uint64
		reject                      bool
	}{
		{0, 0, 0, 0, false}, {0, 0, m, 1, false}, {2, 0, m - 1, 1, false}, {3, 2, m + 1, 1, false},
		{3, 1, m, 2, false}, {3, 2, m, 2, false}, {5, 1, 2 * m, 1, true}, {2, 2, m, 1, true},
		{max, 0, max, max, false}, {max, max - 1, 2 * m, 2, false}, {10, 0, 7 * m, 7, false},
		{176171, 130796, 45375 * m, 2453, false}, {1, 1, m - 1, 0, true},
	} {
		parent := store.NewGasMeter(tc.outer)
		parent.ConsumeGas(tc.prior, "setup")
		cache := &observedCache{}
		ctx := sdk.Context{}.WithMultiStore(cache).WithLogger(log.NewNopLogger()).WithGasMeter(parent)
		var limit uint64
		plugin := WasmVMQueryHandlerFn(func(child sdk.Context, _ sdk.AccAddress, _ vm.QueryRequest) ([]byte, error) {
			meter := child.GasMeter()
			limit = meter.Limit()
			if meter.GasConsumed() != 0 {
				t.Fatal("initial child gas")
			}
			meter.ConsumeGas(tc.cost, "plugin")
			if tc.reject {
				return nil, fmt.Errorf("rejected")
			}
			return []byte("ok"), nil
		})
		handler := NewQueryHandler(ctx, plugin, nil, types.NewDefaultWasmGasRegister())
		status := runtimeFailure(func() {
			if _, err := handler.Query(vm.QueryRequest{}, tc.vmLimit); (err != nil) != tc.reject {
				t.Fatal("unexpected query result", err)
			}
		})
		if cache.commits != 0 {
			t.Fatal("subquery committed")
		}
		fmt.Fprintf(f, "%d\t%d\t%d\t%d\t%t\t%d\t%d\t%s\n", tc.outer, tc.prior, tc.vmLimit, tc.cost, tc.reject, limit, parent.GasConsumed(), status)
	}
}

// Measure the JSON charge independently of response validation. Invalid
// JSON still consumes the bytes after the VM limit check has succeeded.
func TestResponseGas(t *testing.T) {
	f, err := os.Create(os.Getenv("COSMOS_WASMD_OUT") + ".result")
	if err != nil {
		t.Fatal(err)
	}
	defer func() {
		if err := f.Close(); err != nil {
			t.Fatal(err)
		}
	}()
	const m = 140_000
	const max = math.MaxUint64
	for _, tc := range []struct {
		limit, internal, external uint64
		data                      string
	}{
		{0, 0, 0, ""}, {m, 0, 0, "0"}, {m - 1, 0, 0, "0"},
		{2 * m, 0, 0, "{}"}, {2 * m, 1, 0, "{}"}, {2*m + 1, 1, 0, "{}"},
		{2 * m, 0, m, "{}"}, {3*m - 1, m - 1, 1, "{}"},
		{3 * m, m, 0, "{?"}, {m, m, 0, "0"},
		{max, max - m, 0, "0"}, {max, max, 0, "0"}, {max, max - 1, 0, "{}"},
		{max, 123, 456, "{\"ok\":null}"},
	} {
		report := vm.GasReport{Limit: tc.limit, UsedInternally: tc.internal, UsedExternally: tc.external, Remaining: tc.limit - tc.internal - tc.external}
		var decoded any
		err := wasmvm.DeserializeResponse(tc.limit, costJSONDeserialization, &report, []byte(tc.data), &decoded)
		fits := err == nil || err.Error() != fmt.Sprintf("Insufficient gas left to deserialize contract execution result (%d bytes)", len(tc.data))
		fmt.Fprintf(f, "%d\t%d\t%d\t%d\t%t\t%d\n", tc.limit, tc.internal, tc.external, len(tc.data), fits, report.UsedInternally)
	}
}
