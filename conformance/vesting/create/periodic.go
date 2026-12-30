// Compare the ValidateBasic and message server split on the legacy
// host with the modern hosts' checks inside the message server.
package main

import (
	"bytes"
	"errors"
	"fmt"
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
	registry := codectypes.NewInterfaceRegistry()
	auth.RegisterInterfaces(registry)
	v.RegisterInterfaces(registry)
	accounts, ctx := setup(codec.NewProtoCodec(registry))
	to := sdk.AccAddress(bytes.Repeat([]byte{2}, 20))
	msg := &v.MsgCreatePeriodicVestingAccount{
		FromAddress: sdk.AccAddress(bytes.Repeat([]byte{1}, 20)).String(),
		ToAddress:   to.String(), StartTime: start, VestingPeriods: periods,
	}
	existing := strings.Contains(flags, "X")
	if existing {
		accounts.SetAccount(ctx, accounts.NewAccountWithAddress(ctx, to))
	}
	b := &observedBank{blocked: strings.Contains(flags, "B"), disabled: strings.Contains(flags, "D")}
	err := validatePeriodic(msg)
	if err == nil {
		_, err = vesting.NewMsgServerImpl(accounts, b).CreatePeriodicVestingAccount(sdk.WrapSDKContext(ctx), msg)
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
		stored := acc.(*v.PeriodicVestingAccount)
		outcome = fmt.Sprintf("%d/%s", stored.EndTime, stored.OriginalVesting.AmountOf("utest"))
	}
	fmt.Printf("%d\t%s\t%s\t%s\t%s\n", start, strings.Join(inputs, ","), flags, b.trace, outcome)
}

func main() {
	p := func(length, n int64) v.Period {
		return v.Period{Length: length, Amount: sdk.Coins{sdk.NewInt64Coin("utest", n)}}
	}
	for _, flags := range []string{"", "B", "X", "D", "BX", "XD", "BD", "BXD"} {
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
