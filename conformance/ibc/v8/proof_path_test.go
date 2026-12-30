package events_test

import path "github.com/cosmos/ibc-go/v8/modules/core/23-commitment/types"

func proofPath(n int) path.MerklePath { return path.NewMerklePath(make([]string, n)...) }
