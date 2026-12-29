// Compare Go time and Cosmos gogoproto JSON across the application modules.
// Run from a checkout with a pinned go.mod. See README.md.
package main

import (
	"encoding/hex"
	"fmt"
	"strings"
	"time"

	"github.com/cosmos/gogoproto/jsonpb"
	"github.com/cosmos/gogoproto/types"
)

func main() {
	arithmeticCases()
	timestampCases()
	conversionCases()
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

// Parse JSON durations separately. A protobuf value can be valid yet
// too large to fit a Go time.Duration.
func conversionCases() {
	for _, point := range []struct {
		s int64
		n int32
	}{
		{0, 0}, {0, -1}, {0, 1}, {-1, -999999999}, {1, 999999999},
		{-1, 1}, {1, -1}, {0, 1000000000}, {0, -1000000000},
		{-9223372036, -854775808}, {-9223372036, -854775809},
		{9223372036, 854775807}, {9223372036, 854775808},
		{-9223372037, 0}, {9223372037, 0},
		{-315576000000, 0}, {315576000000, 0},
		{-315576000001, 0}, {315576000001, -1000000000},
		{9223372037, -1}, {-9223372037, 1000000000},
	} {
		pb := &types.Duration{Seconds: point.s, Nanos: point.n}
		d, err := types.DurationFromProto(pb)
		outcome := fmt.Sprint(int64(d))
		if err == nil {
			back := types.DurationProto(d)
			if back.Seconds != point.s || back.Nanos != point.n {
				panic("duration did not round trip")
			}
		} else {
			// Preserve the keeper's check order independently of how
			// this protobuf library prints the rejected value.
			outcome = ""
			for _, suffix := range []string{"seconds out of range", "nanos out of range", "seconds and nanos have different signs", "out of range for time.Duration"} {
				if strings.HasSuffix(err.Error(), suffix) {
					outcome = suffix
					break
				}
			}
			if outcome == "" {
				panic(err)
			}
		}
		fmt.Printf("convert\t%d\t%d\t%s\n", point.s, point.n, outcome)
	}
}

// TimestampFromProto checks the calendar range first. The Go time.Time
// returned alongside an error may already contain normalized fields.
func timestampCases() {
	for _, point := range []struct {
		s int64
		n int32
	}{
		{-62135596801, 999999999}, {-62135596800, 0}, {-62135596800, 1},
		{-1, 999999999}, {0, 0}, {0, 1}, {1798370087, 494476740},
		{253402300799, 999999999}, {253402300800, 0},
		{-62135596801, -1}, {253402300800, 1000000000},
		{-62135596800, -1}, {0, -1}, {0, 1000000000}, {253402300799, 1000000000},
		{-9223372036854775808, -2147483648}, {9223372036854775807, 2147483647},
	} {
		pb := &types.Timestamp{Seconds: point.s, Nanos: point.n}
		got, err := types.TimestampFromProto(pb)
		outcome := "ok"
		if err == nil {
			back, err := types.TimestampProto(got)
			if err != nil || back.Seconds != point.s || back.Nanos != point.n {
				panic("timestamp did not round trip")
			}
		} else {
			outcome = ""
			for _, suffix := range []string{"before 0001-01-01", "after 10000-01-01", "nanos not in range [0, 1e9)"} {
				if strings.HasSuffix(err.Error(), suffix) {
					outcome = suffix
					break
				}
			}
			if outcome == "" {
				panic(err)
			}
		}
		fmt.Printf("timestamp\t%d\t%d\t%s\n", point.s, point.n, outcome)
	}
}

// Check arithmetic separately from wire validation. Go time.Unix accepts
// out-of-range fractional parts and time.Time.Sub saturates to a Duration.
func arithmeticCases() {
	for _, p := range []struct{ seconds, nanos int64 }{
		{-62135596800, 0}, {-2, -1000000001}, {-1, 999999999}, {0, -1},
		{0, 0}, {0, 1000000001}, {1750000000, 123456789}, {253402300799, 999999999},
	} {
		base := time.Unix(p.seconds, p.nanos).UTC()
		for _, d := range []time.Duration{-1 << 63, -1, 0, 1, time.Second + 1, 1<<63 - 1} {
			at := base.Add(d)
			fmt.Printf("add\t%d\t%d\t%d\t%d\t%d\n", p.seconds, p.nanos, d, at.Unix(), at.Nanosecond())
		}
	}
	for _, s := range []int64{-62135596800, -9223372037, 0, 9223372036, 253402300799} {
		for _, ns := range []int64{0, 145224192, 854775807, 999999999} {
			t := time.Unix(s, ns)
			epoch := time.Unix(0, 0)
			fmt.Printf("sub\t%d\t%d\t%d\t%d\n", s, ns, t.Sub(epoch).Nanoseconds(), epoch.Sub(t).Nanoseconds())
		}
	}
}
