package main

import tx "github.com/cosmos/cosmos-sdk/types/tx"

func signers(t *tx.Tx) [][]byte {
	var result [][]byte
	for _, s := range t.GetSigners() {
		result = append(result, s)
	}
	return result
}
