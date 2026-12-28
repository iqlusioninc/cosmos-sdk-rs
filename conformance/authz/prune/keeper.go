package main

import (
	"context"
	"cosmossdk.io/core/store"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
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

func (m memory) OpenKVStore(context.Context) store.KVStore          { return m }
func (m memory) Iterator(start, end []byte) (store.Iterator, error) { return m.scan(start, end), nil }
func (m memory) Delete(k []byte) error                              { m.deleted = append(m.deleted, k); return nil }
func begin(t *trace) {
	ctx := sdk.Context{}.WithBlockTime(now)
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(memory{trace: t}, cdc, nil, nil)
	if err := module.BeginBlocker(ctx, k); err != nil {
		panic(err)
	}
}
