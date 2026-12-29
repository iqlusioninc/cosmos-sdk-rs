package keeper

import (
	"fmt"
	"math"
	"os"
	"testing"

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
