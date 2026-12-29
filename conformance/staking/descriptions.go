// Exercise the SDK's actual setter, including the field-specific byte
// limits it applies after the preserve markers have been substituted.
package main

import (
	"fmt"
	"strings"

	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

func descriptions() {
	type fields = [5]string
	record := func(f fields) staking.Description {
		return staking.NewDescription(f[0], f[1], f[2], f[3], f[4])
	}
	prev := fields{"name", "id", "site", "contact", "about"}
	for mask := 0; mask < 32; mask++ {
		edit := fields{"", "new", "SITE", "[do-not-modify] ", "∆"}
		for i := range edit {
			if mask&(1<<i) != 0 {
				edit[i] = staking.DoNotModifyDesc
			}
		}
		d, err := record(prev).UpdateDescription(record(edit))
		must(err)
		fmt.Printf("mask-%d\t%s|%s|%s|%s|%s\n", mask, d.Moniker, d.Identity, d.Website, d.SecurityContact, d.Details)
	}
	for i, limit := range []int{70, 3000, 140, 140, 280} {
		for _, mode := range []string{"below", "at", "over", "kept", "cleared", "first"} {
			old := prev
			var edit fields
			wide := strings.Repeat("é", limit/2)
			switch mode {
			case "below":
				edit[i] = wide[2:] + "x"
			case "at":
				edit[i] = wide
			case "over":
				edit[i] = wide + "x"
			case "kept":
				old[i] = wide + "x"
				edit[i] = staking.DoNotModifyDesc
			case "cleared":
				old[i] = wide + "x"
			case "first":
				for j := i; j < len(edit); j++ {
					edit[j] = strings.Repeat("a", 3001)
				}
			}
			d, err := record(old).UpdateDescription(record(edit))
			fmt.Printf("%d-%s\t", i, mode)
			if err != nil {
				space, code, _ := abciError(err, false)
				fmt.Printf("%s/%d %s\n", space, code, err)
			} else {
				a := fields{d.Moniker, d.Identity, d.Website, d.SecurityContact, d.Details}
				fmt.Printf("%d\n", len(a[i]))
			}
		}
	}
}
