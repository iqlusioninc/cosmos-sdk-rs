// Capture the address codec's prefix and length diagnostics.
package main

import (
	"bytes"
	"fmt"

	"github.com/cosmos/cosmos-sdk/codec/address"
	"github.com/cosmos/cosmos-sdk/types/bech32"
)

func main() {
	codec := address.NewBech32Codec("cosmos")
	for _, c := range []struct {
		prefix string
		size   int
	}{{"other", 20}, {"cosmos", 0}, {"cosmos", 256}} {
		text, err := bech32.ConvertAndEncode(c.prefix, bytes.Repeat([]byte{1}, c.size))
		if err != nil {
			panic(err)
		}
		_, err = codec.StringToBytes(text)
		if err == nil {
			panic("expected SDK codec error")
		}
		fmt.Printf("%s\t%d\t%v\n", c.prefix, c.size, err)
	}
}
