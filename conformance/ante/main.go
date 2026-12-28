// Compare the SDK's timeout and memo decorators with actual SDK contexts.
package main

import (
	"fmt"
	"math"
	"time"

	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/auth/ante"
)

type transaction struct {
	sdk.Tx
	height    uint64
	timestamp time.Time
	memo      string
}

func (tx transaction) GetTimeoutHeight() uint64       { return tx.height }
func (tx transaction) GetTimeoutTimeStamp() time.Time { return tx.timestamp }
func (tx transaction) GetMemo() string                { return tx.memo }

type keeper struct {
	ante.AccountKeeper
	reads int
	limit uint64
}

func next(ctx sdk.Context, _ sdk.Tx, _ bool) (sdk.Context, error) { return ctx, nil }

func main() {
	now := time.Unix(100, 5).UTC()
	dec := ante.NewTxTimeoutHeightDecorator()
	for _, mode := range []string{"deliver", "check", "initial"} {
		ctx := sdk.Context{}.WithBlockTime(now).WithIsCheckTx(mode != "deliver")
		if init, ok := any(ctx).(interface{ WithIsInitialBlock(bool) sdk.Context }); ok {
			ctx = init.WithIsInitialBlock(mode == "initial")
		}
		for _, h := range []int64{-1, 0, 10, math.MaxInt64} {
			ctx = ctx.WithBlockHeight(h)
			for _, limit := range []uint64{0, 1, 9, 10, 11, math.MaxInt64, math.MaxUint64} {
				_, err := dec.AnteHandle(ctx, transaction{height: limit}, false, next)
				fmt.Printf("height\t%s\t%d\t%d\t%t\n", mode, h, limit, err != nil)
			}
		}
		for _, t := range []time.Time{{}, time.Time{}.Add(1), time.Unix(-1, 0), time.Unix(0, 0), time.Unix(0, 123), time.Unix(1, 0), now.Add(-1), now, now.Add(1), now.Add(time.Second)} {
			_, err := dec.AnteHandle(ctx, transaction{timestamp: t}, false, next)
			fmt.Printf("timestamp\t%s\t%d\t%d\t%t\n", mode, t.Unix(), t.Nanosecond(), err != nil)
		}
	}
	for _, memo := range []string{"", "a", "ab", "é", "🌕", "\xff\x00"} {
		for _, limit := range []uint64{0, 1, 2, 4, math.MaxUint64} {
			k := &keeper{limit: limit}
			_, err := ante.NewValidateMemoDecorator(k).AnteHandle(sdk.Context{}, transaction{memo: memo}, false, next)
			fmt.Printf("memo\t%x\t%d\t%d\t%t\n", memo, limit, k.reads, err != nil)
		}
	}
}
