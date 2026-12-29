package keeper

import (
	"bytes"
	"fmt"
	"os"
	"strings"
	"testing"

	"cosmossdk.io/store/cachekv"
	"cosmossdk.io/store/dbadapter"
	"cosmossdk.io/store/gaskv"
	"cosmossdk.io/store/prefix"
	store "cosmossdk.io/store/types"
	"github.com/CosmWasm/wasmd/x/wasm/types"
	db "github.com/cosmos/cosmos-db"
	sdk "github.com/cosmos/cosmos-sdk/types"
)

func scanBound(b []byte) string {
	if b == nil {
		return "-"
	}
	return fmt.Sprintf("%x", b)
}

// Open an actual VM store over committed and pending keys. Record full
// SDK meter readings before iteration and after each iterator step.
func TestContractScan(t *testing.T) {
	f, err := os.Create(os.Getenv("COSMOS_WASMD_OUT") + ".scan")
	if err != nil {
		t.Fatal(err)
	}
	defer f.Close()
	for _, size := range []int{20, 32} {
		address := bytes.Repeat([]byte{0xff}, size)
		namespace := types.GetContractStorePrefix(sdk.AccAddress(address))
		for _, b := range [][2][]byte{
			{nil, nil}, {nil, {}}, {nil, []byte("b")},
			{[]byte("a"), []byte("a\x00")}, {[]byte("a\x00"), []byte("d")},
			{[]byte("d"), nil}, {[]byte("b"), []byte("b")}, {[]byte("z"), nil},
		} {
			for _, reverse := range []bool{false, true} {
				parent := dbadapter.Store{DB: db.NewMemDB()}
				committed := prefix.NewStore(parent, namespace)
				committed.Set([]byte("a"), []byte("one"))
				committed.Set([]byte("a\x00"), []byte("two"))
				committed.Set([]byte("b"), []byte("old"))
				committed.Set([]byte("c"), []byte("gone"))
				parent.Set([]byte{4}, []byte("outside"))
				cache := cachekv.NewStore(parent)
				pending := prefix.NewStore(cache, namespace)
				pending.Set([]byte("b"), []byte("changed"))
				pending.Delete([]byte("c"))
				pending.Set([]byte("d"), []byte{})
				meter := store.NewInfiniteGasMeter()
				vm := types.NewStoreAdapter(prefix.NewStore(gaskv.NewStore(cache, meter, store.KVGasConfig()), namespace))
				open := vm.Iterator
				if reverse {
					open = vm.ReverseIterator
				}
				it := open(b[0], b[1])
				openGas := meter.GasConsumed()
				// The cache iterator owns its view of the pending writes.
				pending.Set([]byte("b"), []byte("later"))
				pending.Delete([]byte("a"))
				pending.Set([]byte("aa"), []byte("insert"))
				var rows []string
				for it.Valid() {
					k, v := fmt.Sprintf("%x", it.Key()), fmt.Sprintf("%x", it.Value())
					it.Next()
					rows = append(rows, fmt.Sprintf("%s:%s:%d", k, v, meter.GasConsumed()))
				}
				if err := it.Close(); err != nil {
					t.Fatal(err)
				}
				if err := parent.DB.Close(); err != nil {
					t.Fatal(err)
				}
				if len(rows) == 0 {
					rows = []string{"-"}
				}
				fmt.Fprintf(f, "%d\t%s\t%s\t%t\t%d\t%s\n", size, scanBound(b[0]), scanBound(b[1]), reverse, openGas, strings.Join(rows, ","))
			}
		}
	}
}
