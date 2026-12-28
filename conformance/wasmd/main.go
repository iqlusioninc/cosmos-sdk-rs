// Generate key vectors using the wasmd version pinned by the host chain.
package main

import (
	"encoding/hex"
	"fmt"
	"strings"

	wasm "github.com/CosmWasm/wasmd/x/wasm/types"
)

func main() {
	for _, id := range []uint64{0, 1, 0x0123456789abcdef, ^uint64(0)} {
		for _, addrLen := range []int{20, 32} {
			contract := make([]byte, addrLen)
			creator := make([]byte, 52-addrLen)
			for j := range contract {
				contract[j] = byte(j*17 + 9)
			}
			for j := range creator {
				creator[j] = byte(j * 13)
			}
			position := &wasm.AbsoluteTxPosition{BlockHeight: id, TxIndex: ^id}
			entry := wasm.ContractCodeHistoryEntry{CodeID: id, Updated: position}
			row := []string{fmt.Sprint(id)}
			for _, field := range [][]byte{contract, creator, wasm.GetCodeKey(id), wasm.GetContractAddressKey(contract),
				wasm.GetContractStorePrefix(contract), wasm.GetPinnedCodeIndexPrefix(id), wasm.TXCounterPrefix,
				wasm.GetContractCodeHistoryElementPrefix(contract), wasm.GetContractCodeHistoryElementKey(contract, id),
				position.Bytes(), wasm.GetContractByCodeIDSecondaryIndexPrefix(id),
				wasm.GetContractByCreatedSecondaryIndexKey(contract, entry),
				wasm.GetContractsByCreatorPrefix(creator), wasm.GetContractByCreatorSecondaryIndexKey(creator, position.Bytes(), contract),
			} {
				row = append(row, hex.EncodeToString(field))
			}
			fmt.Println(strings.Join(row, "\t"))
		}
	}
}
