package main

import (
	"fmt"
	"os"
	"testing"

	"cosmossdk.io/log"
	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/runtime"
	"github.com/cosmos/cosmos-sdk/testutil"
	"github.com/cosmos/cosmos-sdk/x/bank/keeper"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

// Raw keeper supply and the public SupplyOf query can differ. Seed the
// same bank keys in each release, including both Osmosis offset prefixes.
func TestSupplyOf(t *testing.T) {
	output, err := os.Create(os.Getenv("SUPPLY_FIXTURE"))
	if err != nil {
		t.Fatal(err)
	}
	for _, tc := range [][2]string{{"", ""}, {"7", ""}, {"7", "0"}, {"7", "-3"}, {"7", "-7"}, {"7", "-9"}, {"7", "5"}, {"", "4"}, {"845203111893063", "-51522146129429"}} {
		key := store.NewKVStoreKey(bank.StoreKey)
		ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient"))
		a := &accounts{ctx: ctx}
		k := keeper.NewBaseKeeper(codec.NewProtoCodec(codectypes.NewInterfaceRegistry()), runtime.NewKVStoreService(key), a, map[string]bool{}, addr(5).String(), log.NewNopLogger())
		installHooks(&k, a)
		kv := ctx.KVStore(key)
		if tc[0] != "" {
			kv.Set([]byte("\x00utest"), []byte(tc[0]))
		}
		if tc[1] != "" {
			kv.Set([]byte("\x58utest"), []byte(tc[1]))
		}
		kv.Set([]byte("\x88utest"), []byte("23"))
		raw := k.GetSupply(ctx, "utest")
		answer, err := k.SupplyOf(ctx, &bank.QuerySupplyOfRequest{Denom: "utest"})
		if err != nil {
			t.Fatal(err)
		}
		if _, err = fmt.Fprintf(output, "%s\t%s\t%s\t%s\n", tc[0], tc[1], raw.Amount, answer.Amount.Amount); err != nil {
			t.Fatal(err)
		}
	}
	if err := output.Close(); err != nil {
		t.Fatal(err)
	}
}
