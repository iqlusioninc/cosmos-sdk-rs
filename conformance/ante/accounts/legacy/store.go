package main

import (
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	store "github.com/cosmos/cosmos-sdk/store/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/auth/keeper"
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

func allocate(r *records) uint64 {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	key := store.NewKVStoreKey("acc")
	ps := types.NewSubspace(cdc, codec.NewLegacyAmino(), key, store.NewTransientStoreKey("transient"), "auth")
	ak := keeper.NewAccountKeeper(cdc, key, ps, nil, nil, "cosmos")
	ctx := sdk.Context{}.WithMultiStore(stores{kv: recording{records: r}}).WithGasMeter(store.NewInfiniteGasMeter())
	return ak.GetNextAccountNumber(ctx)
}
