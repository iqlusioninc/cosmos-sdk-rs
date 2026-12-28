package main

import (
	"context"

	"cosmossdk.io/core/address"
	"cosmossdk.io/core/store"
	"cosmossdk.io/math"
	"github.com/cosmos/cosmos-sdk/codec"
	addr "github.com/cosmos/cosmos-sdk/codec/address"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/staking/keeper"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

var number = math.NewInt
var decimal = math.LegacyMustNewDecFromStr

func (accounts) AddressCodec() address.Codec { return addr.NewBech32Codec("cosmos") }

type memory struct {
	store.KVStore
	data map[string][]byte
}

func (m memory) OpenKVStore(context.Context) store.KVStore { return m }
func (m memory) Get(key []byte) ([]byte, error)            { return m.data[string(key)], nil }
func (m memory) Set(key, value []byte) error               { m.data[string(key)] = value; return nil }

func check(v staking.Validator, d staking.Delegation, n int64) (math.LegacyDec, error) {
	ctx := sdk.Context{}
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(cdc, memory{data: make(map[string][]byte)}, accounts{}, nil, owner.String(),
		addr.NewBech32Codec("cosmosvaloper"), addr.NewBech32Codec("cosmosvalcons"))
	if err := k.SetValidator(ctx, v); err != nil {
		panic(err)
	}
	if err := k.SetDelegation(ctx, d); err != nil {
		panic(err)
	}
	return k.ValidateUnbondAmount(ctx, owner, operator, number(n))
}
