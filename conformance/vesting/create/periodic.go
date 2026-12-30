// Compare the ValidateBasic and message server split on the legacy
// host with the modern hosts' checks inside the message server.
package main

import (
	"bytes"
	"errors"
	"fmt"
	"os"
	"reflect"
	"strings"

	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
	"github.com/cosmos/cosmos-sdk/x/auth/vesting"
	v "github.com/cosmos/cosmos-sdk/x/auth/vesting/types"
)

type observedBank struct {
	v.BankKeeper
	blocked, disabled bool
	trace             string
}

func (b *observedBank) BlockedAddr(sdk.AccAddress) bool {
	b.trace += "B"
	return b.blocked
}
func (b *observedBank) IsSendEnabledCoins(bankContext, ...sdk.Coin) error {
	b.trace += "E"
	if b.disabled {
		return errors.New("disabled")
	}
	return nil
}
func (b *observedBank) SendCoins(bankContext, sdk.AccAddress, sdk.AccAddress, sdk.Coins) error {
	b.trace += "S"
	return nil
}

func periodic(start int64, periods []v.Period, flags string) {
	check("periodic", start, periods, flags)
}

func check(kind string, start int64, periods []v.Period, flags string) {
	registry := codectypes.NewInterfaceRegistry()
	auth.RegisterInterfaces(registry)
	v.RegisterInterfaces(registry)
	accounts, ctx := setup(codec.NewProtoCodec(registry))
	to := sdk.AccAddress(bytes.Repeat([]byte{2}, 20))
	from := sdk.AccAddress(bytes.Repeat([]byte{1}, 20)).String()
	existing := strings.Contains(flags, "X")
	if existing {
		accounts.SetAccount(ctx, accounts.NewAccountWithAddress(ctx, to))
	}
	b := &observedBank{blocked: strings.Contains(flags, "B"), disabled: strings.Contains(flags, "D")}
	server := vesting.NewMsgServerImpl(accounts, b)
	call := sdk.WrapSDKContext(ctx)
	var err error
	amount := sdk.NewCoins(sdk.NewInt64Coin("utest", 3))
	switch kind {
	case "periodic":
		msg := &v.MsgCreatePeriodicVestingAccount{FromAddress: from, ToAddress: to.String(), StartTime: start, VestingPeriods: periods}
		if err = validatePeriodic(msg); err == nil {
			_, err = server.CreatePeriodicVestingAccount(call, msg)
		}
	case "permanent":
		_, err = server.CreatePermanentLockedAccount(call, &v.MsgCreatePermanentLockedAccount{FromAddress: from, ToAddress: to.String(), Amount: amount})
	case "timed":
		msg := &v.MsgCreateVestingAccount{FromAddress: from, ToAddress: to.String(), EndTime: 15, Amount: amount}
		if field := reflect.ValueOf(msg).Elem().FieldByName("StartTime"); field.IsValid() {
			field.SetInt(10)
		}
		_, err = server.CreateVestingAccount(call, msg)
	default:
		panic("unexpected grant")
	}
	var inputs []string
	for _, p := range periods {
		inputs = append(inputs, fmt.Sprintf("%d/%s", p.Length, p.Amount[0].Amount.String()))
	}
	acc := accounts.GetAccount(ctx, to)
	var outcome string
	if err != nil {
		if (acc != nil) != existing {
			panic("unexpected account change on error")
		}
		outcome = strings.ReplaceAll(strings.SplitN(err.Error(), ":", 2)[0], to.String(), "recipient")
	} else {
		var stored *v.BaseVestingAccount
		switch account := acc.(type) {
		case *v.PeriodicVestingAccount:
			stored = account.BaseVestingAccount
		case *v.PermanentLockedAccount:
			stored = account.BaseVestingAccount
		case *v.ContinuousVestingAccount:
			stored = account.BaseVestingAccount
		default:
			panic("unexpected stored account")
		}
		outcome = fmt.Sprintf("%d/%s", stored.EndTime, stored.OriginalVesting.AmountOf("utest"))
	}
	if len(os.Args) == 2 {
		fmt.Printf("%s\t%s\t%s\t%s\n", kind, flags, b.trace, outcome)
		return
	}
	fmt.Printf("%d\t%s\t%s\t%s\t%s\n", start, strings.Join(inputs, ","), flags, b.trace, outcome)
}

func main() {
	p := func(length, n int64) v.Period {
		return v.Period{Length: length, Amount: sdk.Coins{sdk.NewInt64Coin("utest", n)}}
	}
	flagsList := []string{"", "B", "X", "D", "BX", "XD", "BD", "BXD"}
	if len(os.Args) == 2 {
		if os.Args[1] != "checks" {
			panic("unexpected mode")
		}
		for _, kind := range []string{"timed", "permanent", "periodic"} {
			for _, flags := range flagsList {
				check(kind, 10, []v.Period{p(5, 3)}, flags)
			}
		}
		return
	}
	for _, flags := range flagsList {
		periodic(10, []v.Period{p(2, 3), p(4, 5)}, flags)
		periodic(10, nil, flags)
		periodic(1<<63-1, []v.Period{p(1, 1)}, flags)
		periodic(10, []v.Period{p(3, 2), p(-1, 0)}, flags)
	}
	periodic(-1, []v.Period{p(1, 1)}, "")
	periodic(0, []v.Period{p(0, 0)}, "B")
	periodic(10, []v.Period{p(1, 0)}, "X")
	periodic(10, []v.Period{p(0, 1)}, "D")
	periodic(10, []v.Period{p(1, 1), p(-2, 2)}, "")
	periodic(1, []v.Period{p(1<<63-1, 3), p(1<<63-1, 1), p(4, 2)}, "")
}
