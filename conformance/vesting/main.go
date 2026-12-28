// Compare the public vesting-account methods of each supported SDK.
package main

import (
	"fmt"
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

func main() {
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
