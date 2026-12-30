package main

import (
	"fmt"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"time"
)

var now = time.Unix(1710000000, 123456789).UTC()

type contribution struct {
	ordinary, fast, first, next string
	initial, ratio              string
	expedited                   bool
}

func amount(text string) sdk.Coins {
	if text == "-" {
		return nil
	}
	value, err := sdk.ParseCoinsNormalized(text)
	if err != nil {
		panic(err)
	}
	return value
}

func failure(stage string, err error) string {
	space, code, _ := abci(err, false)
	return fmt.Sprintf("%s:%s/%d", stage, space, code)
}

func deposits() {
	emit := func(c contribution) {
		fmt.Printf("%s\t%s\t%s\t%s\t%s\t%s\t%t\t%s\n", c.ordinary, c.fast, c.first, c.next, c.initial, c.ratio, c.expedited, runDeposit(c, nil))
	}
	for _, fast := range []bool{false, true} {
		if fast && legacy {
			continue
		}
		for _, v := range [][4]string{
			{"-", "-", "0", "0"},
			{"-", "-", "0.5", "0"},
			{"-", "-", "0", "0.5"},
			{"1ubad", "-", "0", "0"},
			{"1ubad", "-", "0.5", "0.5"},
			{"3uatom,1ubad,5uosmo", "-", "0.5", "0"},
			{"1uatom,2uosmo", "-", "0.5", "0"},
			{"2uatom,1uosmo", "-", "0.5", "0"},
			{"2uatom,2uosmo", "-", "0.5", "0"},
			{"2uatom,2uosmo", "1uatom,3uosmo", "0.5", "0.5"},
			{"3uatom", "5uosmo", "0", "1"},
			{"3uatom", "4uosmo", "0", "0.5"},
			{"1uatom", "1uosmo", "0", "0.5"},
			{"1uatom", "2uosmo", "0", "0.5"},
			{"1uosmo", "-", "0", "0.5"},
			{"1uosmo", "1uatom", "0", "0.1"},
			{"3uatom,5uosmo", "-", "1", "1"},
			{"3uatom,5uosmo", "1ubad", "0", "0.5"},
			{"3uatom,5uosmo", "3uatom", "0", "0.5"},
			{"3uatom,5uosmo", "-", "0.5", "0.5"},
			{"5uatom,10uosmo", "-", "0.5", "0"},
			{"6uatom,10uosmo", "-", "0.5", "0"},
			{"6uatom,10uosmo", "5uatom,11uosmo", "0.5", "0.5"},
			{"11uatom,21uosmo", "-", "1", "1"},
			{"11uatom,21uosmo", "21uosmo", "1", "1"},
		} {
			emit(contribution{"3uatom,5uosmo", "11uatom,21uosmo", v[0], v[1], v[2], v[3], fast})
		}
		// A rounded zero requires a nonempty payment for IsAllGTE. The
		// per-deposit threshold instead requires the denomination itself.
		for _, v := range [][4]string{
			{"-", "-", "0.01", "0"},
			{"4uosmo", "-", "0.5", "0"},
			{"1uatom", "-", "0.5", "0"},
			{"1uatom", "-", "0", "0.5"},
			{"1uosmo", "-", "0", "0.5"},
			{"1uatom,1uosmo", "-", "0", "0.5"},
		} {
			emit(contribution{"1uatom,9uosmo", "2uatom,17uosmo", v[0], v[1], v[2], v[3], fast})
		}
	}
}

// Collect raw SDK keys for a proposal waiting on deposits, one whose
// second payment activates voting, and one that immediately goes to a vote.
func depositKeys() {
	for _, tc := range []struct {
		name, first, next string
		fast              bool
	}{
		{"pending", "1uatom", "-", false},
		{"activated", "2uatom,2uosmo", "1uatom,3uosmo", false},
		{"immediate", "3uatom,5uosmo", "-", false},
		{"expedited", "11uatom,21uosmo", "-", true},
	} {
		if tc.fast && legacy {
			continue
		}
		c := contribution{"3uatom,5uosmo", "11uatom,21uosmo", tc.first, tc.next, "0", "0", tc.fast}
		count := 0
		runDeposit(c, func(k, v []byte) {
			value := fmt.Sprintf("%x", v)
			// Proposal contents and module parameters are chain-specific.
			if k[0] == 0 || k[0] == 48 || k[0] == 16 {
				value = "-"
			}
			fmt.Printf("%s\t%x\t%s\n", tc.name, k, value)
			count++
		})
		if count == 0 {
			panic("expected successful proposal submission")
		}
	}
}
