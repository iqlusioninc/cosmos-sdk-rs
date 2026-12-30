// Compare the public vesting-account methods of each supported SDK.
package main

import (
	"fmt"
	"os"
	"time"

	sdk "github.com/cosmos/cosmos-sdk/types"
	v "github.com/cosmos/cosmos-sdk/x/auth/vesting/types"
)

type account interface {
	GetVestedCoins(time.Time) sdk.Coins
	GetVestingCoins(time.Time) sdk.Coins
	LockedCoins(time.Time) sdk.Coins
	TrackDelegation(time.Time, sdk.Coins, sdk.Coins)
	TrackUndelegation(sdk.Coins)
}

type updater interface {
	UpdateSchedule(time.Time, sdk.Coins) error
}

func coins(n int64) sdk.Coins {
	return sdk.NewCoins(sdk.NewInt64Coin("utest", n))
}

func amount(c sdk.Coins) string {
	return c.AmountOf("utest").String()
}

func run(kind string, total, now, refund int64) {
	t := time.Unix(now, 999999999)
	base := &v.BaseVestingAccount{
		OriginalVesting:  coins(total),
		DelegatedFree:    coins(3),
		DelegatedVesting: coins(2),
		EndTime:          106,
	}
	var a account
	switch kind {
	case "continuous":
		a = &v.ContinuousVestingAccount{BaseVestingAccount: base, StartTime: 100}
	case "delayed":
		a = &v.DelayedVestingAccount{BaseVestingAccount: base}
	case "permanent":
		a = &v.PermanentLockedAccount{BaseVestingAccount: base}
	case "periodic":
		a = &v.PeriodicVestingAccount{BaseVestingAccount: base, StartTime: 100,
			VestingPeriods: []v.Period{
				{Length: 1, Amount: coins(total / 3)},
				{Length: 2, Amount: coins(total / 2)},
				{Length: 3, Amount: coins(total - total/3 - total/2)},
			},
		}
	}
	vested := a.GetVestedCoins(t)
	fmt.Printf("%s\t%d\t%d\t%d\t%d\t%s\t%s\t%s", kind, total, now, refund, len(vested), amount(vested), amount(a.GetVestingCoins(t)), amount(a.LockedCoins(t)))
	a.TrackDelegation(t, coins(45), coins(29))
	fmt.Printf("\t%s\t%s\t%s", amount(base.DelegatedVesting), amount(base.DelegatedFree), amount(a.LockedCoins(t)))
	a.TrackUndelegation(coins(refund))
	fmt.Printf("\t%s\t%s\t%s", amount(base.DelegatedVesting), amount(base.DelegatedFree), amount(a.LockedCoins(t)))
	if u, ok := a.(updater); ok {
		if err := u.UpdateSchedule(t, coins(7).Add(sdk.NewInt64Coin("uother", 11))); err != nil {
			panic(err)
		}
	}
	if len(base.OriginalVesting) != 1 {
		panic("unexpected reward denomination")
	}
	fmt.Printf("\t%s\n", amount(base.OriginalVesting))
}

// Record ordered coin sets before and after repeated refunds. Denominations
// can occur on either side, both sides, or neither side.
func refunds() {
	coin := sdk.NewInt64Coin
	vests := sdk.NewCoins(coin("aaa", 31), coin("uosmo", 17), coin("zzz", 7))
	free := sdk.NewCoins(coin("bbb", 5), coin("uosmo", 4), coin("zzz", 9))
	base := v.BaseVestingAccount{DelegatedVesting: vests, DelegatedFree: free}
	for _, amount := range []sdk.Coins{
		sdk.NewCoins(coin("uosmo", 3)),
		sdk.NewCoins(coin("aaa", 2), coin("bbb", 5), coin("uosmo", 5), coin("zzz", 9)),
		sdk.NewCoins(coin("missing", 100)),
		sdk.NewCoins(coin("uosmo", 13), coin("zzz", 8)),
		sdk.NewCoins(coin("aaa", 99)),
	} {
		fmt.Printf("%s\t%s\t%s\t", base.DelegatedVesting, base.DelegatedFree, amount)
		base.TrackUndelegation(amount)
		fmt.Printf("%s\t%s\t%d\n", base.DelegatedVesting, base.DelegatedFree, len(base.DelegatedVesting)+len(base.DelegatedFree))
	}
}

