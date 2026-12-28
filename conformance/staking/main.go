// Call the SDK staking keeper, then redeem the shares it approved.
package main

import (
	"fmt"

	sdk "github.com/cosmos/cosmos-sdk/types"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

type accounts struct{ staking.AccountKeeper }

func (accounts) GetModuleAddress(string) sdk.AccAddress { return owner }

var owner = sdk.AccAddress(make([]byte, 20))
var operator = sdk.ValAddress(make([]byte, 20))

func run(tokens int64, shares, held string, request int64) {
	v := staking.Validator{
		OperatorAddress: operator.String(),
		Tokens:          number(tokens), DelegatorShares: decimal(shares),
	}
	d := staking.Delegation{DelegatorAddress: owner.String(), ValidatorAddress: operator.String(), Shares: decimal(held)}
	fmt.Printf("%d\t%s\t%s\t%d\t", tokens, shares, held, request)
	redeemed, err := check(v, d, request)
	if err != nil {
		fmt.Println(err.Error())
		return
	}
	next, payment := v.RemoveDelShares(redeemed)
	fmt.Printf("%s\t%s\t%s\t%s\n", redeemed, payment, next.Tokens, next.DelegatorShares)
}

func main() {
	for _, pool := range []struct {
		tokens       int64
		shares, held string
	}{
		{0, "3", "1"},
		{1, "1", "1"},
		{3, "10", "3.333333333333333333"},
		{3, "10", "3.333333333333333332"},
		{7, "3", "3"},
		{45, "45.000000000000000001", "45.000000000000000001"},
		{99, "120.125", "100.1"},
		{100, "1.000000000000000001", "1"},
		{101, "0.000000000000000001", "0.000000000000000001"},
		{9007199254740993, "15007199254740993.123456789123456789", "15007199254740993.123456789123456789"},
	} {
		for _, request := range []int64{0, 1, 2, 7, 15, pool.tokens / 2, pool.tokens, pool.tokens + 1} {
			run(pool.tokens, pool.shares, pool.held, request)
		}
	}
}
