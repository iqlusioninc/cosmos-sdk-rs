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
	"github.com/CosmWasm/wasmd/x/wasm/keeper"
	wasm "github.com/CosmWasm/wasmd/x/wasm/types"
	vm "github.com/CosmWasm/wasmvm/v2/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

type snapshot struct {
	wasm.StakingKeeper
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

func main() {
	prefix := os.Args[1]
	sdk.GetConfig().SetBech32PrefixForAccount(prefix, prefix+"pub")
	sdk.GetConfig().SetBech32PrefixForValidator(prefix+"valoper", prefix+"valoperpub")
	input := bufio.NewScanner(os.Stdin)
	for input.Scan() {
		fields := strings.Split(input.Text(), "\t")
		if len(fields) != 3 {
			panic("want owner, denom and positions")
		}
		s := &snapshot{owner: sdk.AccAddress(raw(fields[0])), denom: fields[1], validators: map[string]staking.Validator{}}
		for _, pos := range strings.Split(fields[2], ";") {
			if pos == "-" {
				continue
			}
			parts := strings.Split(pos, ",")
			operator := sdk.ValAddress(raw(parts[0])).String()
			tokens, ok := math.NewIntFromString(parts[1])
			if !ok {
				panic("invalid tokens")
			}
			s.rows = append(s.rows, staking.Delegation{DelegatorAddress: s.owner.String(), ValidatorAddress: operator, Shares: dec(parts[3])})
			s.validators[parts[0]] = staking.Validator{OperatorAddress: operator, Tokens: tokens, DelegatorShares: dec(parts[2])}
		}
		query := keeper.StakingQuerier(s, nil)
		resp, err := query(sdk.Context{}, &vm.StakingQuery{AllDelegations: &vm.AllDelegationsQuery{Delegator: s.owner.String()}})
		if err != nil {
			panic(err)
		}
		fmt.Printf("%s\t%s\t%s\t%s\n", prefix, input.Text(), strings.Join(s.reads, ","), resp)
	}
	if err := input.Err(); err != nil {
		panic(err)
	}
}
