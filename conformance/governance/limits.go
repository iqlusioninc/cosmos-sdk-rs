package main

import (
	"fmt"
	"strings"
)

type proposalText struct {
	metadata, title, summary string
	limit                    uint64
}

func standardText(raw string) proposalText {
	return proposalText{raw, "title", "summary", 0}
}

func limits() {
	c := contribution{"5uosmo", "7uosmo", "1uosmo", "-", "0", "0", false}
	for _, limit := range []uint64{0, 5, 10200} {
		n := int(limit)
		if n == 0 {
			n = 255
		}
		boundary := strings.Repeat("m", n)
		summary := strings.Repeat("s", 40*n)
		for _, tc := range []proposalText{
			{boundary, "t", "s", limit},
			{boundary + "x", "t", "s", limit},
			{"m", boundary, "s", limit},
			{"m", boundary, summary, limit},
			{"m", boundary + "x", summary, limit},
			{"m", "t", summary + "x", limit},
			{"m", boundary + "x", summary + "x", limit},
			{boundary + "x", "t", summary + "x", limit},
			{"m", boundary[1:] + "é", "s", limit},
			{"m", "t", summary + "é", limit},
		} {
			result := runSubmission(c, nil, tc)
			fmt.Printf("%d\t%d\t%d\t%d\t%s\n", limit, len(tc.metadata), len(tc.title), len(tc.summary), result)
		}
	}
}
