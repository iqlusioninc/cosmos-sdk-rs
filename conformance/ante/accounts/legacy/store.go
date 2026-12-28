package main

import (
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	store "github.com/cosmos/cosmos-sdk/store/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/auth/keeper"
	authtypes "github.com/cosmos/cosmos-sdk/x/auth/types"
	"github.com/cosmos/cosmos-sdk/x/params/types"
)

type recording struct {
	store.KVStore
	*records
}

func (r recording) Get(key []byte) []byte { return r.read(key) }
func (r recording) Set(key, value []byte) { r.write(key, value) }

type stores struct {
	store.MultiStore
	kv recording
}

func (s stores) GetKVStore(store.StoreKey) store.KVStore { return s.kv }

func (r recording) Has(key []byte) bool { return r.has(key) }
func (r recording) Delete(key []byte)   { r.remove(key) }

func accountKeeper(r *records) (keeper.AccountKeeper, sdk.Context) {
	registry := codectypes.NewInterfaceRegistry()
	authtypes.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	key := store.NewKVStoreKey("acc")
	ps := types.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("transient"), "auth")
	ak := keeper.NewAccountKeeper(cdc, key, ps, nil, nil, "cosmos")
	ctx := sdk.Context{}.WithMultiStore(stores{kv: recording{records: r}}).WithGasMeter(store.NewInfiniteGasMeter())
	return ak, ctx
}

func allocate(r *records) uint64 {
	ak, ctx := accountKeeper(r)
	return ak.GetNextAccountNumber(ctx)
}
