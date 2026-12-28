package main

import (
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	store "github.com/cosmos/cosmos-sdk/store/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	authkeeper "github.com/cosmos/cosmos-sdk/x/auth/keeper"
	"github.com/cosmos/cosmos-sdk/x/authz/keeper"
	module "github.com/cosmos/cosmos-sdk/x/authz/module"
)

type cursor struct {
	store.Iterator
	rows []entry
	i    int
}
type memory struct {
	store.KVStore
	*trace
}
type stores struct {
	store.MultiStore
	kv memory
}

func (s stores) GetKVStore(store.StoreKey) store.KVStore   { return s.kv }
func (m memory) Iterator(start, end []byte) store.Iterator { return m.scan(start, end) }
func (m memory) Delete(k []byte)                           { m.deleted = append(m.deleted, k) }
func begin(t *trace) {
	ms := stores{kv: memory{trace: t}}
	ctx := sdk.Context{}.WithBlockTime(now).WithMultiStore(ms).WithGasMeter(store.NewInfiniteGasMeter())
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(store.NewKVStoreKey("authz"), cdc, nil, authkeeper.AccountKeeper{})
	module.BeginBlocker(ctx, k)
}
