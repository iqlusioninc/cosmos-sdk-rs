// Compare the SDK's top-level TxBody field policy in strict and body mode.
package main

import (
	"fmt"
	"github.com/cosmos/cosmos-sdk/codec/unknownproto"
	"github.com/cosmos/cosmos-sdk/types/tx"
	"google.golang.org/protobuf/encoding/protowire"
)

func main() {
	tag := func(num protowire.Number, typ protowire.Type) []byte {
		return protowire.AppendTag(nil, num, typ)
	}
	varint := func(num protowire.Number) []byte {
		return protowire.AppendVarint(tag(num, protowire.VarintType), 1)
	}
	data := func(num protowire.Number, content []byte) []byte {
		return protowire.AppendBytes(tag(num, protowire.BytesType), content)
	}
	concat := func(parts ...[]byte) []byte {
		var b []byte
		for _, p := range parts {
			b = append(b, p...)
		}
		return b
	}
	memo := data(2, []byte("route"))
	height := varint(3)
	extra := data(1100, []byte{0xff, 0, 0x80})
	rows := [][]byte{
		memo, height, varint(4), data(5, nil), varint(6), varint(1023),
		varint(1024), varint(1025), extra, varint(2046), varint(2047), varint(2048),
		varint(3071), varint(3072), varint(4095), varint(4096),
		protowire.AppendFixed32(tag(1030, protowire.Fixed32Type), 0x11223344),
		protowire.AppendFixed64(tag(1030, protowire.Fixed64Type), 1),
		concat(extra, memo, height), concat(memo, extra, height), concat(memo, height, extra),
		concat(extra, height, extra), concat(extra, varint(7)), concat(varint(7), extra),
		concat(tag(1025, protowire.BytesType), []byte{3, 1}),
		concat(tag(1025, protowire.VarintType), []byte{0x80}),
	}
	for _, raw := range rows {
		for _, allow := range []bool{false, true} {
			has, err := unknownproto.RejectUnknownFields(raw, &tx.TxBody{}, allow, nil)
			fmt.Printf("%x\t%t\t%t\t%t\n", raw, allow, has, err == nil)
		}
	}
}
