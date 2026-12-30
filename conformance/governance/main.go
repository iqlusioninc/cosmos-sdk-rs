// Compare the v1 voting entry points, preserving the option order and the
// exact decimal spellings the application passes to the keeper.
package main

import (
	"bytes"
	"fmt"
	"os"
	"strings"

	sdk "github.com/cosmos/cosmos-sdk/types"
	gov "github.com/cosmos/cosmos-sdk/x/gov/types/v1"
)

const proposal uint64 = 0x0102030405060708
const metadata = "v1"

var voter = sdk.AccAddress(bytes.Repeat([]byte{0x11}, 20))

type ballot struct {
	single  bool
	options gov.WeightedVoteOptions
}

func (b ballot) vote() *gov.MsgVote {
	return &gov.MsgVote{ProposalId: proposal, Voter: voter.String(), Option: b.options[0].Option, Metadata: metadata}
}
func (b ballot) weighted() *gov.MsgVoteWeighted {
	return &gov.MsgVoteWeighted{ProposalId: proposal, Voter: voter.String(), Options: b.options, Metadata: metadata}
}

func vote(choice int32, weight string) *gov.WeightedVoteOption {
	return &gov.WeightedVoteOption{Option: gov.VoteOption(choice), Weight: weight}
}

func emit(b ballot) {
	var fields []string
	for _, option := range b.options {
		fields = append(fields, fmt.Sprintf("%d:%s", int32(option.Option), option.Weight))
	}
	kind := "weighted"
	if b.single {
		kind = "single"
	}
	key, value, err := apply(b)
	outcome := "ok"
	if err != nil {
		if len(key)+len(value) != 0 {
			panic("rejected vote wrote state")
		}
		codespace, code, _ := abci(err, false)
		outcome = fmt.Sprintf("%s/%d", codespace, code)
		for _, reason := range []string{"duplicated vote option", "total weight overflow 1.00", "total weight lower than 1.00"} {
			if strings.HasPrefix(strings.ToLower(err.Error()), reason) {
				want := reason
				if legacy {
					want = strings.ToUpper(reason[:1]) + reason[1:]
				}
				if !strings.HasPrefix(err.Error(), want) {
					panic(err)
				}
				outcome += " " + reason
			}
		}
	}
	fmt.Printf("%s\t%s\t%x\t%x\t%s\n", kind, strings.Join(fields, ","), key, value, outcome)
}

func main() {
	if len(os.Args) == 2 && os.Args[1] == "limits" {
		limits()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "metadata" {
		metadataCases()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "keys" {
		depositKeys()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "deposits" {
		deposits()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "cancel" {
		cancellations()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "deadlines" {
		deadlines()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "tally" {
		tallies()
		return
	}
	for _, n := range []int32{-1, 0, 1, 2, 3, 4, 5, 257, 2147483647} {
		emit(ballot{true, gov.WeightedVoteOptions{vote(n, "")}})
		emit(ballot{false, gov.WeightedVoteOptions{vote(n, "1")}})
	}
	for _, w := range []string{"", "0", "-1", "0.000000000000000001", "0.999999999999999999", "1.000000000000000001", "1.0000000000000000000", "1.000000000000000000", "+1", "01.00", "1.", ".1", "1e0", "NaN", " 1"} {
		emit(ballot{false, gov.WeightedVoteOptions{vote(4, w)}})
	}
	for _, opts := range []gov.WeightedVoteOptions{
		nil, {},
		{vote(1, "0.25"), vote(2, "0.750")},
		{vote(2, "0.999999999999999999"), vote(4, "0.000000000000000001")},
		{vote(2, "0.999999999999999999"), vote(4, "0.000000000000000002")},
		{vote(2, "0.499999999999999999"), vote(4, "0.5")},
		{vote(1, "1"), vote(1, "1")},
		{vote(1, "0.50"), vote(1, "0.5")},
		{vote(1, "1"), vote(1, "0")},
		{vote(4, "0.25"), vote(3, "0.25"), vote(2, "0.25"), vote(1, "0.25")},
		{vote(4, "0.25"), vote(3, "0.25"), vote(2, "0.25"), vote(1, "0.25"), vote(4, "0.25")},
		{vote(4, "1"), vote(3, "1"), vote(2, "0")},
		{vote(4, "1"), vote(3, "1"), vote(4, "1")},
	} {
		emit(ballot{false, opts})
	}
}
