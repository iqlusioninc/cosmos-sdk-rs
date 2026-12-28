// Compile alongside the unmodified wasmd keeper's api.go.
package keeper

import (
	"bytes"
	"fmt"
	"os"
	"strings"
	"testing"

	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/types/bech32"
)

func TestRecordAddressAPI(t *testing.T) {
	configure()
	out, err := os.Create(os.Getenv("COSMOS_WASMD_OUT"))
	if err != nil {
		t.Fatal(err)
	}
	defer out.Close()
	prefix := sdk.GetConfig().GetBech32AccountAddrPrefix()
	record := func(op string, input []byte, result []byte, gas uint64, err error) {
		reason := ""
		if err != nil {
			reason = err.Error()
		}
		if _, err := fmt.Fprintf(out, "%s\t%x\t%x\t%x\t%d\n", op, input, result, reason, gas); err != nil {
			t.Fatal(err)
		}
	}
	decode := func(s string) {
		data, gas, err := canonicalizeAddress(s)
		record("canonicalize", []byte(s), data, gas, err)
		gas, err = validateAddress(s)
		record("validate", []byte(s), nil, gas, err)
	}
	for _, s := range []string{"", " ", "invalid address", "OSmo1abc", "abc1abcde", "cosmos1qqqqqq", "osmo1qqqqqq", "cosmos1\xffqqqqqq"} {
		decode(s)
	}
	for _, n := range []int{0, 1, 19, 20, 21, 31, 32, 33, 48, 49, 255, 256} {
		data := bytes.Repeat([]byte{0x4b}, n)
		s, gas, err := humanizeAddress(data)
		record("humanize", data, []byte(s), gas, err)
		encoded, err := bech32.ConvertAndEncode(prefix, data)
		if err != nil {
			t.Fatal(err)
		}
		decode(encoded)
		decode(strings.ToUpper(encoded))
		wrong, err := bech32.ConvertAndEncode("other", data)
		if err != nil {
			t.Fatal(err)
		}
		decode(wrong)
	}
}
