package main

import (
	"bytes"
	"context"

	"cosmossdk.io/collections"
	"cosmossdk.io/core/address"
	"cosmossdk.io/core/store"
	"cosmossdk.io/math"
	db "github.com/cosmos/cosmos-db"
	"github.com/cosmos/cosmos-sdk/codec"
	addr "github.com/cosmos/cosmos-sdk/codec/address"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/gov/keeper"
	gov "github.com/cosmos/cosmos-sdk/x/gov/types"
	v1 "github.com/cosmos/cosmos-sdk/x/gov/types/v1"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

// Iterate over an independent snapshot so a keeper can delete during
// the walk. Gaia's upstream SDK closes the iterator before deleting.
type tallyStore struct {
	*db.MemDB
	order   string
	walking bool
	removed int
}

type snapshotIterator struct {
	store.Iterator
	parent *tallyStore
}

func (it snapshotIterator) Close() error {
	it.parent.walking = false
	return it.Iterator.Close()
}

func (m *tallyStore) OpenKVStore(context.Context) store.KVStore { return m }
func (m *tallyStore) Iterator(start, end []byte) (store.Iterator, error) {
	it, err := m.MemDB.Iterator(start, end)
	if err != nil {
		return nil, err
	}
	defer it.Close()
	snapshot := db.NewMemDB()
	for ; it.Valid(); it.Next() {
		if err := snapshot.Set(bytes.Clone(it.Key()), bytes.Clone(it.Value())); err != nil {
			return nil, err
		}
	}
	if err := it.Error(); err != nil {
		return nil, err
	}
	copy, err := snapshot.Iterator(start, end)
	if err != nil {
		return nil, err
	}
	m.walking = true
	return snapshotIterator{copy, m}, nil
}
func (m *tallyStore) Get(key []byte) ([]byte, error) {
	if bytes.Equal(key, []byte{48}) {
		m.order += "P"
	}
	return m.MemDB.Get(key)
}
func (m *tallyStore) Delete(key []byte) error {
	if key[0] != 32 {
		panic("unexpected deletion")
	}
	if m.walking {
		m.order += "d"
	} else {
		m.order += "D"
	}
	m.removed++
	return m.MemDB.Delete(key)
}

type tallyStake struct {
	gov.StakingKeeper
	c tallyCase
	m *tallyStore
}

func (tallyStake) ValidatorAddressCodec() address.Codec { return addr.NewBech32Codec("cosmosvaloper") }
func (s tallyStake) TotalBondedTokens(context.Context) (math.Int, error) {
	s.m.order += "B"
	return math.NewInt(s.c.bonded), nil
}
func (s tallyStake) IterateBondedValidatorsByPower(_ context.Context, f func(int64, staking.ValidatorI) bool) error {
	if s.c.name == overrides {
		f(1, staking.Validator{OperatorAddress: sdk.ValAddress(early).String(), Status: staking.Bonded, Tokens: math.NewInt(75), DelegatorShares: math.LegacyMustNewDecFromStr("75")})
		f(2, staking.Validator{OperatorAddress: sdk.ValAddress(absent).String(), Status: staking.Bonded, Tokens: math.NewInt(60), DelegatorShares: math.LegacyMustNewDecFromStr("60")})
	}
	if s.c.tokens != 0 {
		f(0, staking.Validator{OperatorAddress: sdk.ValAddress(operator).String(), Status: staking.Bonded, Tokens: math.NewInt(s.c.tokens), DelegatorShares: math.LegacyMustNewDecFromStr(s.c.shares)})
	}
	return nil
}
func (s tallyStake) IterateDelegations(_ context.Context, who sdk.AccAddress, f func(int64, staking.DelegationI) bool) error {
	if s.c.name == overrides {
		record := func(i int64, to sdk.AccAddress, shares string) {
			f(i, staking.Delegation{DelegatorAddress: who.String(), ValidatorAddress: sdk.ValAddress(to).String(), Shares: math.LegacyMustNewDecFromStr(shares)})
		}
		if bytes.Equal(who, early) {
			record(0, early, "5")
		}
		if bytes.Equal(who, voter) {
			record(1, early, "25")
			record(2, absent, "10")
			record(3, unbonded, "6")
		}
	}
	if bytes.Equal(who, voter) {
		f(0, staking.Delegation{DelegatorAddress: who.String(), ValidatorAddress: sdk.ValAddress(operator).String(), Shares: math.LegacyMustNewDecFromStr(s.c.delegated)})
	}
	return nil
}

func runTally(c tallyCase) (bool, bool, v1.TallyResult, string) {
	m := &tallyStore{MemDB: db.NewMemDB()}
	dc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	stake := tallyStake{c: c, m: m}
	k := keeper.NewKeeper(dc, m, accounts{}, nil, stake, nil, nil, gov.DefaultConfig(), voter.String())
	ctx := sdk.Context{}.WithEventManager(sdk.NewEventManager())
	p := v1.Params{
		Quorum: "0.4", Threshold: "0.5", VetoThreshold: "0.33", ExpeditedThreshold: "0.667",
		BurnVoteQuorum: c.burnQuorum, BurnVoteVeto: c.burnVeto,
	}
	if err := k.Params.Set(ctx, p); err != nil {
		panic(err)
	}
	votes := c.votes()
	for _, v := range votes {
		key := collections.Join(proposal, sdk.MustAccAddressFromBech32(v.Voter))
		if err := k.Votes.Set(ctx, key, v); err != nil {
			panic(err)
		}
	}
	pass, burn, result, err := k.Tally(ctx, v1.Proposal{Id: proposal, Expedited: c.expedited})
	if err != nil {
		panic(err)
	}
	if m.removed != len(votes) {
		panic("unconsumed votes")
	}
	return pass, burn, result, m.order
}
