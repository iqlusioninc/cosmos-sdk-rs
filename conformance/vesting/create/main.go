// Exercise the real vesting message server with a fresh auth store.
// Only bank transfers are stubbed. Read the resulting account back
// through the account keeper to capture its persisted schedule.
package main

import (
	"bytes"
	"fmt"
	"reflect"
	"strings"
	"time"

	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
	"github.com/cosmos/cosmos-sdk/x/auth/vesting"
	v "github.com/cosmos/cosmos-sdk/x/auth/vesting/types"
)

type bank struct {
	v.BankKeeper
	sends int
}

func (*bank) BlockedAddr(sdk.AccAddress) bool                   { return false }
func (*bank) IsSendEnabledCoins(bankContext, ...sdk.Coin) error { return nil }
func (b *bank) SendCoins(bankContext, sdk.AccAddress, sdk.AccAddress, sdk.Coins) error {
	b.sends++
	return nil
}

func creation(start, end, now int64, delayed bool) string {
	registry := codectypes.NewInterfaceRegistry()
	auth.RegisterInterfaces(registry)
	v.RegisterInterfaces(registry)
	accounts, ctx := setup(codec.NewProtoCodec(registry))
	ctx = ctx.WithBlockTime(time.Unix(now, 0))
	to := sdk.AccAddress(bytes.Repeat([]byte{2}, 20))
	msg := &v.MsgCreateVestingAccount{
		FromAddress: sdk.AccAddress(bytes.Repeat([]byte{1}, 20)).String(),
		ToAddress:   to.String(), Amount: sdk.NewCoins(sdk.NewInt64Coin("utest", 10)),
		EndTime: end, Delayed: delayed,
	}
	// Only the Celestia SDK fork carries a start on this message.
	if field := reflect.ValueOf(msg).Elem().FieldByName("StartTime"); field.IsValid() {
		field.SetInt(start)
	}
	b := &bank{}
	server := vesting.NewMsgServerImpl(accounts, b)
	_, err := server.CreateVestingAccount(sdk.WrapSDKContext(ctx), msg)
	stored := accounts.GetAccount(ctx, to)
	if err != nil {
		if stored != nil || b.sends != 0 {
			panic("unexpected account or transfer on error")
		}
		return strings.SplitN(err.Error(), ":", 2)[0]
	}
	if b.sends != 1 {
		panic("expected one bank transfer")
	}
	switch a := stored.(type) {
	case *v.DelayedVestingAccount:
		return fmt.Sprintf("delayed %d", a.EndTime)
	case *v.ContinuousVestingAccount:
		return fmt.Sprintf("continuous %d %d", a.StartTime, a.EndTime)
	default:
		panic(fmt.Sprintf("unexpected account %T", stored))
	}
}

func main() {
	for _, window := range [][3]int64{
		{-1, -1, 10}, {-1, 1, 10}, {0, 0, 10}, {0, 9, 10}, {0, 10, 10}, {0, 11, 10},
		{1, 0, 10}, {1, 1, 10}, {2, 1, 10}, {2, 3, 10}, {10, 11, 10}, {11, 12, 10},
		{1, 2, -4}, {0, 1, 0}, {1<<63 - 2, 1<<63 - 1, 4},
	} {
		for _, delayed := range []bool{false, true} {
			start, end, now := window[0], window[1], window[2]
			fmt.Printf("%d\t%d\t%d\t%t\t%s\n", start, end, now, delayed, creation(start, end, now, delayed))
		}
	}
}
