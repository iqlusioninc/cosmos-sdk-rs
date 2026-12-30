package main

import (
	"context"
	"fmt"

	"cosmossdk.io/core/address"
	"cosmossdk.io/core/store"
	sdkerrors "cosmossdk.io/errors"
	"github.com/cosmos/cosmos-sdk/codec"
	addr "github.com/cosmos/cosmos-sdk/codec/address"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	keeper "github.com/cosmos/cosmos-sdk/x/gov/keeper"
	gov "github.com/cosmos/cosmos-sdk/x/gov/types"
)

const legacy = false

var abci = sdkerrors.ABCIInfo

type accounts struct{ gov.AccountKeeper }

func (accounts) AddressCodec() address.Codec            { return addr.NewBech32Codec("cosmos") }
func (accounts) GetModuleAddress(string) sdk.AccAddress { return voter }

type memory struct {
	store.KVStore
	key, value []byte
}

func (m *memory) OpenKVStore(context.Context) store.KVStore { return m }
func (m *memory) Has(key []byte) (bool, error) {
	if fmt.Sprintf("%x", key) != "040102030405060708" {
		panic(fmt.Sprintf("unexpected lookup %x", key))
	}
	return true, nil
}
func (m *memory) Set(key, value []byte) error {
	if m.key != nil {
		panic("second vote write")
	}
	m.key, m.value = key, value
	return nil
}

func apply(b ballot) ([]byte, []byte, error) {
	m := new(memory)
	cdc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	k := keeper.NewKeeper(cdc, m, accounts{}, nil, nil, nil, nil, gov.DefaultConfig(), voter.String())
	server := keeper.NewMsgServerImpl(k)
	ctx := sdk.Context{}.WithEventManager(sdk.NewEventManager())
	var err error
	if b.single {
		_, err = server.Vote(ctx, b.vote())
	} else {
		_, err = server.VoteWeighted(ctx, b.weighted())
	}
	return m.key, m.value, err
}
