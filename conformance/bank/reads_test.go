package main

import (
	"bytes"
	"fmt"
	"os"
	"testing"

	"cosmossdk.io/log"
	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/runtime"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/bank/keeper"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

// Check raw reads independently of RPC pagination and the adjusted supply
// query. The first balance has a different stored size from the last.
func TestKeeperReads(t *testing.T) {
	out, err := os.Create(os.Getenv("READ_FIXTURE"))
	if err != nil {
		t.Fatal(err)
	}
	for _, size := range []int{20, 32} {
		for n := 0; n <= 3; n++ {
			key := store.NewKVStoreKey(bank.StoreKey)
			ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient"))
			a := &accounts{ctx: ctx}
			k := keeper.NewBaseKeeper(codec.NewProtoCodec(codectypes.NewInterfaceRegistry()), runtime.NewKVStoreService(key), a, map[string]bool{}, addr(5).String(), log.NewNopLogger())
			installHooks(&k, a)
			kv := ctx.KVStore(key)
			owner := sdk.AccAddress(bytes.Repeat([]byte{7}, size))
			prefix := append([]byte{2, byte(size)}, owner...)
			// Each key belongs to the store after Set. Give every suffix a new buffer.
			prefix = prefix[:len(prefix):len(prefix)]
			neighbor := append([]byte{2, 20}, addr(8)...)
			kv.Set(append(neighbor, []byte("uzzz")...), []byte("91"))
			kv.Set([]byte("\x58utest"), []byte("-3"))
			if n > 0 {
				kv.Set([]byte("\x00utest"), []byte("103"))
				kv.Set(append(prefix, []byte("utest")...), []byte("7"))
			}
			if n > 1 {
				legacy := sdk.NewInt64Coin("uabc", 41)
				raw, err := legacy.Marshal()
				if err != nil {
					t.Fatal(err)
				}
				kv.Set(append(prefix, []byte("uabc")...), raw)
			}
			if n > 2 {
				kv.Set(append(prefix, []byte("uzzzz")...), []byte("100000"))
			}
			// Query a committed version so iteration uses stable store keys.
			ctx.MultiStore().(store.CommitMultiStore).Commit()
			ctx = ctx.WithGasMeter(store.NewInfiniteGasMeter())
			balance := k.GetBalance(ctx, owner, "utest")
			balanceGas := ctx.GasMeter().GasConsumed()
			ctx = ctx.WithGasMeter(store.NewInfiniteGasMeter())
			supply := k.GetSupply(ctx, "utest")
			supplyGas := ctx.GasMeter().GasConsumed()
			ctx = ctx.WithGasMeter(store.NewInfiniteGasMeter())
			all := k.GetAllBalances(ctx, owner)
			allGas := ctx.GasMeter().GasConsumed()
			if _, err := fmt.Fprintf(out, "%d\t%d\t%s\t%d\t%s\t%d\t%s\t%d\n",
				size, n, balance.Amount, balanceGas, supply.Amount, supplyGas, all.String(), allGas); err != nil {
				t.Fatal(err)
			}
		}
	}
	if err := out.Close(); err != nil {
		t.Fatal(err)
	}
}
