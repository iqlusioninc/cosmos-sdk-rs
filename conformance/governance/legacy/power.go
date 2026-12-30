package main

import (
	"bytes"

	"cosmossdk.io/math"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	store "github.com/cosmos/cosmos-sdk/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/gov/keeper"
	gov "github.com/cosmos/cosmos-sdk/x/gov/types"
	v1 "github.com/cosmos/cosmos-sdk/x/gov/types/v1"
	v1beta1 "github.com/cosmos/cosmos-sdk/x/gov/types/v1beta1"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

type accounts struct{ gov.AccountKeeper }

func (accounts) GetModuleAddress(string) sdk.AccAddress { return voter }

type inputs struct {
	gov.StakingKeeper
	gov.ParamSubspace
	c        tallyCase
	order    string
	key      store.StoreKey
	previous sdk.AccAddress
}

func (s *inputs) Get(_ sdk.Context, key []byte, ptr interface{}) {
	if !bytes.Equal(key, v1.ParamStoreKeyTallyParams) {
		panic("unexpected parameter")
	}
	s.order += "P"
	*ptr.(*v1.TallyParams) = v1.TallyParams{Quorum: "0.4", Threshold: "0.5", VetoThreshold: "0.33"}
}
func (s *inputs) TotalBondedTokens(sdk.Context) math.Int {
	s.order += "B"
	return math.NewInt(s.c.bonded)
}
func (s *inputs) IterateBondedValidatorsByPower(_ sdk.Context, f func(int64, staking.ValidatorI) bool) {
	if s.c.name == overrides {
		f(1, staking.Validator{OperatorAddress: sdk.ValAddress(early).String(), Status: staking.Bonded, Tokens: sdk.NewInt(75), DelegatorShares: sdk.MustNewDecFromStr("75")})
		f(2, staking.Validator{OperatorAddress: sdk.ValAddress(absent).String(), Status: staking.Bonded, Tokens: sdk.NewInt(60), DelegatorShares: sdk.MustNewDecFromStr("60")})
	}
	if s.c.tokens != 0 {
		f(0, staking.Validator{OperatorAddress: sdk.ValAddress(operator).String(), Status: staking.Bonded, Tokens: sdk.NewInt(s.c.tokens), DelegatorShares: sdk.MustNewDecFromStr(s.c.shares)})
	}
}
func (s *inputs) IterateDelegations(ctx sdk.Context, who sdk.AccAddress, f func(int64, staking.DelegationI) bool) {
	// The legacy keeper removes the previous vote before the next one.
	if s.previous != nil && ctx.KVStore(s.key).Has(gov.VoteKey(proposal, s.previous)) {
		panic("previous vote retained")
	}
	s.previous = who
	s.order += "d"
	if s.c.name == overrides {
		record := func(i int64, to sdk.AccAddress, shares string) {
			f(i, staking.Delegation{DelegatorAddress: who.String(), ValidatorAddress: sdk.ValAddress(to).String(), Shares: sdk.MustNewDecFromStr(shares)})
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
		f(0, staking.Delegation{DelegatorAddress: who.String(), ValidatorAddress: sdk.ValAddress(operator).String(), Shares: sdk.MustNewDecFromStr(s.c.delegated)})
	}
}

func runTally(c tallyCase) (bool, bool, v1.TallyResult, string) {
	key := store.NewKVStoreKey("gov")
	s := &inputs{c: c, key: key}
	dc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient"))
	k := keeper.NewKeeper(dc, key, s, accounts{}, nil, s, v1beta1.NewRouter(), nil, gov.DefaultConfig())
	votes := c.votes()
	for _, v := range votes {
		k.SetVote(ctx, v)
	}
	pass, burn, result := k.Tally(ctx, v1.Proposal{Id: proposal})
	for _, v := range votes {
		if _, ok := k.GetVote(ctx, proposal, sdk.MustAccAddressFromBech32(v.Voter)); ok {
			panic("unconsumed vote")
		}
	}
	return pass, burn, result, s.order
}
