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
	failure     string
	calls       string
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
			must(m.signatures(st, pub, votes))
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

// The keeper uses RoundInt64 rather than truncation even for an odd window.
// Vary each boundary separately so the fixture also covers validation order.
func slashingParams(nilFields bool) {
	emit := func(window int64, minimum string, jail int64, double, down string) {
		p := slashing.Params{SignedBlocksWindow: window, DowntimeJailDuration: time.Duration(jail)}
		if minimum != "-" {
			p.MinSignedPerWindow = decimal(minimum)
		}
		if double != "-" {
			p.SlashFractionDoubleSign = decimal(double)
		}
		if down != "-" {
			p.SlashFractionDowntime = decimal(down)
		}
		m := memory{data: make(map[string][]byte)}
		fmt.Printf("%d\t%s\t%d\t%s\t%s\t%s\n", window, minimum, jail, double, down, m.checkSlashing(p))
	}
	if nilFields {
		emit(1, "-", 1, "0", "0")
		emit(1, "0", 1, "-", "0")
		emit(1, "0", 1, "0", "-")
		emit(1, "-", -1, "-", "-")
		return
	}
	for _, w := range []int64{1, 3, 5, 7, 80000, 1<<53 + 1, 1<<63 - 1} {
		for _, f := range []string{"0", "0.499999999999999999", "0.5", "0.500000000000000001", "0.8", "1"} {
			emit(w, f, 1, "0.05", "0")
		}
	}
	for _, w := range []int64{0, -1} {
		emit(w, "-1", 0, "-1", "-1")
	}
	for _, jail := range []int64{0, -1, -1500, -1 << 63} {
		emit(10, "0.5", jail, "0.05", "0")
	}
	for _, f := range []string{"-0.000000000000000001", "1.000000000000000001", "0", "1"} {
		emit(5, f, 1, "0", "0")
		emit(5, "0.8", 1, f, "0")
		emit(5, "0.8", 1, "1", f)
	}
	emit(2, "1.1", 0, "2", "-1")
	emit(2, "0.9", 0, "2", "-1")
	emit(2, "0.9", 1, "2", "-1")
}

// Drive the real slashing keeper at its first eligible height. Return errors
// at the staking interface where the pinned SDK exposes them.
func downtimePenalties() {
	pub := &ed25519.PubKey{Key: bytes.Repeat([]byte{0x34}, 32)}
	cons := sdk.ConsAddress(pub.Address())
	for _, vote := range []string{"m", "s"} {
		missed := int64(2)
		if vote == "s" {
			missed++
		}
		for _, failure := range penaltyFailures {
			for _, cursor := range []int64{0, 7, 4097} {
				m := memory{data: make(map[string][]byte), power: &powerTrace{}}
				v := slashing.ValidatorSigningInfo{Address: cons.String(), IndexOffset: cursor, JailedUntil: time.Unix(0, 0).UTC(), MissedBlocksCounter: missed}
				before, err := v.Marshal()
				must(err)
				key := string(slashing.ValidatorSigningInfoKey(cons))
				m.data[key] = before
				st := &penalties{failure: failure}
				err = m.signatures(st, pub, vote)
				fmt.Printf("%s\t%s\t%x\t%d\t%s\t%t\t%x\n", vote, failure, before, st.distributed, st.calls, err != nil, m.data[key])
			}
		}
	}
}
