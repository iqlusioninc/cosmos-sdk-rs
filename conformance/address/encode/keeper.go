package main

import "github.com/cosmos/cosmos-sdk/codec/address"

func checkCodec(prefix string, data []byte, account string) {
	result, err := address.NewBech32Codec(prefix).BytesToString(data)
	if err != nil {
		panic(err)
	}
	if result != account {
		panic("account and codec spellings differ")
	}
}
