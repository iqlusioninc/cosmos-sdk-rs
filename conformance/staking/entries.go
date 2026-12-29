package main

import (
	"fmt"
	"strings"

	sdk "github.com/cosmos/cosmos-sdk/types"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

// Entry settlement for both queues. The bank and the real keeper append
// to the same log, so index removal can be checked against payment order.
type entryBank struct {
	staking.BankKeeper
	steps []string
	data  map[string][]byte
}

func (b *entryBank) UndelegateCoinsFromModuleToAccount(_ bankContext, pool string, account sdk.AccAddress, coins sdk.Coins) error {
	if pool != staking.NotBondedPoolName || !account.Equals(owner) || len(coins) != 1 {
		panic("unexpected unbonding transfer")
	}
	b.steps = append(b.steps, "pay:"+coins[0].Amount.String())
	return nil
}

func entries() {
	for _, kind := range []string{"withdraw", "move"} {
		for _, batch := range []string{"due", "past", "future", "hold", "zero", "due,zero,past", "hold,due,future,past", "future,hold", "past,hold,due,zero,future"} {
			bank := &entryBank{}
			k, ctx := delegationKeeper(bank, nil)
			u := staking.UnbondingDelegation{DelegatorAddress: owner.String(), ValidatorAddress: val.String()}
			r := staking.Redelegation{DelegatorAddress: owner.String(), ValidatorSrcAddress: val.String(), ValidatorDstAddress: destination.String()}
			for i, mode := range strings.Split(batch, ",") {
				height := int64(i + 1)
				end := deadline(5)
				value := number(height)
				switch mode {
				case "past":
					end = deadline(4)
				case "future":
					end = deadline(6)
				case "zero":
					value = number(0)
				}
				ue := staking.UnbondingDelegationEntry{CreationHeight: height, CompletionTime: end, InitialBalance: number(height + 9), Balance: value}
				re := staking.RedelegationEntry{CreationHeight: height, CompletionTime: end, InitialBalance: value, SharesDst: decimal("1")}
				setIdentity(&ue, &re, uint64(40+height), mode == "hold")
				u.Entries = append(u.Entries, ue)
				r.Entries = append(r.Entries, re)
			}
			seedEntries(k, ctx, u, r)
			bank.steps = nil
			var result sdk.Coins
			var err error
			var left []string
			if kind == "withdraw" {
				result, err = k.CompleteUnbonding(ctx, owner, val)
				must(err)
				if raw, ok := bank.data[string(staking.GetUBDKey(owner, val))]; ok {
					var stored staking.UnbondingDelegation
					must(stored.Unmarshal(raw))
					for _, e := range stored.Entries {
						left = append(left, fmt.Sprint(e.CreationHeight))
					}
				}
			} else {
				result, err = k.CompleteRedelegation(ctx, owner, val, destination)
				must(err)
				if raw, ok := bank.data[string(staking.GetREDKey(owner, val, destination))]; ok {
					var stored staking.Redelegation
					must(stored.Unmarshal(raw))
					for _, e := range stored.Entries {
						left = append(left, fmt.Sprint(e.CreationHeight))
					}
				}
			}
			var trace []string
			for _, step := range bank.steps {
				if strings.HasPrefix(step, "del:38") || strings.HasPrefix(step, "pay:") {
					trace = append(trace, step)
				}
			}
			fmt.Printf("%s\t%s\t%s\t%s\t%s\n", kind, batch, strings.Join(trace, ","), strings.Join(left, ","), result.AmountOf(staking.DefaultParams().BondDenom))
		}
	}
}
