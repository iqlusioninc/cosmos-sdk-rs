// Compare Go time and Cosmos gogoproto JSON across the application modules.
// Run from a checkout with a pinned go.mod. See README.md.
package main

import (
	"encoding/hex"
	"fmt"
	"time"

	"github.com/cosmos/gogoproto/jsonpb"
	"github.com/cosmos/gogoproto/types"
)

func main() {
	m := &jsonpb.Marshaler{}
	for _, point := range []struct {
		seconds int64
		nanos   int32
	}{
		{-62135596800, 0}, {-1, 1}, {0, 0}, {0, 1}, {1, 1000000},
		{123, 1000}, {123, 123456000}, {1798370087, 494476740},
		{253402300799, 999999999}, {-1, -1}, {0, -120000000},
		{-4, -120300000}, {-2, 100000000}, {0, 1000000000},
		{-315576000000, -999999999}, {315576000000, 999999999},
		{-315576000001, 0}, {315576000001, 0},
	} {
		s, ns := point.seconds, point.nanos
		t, err := m.MarshalToString(&types.Timestamp{Seconds: s, Nanos: ns})
		if err != nil {
			t = "invalid"
		}
		d, err := m.MarshalToString(&types.Duration{Seconds: s, Nanos: ns})
		if err != nil {
			d = "invalid"
		}
		fmt.Printf("json\t%d\t%d\t%s\t%s\n", s, ns, t, d)
	}

	for _, input := range []string{
		"0", "-0", "+0", "1s", "1.s", "1.000000001s", "1.0000000009s",
		".1ns", "+.5s", "1h0.1m2s", "-1h2m3.456789101s", "1us", "1µs",
		"1μs", "1001ns", "-1.05ms", "1m0s", "48h1m", ".123456789123456789123456789h",
		"9223372036854775807ns", "9223372036854775808ns", "-9223372036854775808ns",
		"-9223372036854775809ns", "2562047h47m16.854775807s", "2562047h47m16.854775808s",
		"", "-", ".", ".s", "1", "1d", "no", "1 s", "1h+2s", "1μ", "1\x00", "1\\", "1\"",
	} {
		d, err := time.ParseDuration(input)
		src := hex.EncodeToString([]byte(input))
		if err != nil {
			fmt.Printf("error\t%s\t%s\n", src, err)
		} else {
			fmt.Printf("parse\t%s\t%d\t%s\n", src, d, d)
		}
	}
}
