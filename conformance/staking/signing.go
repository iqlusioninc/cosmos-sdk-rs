// Capture the exact record written by x/slashing on a first bond or re-bond.
package main

import (
	"bytes"
	"fmt"
	"time"

	sdk "github.com/cosmos/cosmos-sdk/types"
	slashing "github.com/cosmos/cosmos-sdk/x/slashing/types"
)

func signingInfo() {
	cons := sdk.ConsAddress(bytes.Repeat([]byte{0x9b}, 20))
	for _, height := range []int64{0, 1, 79255002, 1<<32 + 1} {
		for _, old := range []*slashing.ValidatorSigningInfo{
			nil,
			{Address: cons.String(), StartHeight: 25, IndexOffset: 4234, JailedUntil: time.Unix(0, 0), MissedBlocksCounter: 33},
			{Address: "stored", StartHeight: 301, IndexOffset: 23, JailedUntil: time.Unix(1856112345, 501), Tombstoned: true, MissedBlocksCounter: 5},
			{Address: cons.String(), StartHeight: 66, JailedUntil: time.Time{}},
		} {
			var prior []byte
			if old != nil {
				var err error
				prior, err = old.Marshal()
				must(err)
			}
			m := memory{data: make(map[string][]byte)}
			key := string(slashing.ValidatorSigningInfoKey(cons))
			if prior != nil {
				m.data[key] = prior
			}
			m.bondSigningInfo(height, cons)
			if len(m.data) != 1 || len(m.data[key]) == 0 {
				panic("expected one signing record")
			}
			fmt.Printf("%d\t%s\t%x\t%x\n", height, cons.String(), prior, m.data[key])
		}
	}
}
