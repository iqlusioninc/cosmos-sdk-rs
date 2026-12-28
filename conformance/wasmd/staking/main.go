// Pass tab-separated delegation inputs to the real wasmd staking querier.
package main

import (
	"bufio"
	"bytes"
	"context"
	"encoding/hex"
	"fmt"
	"os"
	"strings"

	"cosmossdk.io/math"
	store "cosmossdk.io/store/types"
	"github.com/CosmWasm/wasmd/x/wasm/keeper"
	wasm "github.com/CosmWasm/wasmd/x/wasm/types"
	vm "github.com/CosmWasm/wasmvm/v2/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	distr "github.com/cosmos/cosmos-sdk/x/distribution/types"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

type snapshot struct {
	wasm.StakingKeeper
	receiving  bool
	rewards    sdk.DecCoins
	denom      string
	owner      sdk.AccAddress
	rows       []staking.Delegation
	validators map[string]staking.Validator
	reads      []string
}

func (s *snapshot) GetAllDelegatorDelegations(_ context.Context, owner sdk.AccAddress) ([]staking.Delegation, error) {
	if !bytes.Equal(s.owner, owner) {
		panic("wrong owner")
	}
	s.reads = append(s.reads, "rows")
	return s.rows, nil
}

func (s *snapshot) BondDenom(context.Context) (string, error) {
	s.reads = append(s.reads, "denom")
	return s.denom, nil
}

func (s *snapshot) GetValidator(_ context.Context, operator sdk.ValAddress) (staking.Validator, error) {
	key := hex.EncodeToString(operator)
	s.reads = append(s.reads, key)
	v, ok := s.validators[key]
	if !ok {
		panic("unexpected validator")
	}
	return v, nil
}

func raw(text string) []byte {
	data, err := hex.DecodeString(text)
	if err != nil {
		panic(err)
	}
	return data
}

func dec(text string) math.LegacyDec {
	var d math.LegacyDec
	if err := d.Unmarshal([]byte(text)); err != nil {
		panic(err)
	}
	return d
}

type branch struct{ store.MultiStore }

func (branch) CacheMultiStore() store.CacheMultiStore { return nil }

type distribution struct {
	wasm.DistributionKeeper
	s *snapshot
}

func (d distribution) DelegationRewards(_ context.Context, req *distr.QueryDelegationRewardsRequest) (*distr.QueryDelegationRewardsResponse, error) {
	if req.DelegatorAddress != d.s.owner.String() || req.ValidatorAddress != d.s.rows[0].ValidatorAddress {
		panic("wrong reward query")
	}
	d.s.reads = append(d.s.reads, "rewards")
	return &distr.QueryDelegationRewardsResponse{Rewards: d.s.rewards}, nil
}

func (s *snapshot) GetDelegation(_ context.Context, owner sdk.AccAddress, operator sdk.ValAddress) (staking.Delegation, error) {
	s.reads = append(s.reads, "delegation")
	if !bytes.Equal(s.owner, owner) {
		panic("wrong owner")
	}
	if len(s.rows) == 0 {
		return staking.Delegation{}, staking.ErrNoDelegation
	}
	if s.rows[0].ValidatorAddress != operator.String() {
		panic("wrong operator")
	}
	return s.rows[0], nil
}

func (s *snapshot) HasReceivingRedelegation(_ context.Context, owner sdk.AccAddress, operator sdk.ValAddress) (bool, error) {
	if !bytes.Equal(s.owner, owner) || s.rows[0].ValidatorAddress != operator.String() {
		panic("wrong redelegation key")
	}
	s.reads = append(s.reads, "receiving")
	return s.receiving, nil
}

func (s *snapshot) one(fields []string) ([]byte, error) {
	s.receiving = fields[3] == "1"
	if fields[4] != "-" {
		for _, item := range strings.Split(fields[4], ";") {
			amount := strings.Split(item, ",")
			s.rewards = append(s.rewards, sdk.DecCoin{Denom: amount[0], Amount: dec(amount[1])})
		}
	}
	op := sdk.ValAddress(raw(strings.Split(fields[2], ",")[0]))
	query := keeper.StakingQuerier(s, distribution{s: s})
	return query(sdk.Context{}.WithMultiStore(branch{}), &vm.StakingQuery{
		Delegation: &vm.DelegationQuery{Delegator: s.owner.String(), Validator: op.String()},
	})
}

func main() {
	prefix := os.Args[1]
	sdk.GetConfig().SetBech32PrefixForAccount(prefix, prefix+"pub")
	sdk.GetConfig().SetBech32PrefixForValidator(prefix+"valoper", prefix+"valoperpub")
	input := bufio.NewScanner(os.Stdin)
	for input.Scan() {
		fields := strings.Split(input.Text(), "\t")
		if len(fields) != 3 && len(fields) != 5 {
			panic("want owner, denom and positions")
		}
		s := &snapshot{owner: sdk.AccAddress(raw(fields[0])), denom: fields[1], validators: map[string]staking.Validator{}}
		for _, pos := range strings.Split(fields[2], ";") {
			if pos == "-" {
				continue
			}
			parts := strings.Split(pos, ",")
			operator := sdk.ValAddress(raw(parts[0])).String()
			if parts[1] == "-" {
				continue
			}
			tokens, ok := math.NewIntFromString(parts[1])
			if !ok {
				panic("invalid tokens")
			}
			s.rows = append(s.rows, staking.Delegation{DelegatorAddress: s.owner.String(), ValidatorAddress: operator, Shares: dec(parts[3])})
			s.validators[parts[0]] = staking.Validator{OperatorAddress: operator, Tokens: tokens, DelegatorShares: dec(parts[2])}
		}
		var resp []byte
		var err error
		if len(fields) == 5 {
			resp, err = s.one(fields)
		} else {
			query := keeper.StakingQuerier(s, nil)
			resp, err = query(sdk.Context{}, &vm.StakingQuery{AllDelegations: &vm.AllDelegationsQuery{Delegator: s.owner.String()}})
		}
		if err != nil {
			panic(err)
		}
		fmt.Printf("%s\t%s\t%s\t%s\n", prefix, input.Text(), strings.Join(s.reads, ","), resp)
	}
	if err := input.Err(); err != nil {
		panic(err)
	}
}