// Capture every denomination and retain rounded zero coins in GetVestedCoins.
func balances() {
	coin := sdk.NewInt64Coin
	original := sdk.NewCoins(coin("aaa", 1), coin("bbb", 17), coin("ccc", 10))
	periods := []v.Period{
		{Length: 1, Amount: sdk.NewCoins(coin("aaa", 1), coin("ccc", 1))},
		{Length: 3, Amount: sdk.NewCoins(coin("bbb", 9), coin("ccc", 2))},
		{Length: 2, Amount: sdk.NewCoins(coin("ccc", 1))},
		{Length: 4, Amount: sdk.NewCoins(coin("bbb", 8), coin("ccc", 5))},
		{Length: 2, Amount: sdk.NewCoins(coin("ccc", 1))},
	}
	base := &v.BaseVestingAccount{
		OriginalVesting: original, EndTime: 112,
		DelegatedVesting: sdk.NewCoins(coin("aaa", 1), coin("bbb", 5), coin("ddd", 3)),
	}
	for _, test := range []struct {
		name string
		a    account
	}{
		{"periodic", &v.PeriodicVestingAccount{BaseVestingAccount: base, StartTime: 100, VestingPeriods: periods}},
		{"continuous", &v.ContinuousVestingAccount{BaseVestingAccount: base, StartTime: 100}},
		{"delayed", &v.DelayedVestingAccount{BaseVestingAccount: base}},
		{"permanent", &v.PermanentLockedAccount{BaseVestingAccount: base}},
	} {
		for t := int64(99); t <= 113; t++ {
			now := time.Unix(t, 999999999)
			// Use a marker so empty results are visible in every column.
			show := func(c sdk.Coins) string {
				if len(c) == 0 {
					return "-"
				}
				return c.String()
			}
			fmt.Printf("%s\t%d\t%s\t%s\t%s\n", test.name, t, show(test.a.GetVestedCoins(now)), show(test.a.GetVestingCoins(now)), show(test.a.LockedCoins(now)))
		}
	}
}

// Run the base account on multi-denomination inputs. The balance
// passed to TrackDelegation is the balance before the bank debit.
func track(b *v.BaseVestingAccount, balance, remaining, amount sdk.Coins) (err string) {
	defer func() {
		if message := recover(); message != nil {
			err = fmt.Sprint(message)
		}
	}()
	b.TrackDelegation(balance, remaining, amount)
	return ""
}

func delegations() {
	c := sdk.NewInt64Coin
	balance := sdk.Coins{c("aaa", 12), c("bbb", 20), c("ccc", 3)}
	vesting := sdk.Coins{c("aaa", 2), c("bbb", 6), c("zzz", 4)}
	free := sdk.Coins{c("bbb", 2), c("ccc", 1), c("ddd", 5)}
	for _, remaining := range []sdk.Coins{
		{}, {c("aaa", 1)}, {c("bbb", 6), c("ccc", 2)},
		{c("aaa", 10), c("bbb", 11), c("ccc", 2)},
	} {
		for _, amt := range []sdk.Coins{
			{}, {c("aaa", 1)}, {c("bbb", 5)}, {c("ccc", 3)},
			{c("aaa", 8), c("bbb", 4), c("ccc", 2)},
			{c("aaa", 12), c("bbb", 20), c("ccc", 3)},
			{c("aaa", 5), c("aaa", 4)}, {c("bbb", 11), c("aaa", 1)},
			{c("aaa", 0)}, {c("aaa", 13)}, {c("aaa", 3), c("bbb", 21)}, {c("ddd", 1)},
		} {
			base := v.BaseVestingAccount{DelegatedVesting: vesting, DelegatedFree: free}
			err := track(&base, balance, remaining, amt)
			fmt.Printf("%s\t%s\t%s\t%s\t%s\t", vesting, free, balance, remaining, amt)
			if err != "" {
				fmt.Printf("panic %s\n", err)
			} else {
				fmt.Printf("%s %s\n", base.DelegatedVesting, base.DelegatedFree)
			}
		}
	}
}

func main() {
	if len(os.Args) == 2 && os.Args[1] == "delegations" {
		delegations()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "balances" {
		balances()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "refunds" {
		refunds()
		return
	}

	for _, kind := range []string{"continuous", "delayed", "periodic", "permanent"} {
		for _, total := range []int64{5, 99, 101, 9_007_199_254_740_993} {
			for t := int64(99); t <= 107; t++ {
				for _, refund := range []int64{2, 12, 37} {
					run(kind, total, t, refund)
				}
			}
		}
	}
}
