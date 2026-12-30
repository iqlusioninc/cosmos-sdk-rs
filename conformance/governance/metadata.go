package main

import (
	"encoding/json"
	"fmt"

	gov "github.com/cosmos/cosmos-sdk/x/gov/types"
)

// Run both JSON decoding and the proposal entry point. A type mismatch
// makes metadata opaque, whereas a decoded empty title can reject a proposal.
func metadataCases() {
	c := contribution{"5uosmo", "7uosmo", "1uosmo", "-", "0", "0", false}
	for _, raw := range []string{
		"", "ipfs://metadata", " ", "null", "[]", "true", "{}", "1e1000",
		`{"title":"title","summary":"summary"}`,
		`{"summary":"summary","title":"different"}`,
		`{"title":"title","summary":"different"}`,
		`{"title":null,"summary":"summary"}`,
		`{"title":"title","TITLE":null,"summary":"summary"}`,
		`{"Title":"old","title":"title","ſummary":"summary"}`,
		`{"title":"old","TITLE":"new","summary":"summary"}`,
		`{"title":1,"title":"title","summary":"summary"}`,
		`{"title":"title","summary":"summary","authors":[]}`,
		`{"title":"x","authors":"name"}`,
		`{"title":"x","authors":[null,"name"]}`,
		`{"title":"x","AUTHORS":[{},null]}`,
		`{"title":"x","authors":null}`,
		`{"title":"x","details":12,"details":"string"}`,
		`{"title":"x","proposal_forum_url":false}`,
		`{"title":"x","vote_option_context":{}}`,
		`{"title":"x","other":[true,1e2000,{"authors":1}]}`,
		`{"title":"title","summary":"summary"} []`,
		`{"\u0074itle":"title","summary":"sum\u006dary"}`,
		`{"title":"\ud800","summary":"\ud800\udc01"}`,
		"{\"title\":\"\xff\",\"summary\":\"\xf0\x80\"}",
	} {
		var doc gov.ProposalMetadata
		decoded := "-"
		if err := json.Unmarshal([]byte(raw), &doc); err == nil {
			decoded = fmt.Sprintf("%x:%x", doc.Title, doc.Summary)
		}
		outcome := runSubmission(c, nil, standardText(raw))
		fmt.Printf("%x\t%s\t%s\n", raw, decoded, outcome)
	}
}
