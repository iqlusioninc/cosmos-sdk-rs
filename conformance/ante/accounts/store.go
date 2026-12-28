package main

import (
	"context"
	"cosmossdk.io/core/store"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/x/auth/keeper"
	authtypes "github.com/cosmos/cosmos-sdk/x/auth/types"
)

type recording struct {
	store.KVStore
	*records
}

func (r recording) Get(key []byte) ([]byte, error)            { return r.read(key), nil }
func (r recording) Set(key, value []byte) error               { r.write(key, value); return nil }
func (r recording) OpenKVStore(context.Context) store.KVStore { return r }

func (r recording) Has(key []byte) (bool, error) { return r.has(key), nil }
func (r recording) Delete(key []byte) error      { r.remove(key); return nil }

func accountKeeper(r *records) (keeper.AccountKeeper, context.Context) {
	registry := codectypes.NewInterfaceRegistry()
	authtypes.RegisterInterfaces(registry)
	cdc := codec.NewProtoCodec(registry)
	service := recording{records: r}
	ak := keeper.NewAccountKeeper(cdc, service, nil, nil, nil, "cosmos", "")
	return ak, context.Background()
}

func allocate(r *records) uint64 {
	ak, ctx := accountKeeper(r)
	return ak.NextAccountNumber(ctx)
}
