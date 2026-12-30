package events_test

import path "github.com/cosmos/ibc-go/v10/modules/core/23-commitment/types/v2"

func proofPath(n int) path.MerklePath { return path.NewMerklePath(make([][]byte, n)...) }
