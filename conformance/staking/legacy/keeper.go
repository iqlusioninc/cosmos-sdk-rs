package main

import (
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	store "github.com/cosmos/cosmos-sdk/store/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	params "github.com/cosmos/cosmos-sdk/x/params/types"
	"github.com/cosmos/cosmos-sdk/x/staking/keeper"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

var number = sdk.NewInt
var decimal = sdk.MustNewDecFromStr

type memory struct {
	store.KVStore
	data map[string][]byte
}

func (m memory) Get(key []byte) []byte { return m.data[string(key)] }
func (m memory) Set(key, value []byte) { m.data[string(key)] = value }

type stores struct {
	store.MultiStore
	kv memory
}

func (s stores) GetKVStore(store.StoreKey) store.KVStore { return s.kv }

func check(v staking.Validator, d staking.Delegation, n int64) (sdk.Dec, error) {
	ctx := sdk.Context{}.WithMultiStore(stores{kv: memory{data: make(map[string][]byte)}}).WithGasMeter(store.NewInfiniteGasMeter())
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	key := store.NewKVStoreKey("staking")
	ps := params.NewSubspace(cdc, codec.NewLegacyAmino(), key, nil, "staking")
	k := keeper.NewKeeper(cdc, key, accounts{}, nil, ps)
	k.SetValidator(ctx, v)
	k.SetDelegation(ctx, d)
	return k.ValidateUnbondAmount(ctx, owner, operator, number(n))
}
