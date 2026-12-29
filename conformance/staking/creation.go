// Exercise MsgCreateValidator through the owner lookup. A registered
// operator makes a valid request stop at the first state-dependent check
// after the commission floor and the fork's optional ceiling.
package main

import (
	"fmt"
	"strings"

	sdk "github.com/cosmos/cosmos-sdk/types"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

func creationCases() {
	emit := func(kind, rate, maxRate, step string, value, minimum int64) {
		validator := makeValidator(operator, staking.Bonded)
		msg := staking.MsgCreateValidator{
			ValidatorAddress: operator.String(), DelegatorAddress: owner.String(),
			Description: staking.Description{Moniker: "example"},
			Pubkey:      validator.ConsensusPubkey,
			Value:       sdk.Coin{Denom: "stake", Amount: number(value)},
		}
		if kind == "key" {
			msg.Pubkey = nil
		}
		if kind == "denom" {
			msg.Value.Denom = "x"
		}
		if kind == "description" {
			msg.Description = staking.Description{}
		}
		if kind == "identity" {
			msg.Description = staking.Description{Identity: "operator"}
		}
		if rate != "-" {
			msg.Commission.Rate = decimal(rate)
		}
		if maxRate != "-" {
			msg.Commission.MaxRate = decimal(maxRate)
		}
		if step != "-" {
			msg.Commission.MaxChangeRate = decimal(step)
		}
		if minimum != -2 {
			msg.MinSelfDelegation = number(minimum)
		}
		fmt.Printf("%s\t%s\t%s\t%s\t%d\t%d\t", kind, rate, maxRate, step, value, minimum)
		defer func() {
			if e := recover(); e != nil {
				if !strings.Contains(fmt.Sprint(e), "nil pointer dereference") {
					panic(e)
				}
				fmt.Println("0\tpanic\t0\tnil number")
			}
		}()
		reads, err := tryCreate(validator, msg)
		if err == nil {
			panic("accepted a duplicate owner")
		}
		space, code, _ := abciError(err, false)
		fmt.Printf("%d\t%s\t%d\t%s\n", reads, space, code, err.Error())
	}
	for _, kind := range []string{"key", "denom", "description", "identity"} {
		emit(kind, "0.1", "1", "0.05", 10, 1)
		emit(kind, "-", "-", "-", 0, -2)
	}
	for _, q := range [][3]string{
		{"-", "-", "-"}, {"0", "-", "-"}, {"-", "0", "-"}, {"0", "0", "-"},
		{"-", "-0.01", "-"}, {"-", "1.01", "-"}, {"-0.01", "1", "-"}, {"1", "0.9", "-"},
		{"0.1", "0.4", "-0.01"}, {"0.1", "0.4", "0.41"}, {"0", "0", "0"}, {"0.1", "0.1", "0.1"},
	} {
		emit("rates", q[0], q[1], q[2], 10, 1)
	}
	for _, min := range []int64{-2, -1, 0, 1, 10, 11} {
		emit("minimum", "0.1", "1", "0", 10, min)
		emit("minimum", "0.01", "1", "0", 10, min)
	}
	for _, rate := range []string{"0", "0.039999999999999999", "0.04", "0.25", "0.250000000000000001", "0.6", "0.600000000000000001", "1", "1.000000000000000001"} {
		emit("commission", rate, "1", "0.05", 10, 1)
	}
	emit("amount", "0.1", "1", "0.01", -1, 1)
	emit("description", "-", "-", "-", 10, 0)
}
