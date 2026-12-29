// Capture the exact record written by x/slashing on a first bond or re-bond.
package main

import (
	"bytes"
	"fmt"
	"time"

	"github.com/cosmos/cosmos-sdk/crypto/keys/ed25519"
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

// Keep the slash and jail calls at the staking boundary. The real slashing
// keeper decides when to take them and stores the final signing record.
type penalties struct {
	slashing.StakingKeeper
	distributed int64
	jailed      bool
}

func downtime() {
	pub := &ed25519.PubKey{Key: bytes.Repeat([]byte{0x34}, 32)}
	cons := sdk.ConsAddress(pub.Address())
	for _, cursor := range []int64{0, 7, 4097} {
		for _, votes := range []string{"s", "m", "mmmm", "mmsss", "ssmmm", "mmssm", "ssmmssmm", "smmssmmm"} {
			m := memory{data: make(map[string][]byte), power: &powerTrace{}}
			v := slashing.ValidatorSigningInfo{Address: cons.String(), StartHeight: 4, IndexOffset: cursor, JailedUntil: time.Unix(0, 0).UTC()}
			before, err := v.Marshal()
			must(err)
			key := string(slashing.ValidatorSigningInfoKey(cons))
			m.data[key] = before
			st := &penalties{}
			m.signatures(st, pub, votes)
			if (st.distributed != 0) != st.jailed {
				panic("incomplete downtime penalty")
			}
			fmt.Printf("%s\t%x\t%d\t%x\n", votes, before, st.distributed, m.data[key])
		}
	}
}

func penaltyParams() slashing.Params {
	p := slashing.DefaultParams()
	p.SignedBlocksWindow = 4
	p.MinSignedPerWindow = decimal("0.5")
	p.DowntimeJailDuration = 100 * time.Second
	return p
}
