// Compare the transaction meter provided by the store package in each application.
package main

import (
	"fmt"
	"math"
	"os"

	store "cosmossdk.io/store/types"
)

func charge(meter store.GasMeter, amount uint64) (result string) {
	defer func() {
		if reason := recover(); reason != nil {
			switch reason.(type) {
			case store.ErrorOutOfGas:
				result = "limit"
			case store.ErrorGasOverflow:
				result = "overflow"
			default:
				panic(reason)
			}
		}
	}()
	meter.ConsumeGas(amount, "step")
	return "ok"
}

func run(meter store.GasMeter, limit string, amounts []uint64) {
	for i, gas := range amounts {
		outcome := charge(meter, gas)
		fmt.Printf("%s\t%d\t%d\t%s\t%d\t%d\t%d\t%t\t%t\n", limit, i, gas, outcome, meter.GasConsumed(), meter.GasConsumedToLimit(), meter.GasRemaining(), meter.IsOutOfGas(), meter.IsPastLimit())
	}
}

func main() {
	const max = math.MaxUint64
	examples := [][]uint64{{0, 0, 1, 0, 1}, {10, 3, 7, 0, 1, 5}, {100, 101, 1, max}, {max, max - 1, 1, 1, 0}, {max - 1, max - 2, 4}}
	for _, t := range examples {
		run(store.NewGasMeter(t[0]), fmt.Sprint(t[0]), t[1:])
	}
	run(store.NewInfiniteGasMeter(), "-", []uint64{0, max - 1, 1, 1, 3})
	if len(os.Args) == 1 {
		return
	}
	for _, n := range []uint64{0, 1, 2, 7, 9, 10, 11, 1 << 63, max - 1, max} {
		for _, a := range []uint64{0, 1, 5, 9, 10, 1 << 63, max - 1, max} {
			for _, b := range []uint64{0, 1, 3, 5, 9, 10, 1 << 63, max - 1, max} {
				run(store.NewGasMeter(n), fmt.Sprint(n), []uint64{a, b, 0, 1})
			}
		}
	}
}
