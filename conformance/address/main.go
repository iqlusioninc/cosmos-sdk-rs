// Record SDK address, x/auth codec and btcutil transport behavior for the same bytes.
package main

import (
	"bytes"
	"fmt"
	"os"
	"strings"

	btc "github.com/cosmos/btcutil/bech32"
	"github.com/cosmos/cosmos-sdk/codec/address"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/types/bech32"
)

func must(text string, err error) string {
	if err != nil {
		panic(err)
	}
	return text
}

func result(data []byte, err error) string {
	if err != nil {
		return fmt.Sprintf("error:%x", err.Error())
	}
	return fmt.Sprintf("ok:%x", data)
}

func decoded(prefix string, data []byte, err error) string {
	if err != nil {
		return result(nil, err)
	}
	return fmt.Sprintf("ok:%s:%x", prefix, data)
}

func main() {
	sdk.GetConfig().SetBech32PrefixForAccount("cosmos", "cosmospub")
	codec := address.NewBech32Codec("cosmos")
	record := func(input string) {
		acc, err := sdk.AccAddressFromBech32(input)
		fmt.Printf("%x\t%s\t%s\t%s\t%s\n", input, decoded(bech32.DecodeAndConvert(input)), decoded(btc.DecodeToBase256(input)), result(acc, err), result(codec.StringToBytes(input)))
	}
	for _, s := range []string{"", " ", "\t\r\n", " \u2003 ", "aa", "12345678", "abcdefgh", "A12UEL5L", "cosmos1x", "c1qqqqqq", "cosmos1bqqqqqq", "cosmos1qqqqqq", "cosmos1qqqqqqq", "cosMos1qqqqqq", "cosmos\x7f1qqqqqq", "cosm\x00os1qqqqqq", "cosm\xffos1qqqqqq", "cosmöс1qqqqqq", "abcde1qqqqq", "ab1c1qqqqqq", "cO smos1qqqqqq", strings.Repeat("z", 1023), strings.Repeat("z", 1024)} {
		record(s)
	}
	for _, digits := range [][]byte{{1}, {0}, {0, 1}, {0, 0}, {0, 0, 0}, {31, 31, 31, 31}} {
		record(must(btc.Encode("cosmos", digits)))
	}
	for _, prefix := range []string{"cosmos", "cosmosvaloper", "celestia", "osmo", "osmo1test"} {
		for _, n := range []int{0, 1, 20, 32} {
			s := must(bech32.ConvertAndEncode(prefix, bytes.Repeat([]byte{0x4b}, n)))
			record(s)
			record(strings.ToUpper(s))
		}
	}
	for _, n := range []int{48, 49, 255, 256, 631, 632} {
		record(must(bech32.ConvertAndEncode("cosmos", bytes.Repeat([]byte{0xfe}, n))))
	}
	if len(os.Args) > 1 && os.Args[1] == "matrix" {
		for n := 0; n <= 635; n++ {
			data := make([]byte, n)
			for i := range data {
				data[i] = byte(i*19 + n)
			}
			s := must(bech32.ConvertAndEncode("cosmos", data))
			record(s)
			if n < 64 {
				record(strings.ToUpper(s))
			}
		}
		s := must(bech32.ConvertAndEncode("cosmos", bytes.Repeat([]byte{0x13}, 20)))
		for i := 0; i < len(s); i++ {
			for _, b := range []byte{0, 32, 33, 49, 65, 90, 97, 122, 126, 127, 255} {
				record(s[:i] + string([]byte{b}) + s[i+1:])
			}
		}
	}
}
