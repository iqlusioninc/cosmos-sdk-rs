package main

import (
	"context"
	"cosmossdk.io/core/store"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/x/auth/keeper"
)

type recording struct {
	store.KVStore
	*records
}

func (r recording) Get(key []byte) ([]byte, error)            { return r.read(key), nil }
func (r recording) Set(key, value []byte) error               { r.write(key, value); return nil }
func (r recording) OpenKVStore(context.Context) store.KVStore { return r }

func allocate(r *records) uint64 {
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	service := recording{records: r}
	ak := keeper.NewAccountKeeper(cdc, service, nil, nil, nil, "cosmos", "")
	return ak.NextAccountNumber(context.Background())
}
