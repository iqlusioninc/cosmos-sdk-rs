// Capture the SDK's printable error for default account verification.
package main

import (
	"bytes"
	"fmt"

	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/types/bech32"
)

func main() {
	for _, size := range []int{0, 256} {
		text, err := bech32.ConvertAndEncode("cosmos", bytes.Repeat([]byte{1}, size))
		if err != nil {
			panic(err)
		}
		_, err = sdk.AccAddressFromBech32(text)
		if err == nil {
			panic("expected SDK address error")
		}
		fmt.Printf("%d\t%v\n", size, err)
	}
}
