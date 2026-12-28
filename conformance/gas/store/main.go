// Exercise the application's real gaskv wrapper over a one-row memory store.
package main

import (
	"fmt"
	"strings"

	"cosmossdk.io/store/gaskv"
	"cosmossdk.io/store/mem"
	"cosmossdk.io/store/types"
)

type observer struct {
	types.GasMeter
	events []string
}

func (m *observer) ConsumeGas(amount types.Gas, label string) {
	m.events = append(m.events, fmt.Sprintf("%s=%d", label, amount))
	m.GasMeter.ConsumeGas(amount, label)
}

type backing struct {
	types.KVStore
	meter *observer
}

func (s backing) Get(key []byte) []byte {
	s.meter.events = append(s.meter.events, "lookup")
	return s.KVStore.Get(key)
}

func run(name string, cfg types.GasConfig, op string) {
	meter := &observer{GasMeter: types.NewInfiniteGasMeter()}
	base := mem.NewStore()
	key := []byte("key")
	value := []byte("abcdefgh")
	base.Set(key, value)
	s := gaskv.NewStore(backing{base, meter}, meter, cfg)
	switch op {
	case "present":
		s.Get(key)
	case "absent":
		s.Get([]byte("none"))
	case "set":
		s.Set(key, value)
	case "empty":
		s.Set(key, []byte{})
	case "has":
		s.Has(key)
	case "delete":
		s.Delete(key)
	case "scan":
		it := s.Iterator(nil, nil)
		it.Next()
		it.Close()
	case "reverse":
		it := s.ReverseIterator(nil, nil)
		it.Next()
		it.Close()
	case "past":
		it := s.Iterator([]byte("z"), nil)
		it.Close()
	default:
		panic(op)
	}
	fmt.Printf("%s\t%s\t%s\n", name, op, strings.Join(meter.events, ","))
}

func main() {
	for _, op := range []string{"present", "absent", "set", "empty", "has", "delete", "scan", "reverse", "past"} {
		run("kv", types.KVGasConfig(), op)
		run("transient", types.TransientGasConfig(), op)
	}
}
