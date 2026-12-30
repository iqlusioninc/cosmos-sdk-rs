package main

import (
	"context"
	"errors"
	"fmt"
	"os"
	"strings"

	storetypes "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
)

// Record only the send-side policy and bank calls. The transfer keeper
// owns trace resolution and the running total in a fresh SDK context.
type outgoing struct {
	*ledger
	fault  string
	escrow sdk.AccAddress
	denom  string
	total  int64
}

func (o *outgoing) BlockedAddr(addr sdk.AccAddress) bool {
	if !senderAddr.Equals(addr) {
		panic("unexpected sender")
	}
	o.calls = append(o.calls, "blocked")
	return o.fault == "blocked" || o.fault == "both"
}

func (o *outgoing) enabled(coin sdk.Coin) bool {
	if coin.Denom != o.denom {
		panic("incorrect bank denomination")
	}
	o.calls = append(o.calls, "enabled")
	return o.fault != "disabled" && o.fault != "both"
}

func (o *outgoing) IsSendEnabledCoin(_ context.Context, coin sdk.Coin) bool {
	return o.enabled(coin)
}

func (o *outgoing) IsSendEnabledCoins(_ context.Context, coins ...sdk.Coin) error {
	if !o.enabled(coins[0]) {
		return errors.New("disabled")
	}
	return nil
}

func (o *outgoing) pay(from, to sdk.AccAddress, coins sdk.Coins) error {
	if !senderAddr.Equals(from) || len(coins) != 1 || coins[0].Denom != o.denom {
		panic("unexpected payment")
	}
	return o.move(from, to, coins[0])
}

func (o *outgoing) SendCoins(_ context.Context, from, to sdk.AccAddress, coins sdk.Coins) error {
	if !o.escrow.Equals(to) {
		panic("unexpected escrow")
	}
	o.calls = append(o.calls, "escrow")
	return o.pay(from, to, coins)
}

func (o *outgoing) SendCoinsFromAccountToModule(_ context.Context, from sdk.AccAddress, name string, coins sdk.Coins) error {
	o.calls = append(o.calls, "module")
	return o.pay(from, o.GetModuleAddress(name), coins)
}

func (o *outgoing) BurnCoins(_ context.Context, name string, coins sdk.Coins) error {
	o.calls = append(o.calls, "burn")
	module := o.GetModuleAddress(name)
	if o.fault == "burn" {
		return errors.New("burn failed")
	}
	if len(coins) != 1 || coins[0].Denom != o.denom || o.balance(module, o.denom) != coins[0].Amount.Int64() {
		panic("unfunded burn")
	}
	o.add(module, o.denom, -coins[0].Amount.Int64())
	return nil
}

func (o *outgoing) start(denom string, escrow sdk.AccAddress) {
	o.denom, o.escrow = denom, escrow
	o.add(senderAddr, denom, 13)
}

func (o *outgoing) run(path string) (result string) {
	defer func() {
		if caught := recover(); caught != nil {
			if fmt.Sprint(caught) != "cannot burn coins after a successful send to a module account: burn failed" {
				panic(caught)
			}
			result = "panic"
		}
	}()
	key := storetypes.NewKVStoreKey("transfer")
	ctx := testutil.DefaultContext(key, storetypes.NewTransientStoreKey("transient"))
	if err := o.send(ctx, key, path); err != nil {
		if o.fault == "none" || o.fault == "burn" {
			panic(err)
		}
		return "error"
	}
	return "ok"
}

func recordDebits() {
	var rows strings.Builder
	for _, path := range []string{"uatom", "transfer/channel-2/uatom", "transfer/channel-4/uatom"} {
		for _, fault := range []string{"none", "disabled", "blocked", "both", "send", "burn"} {
			if fault == "burn" && path != "transfer/channel-2/uatom" {
				continue
			}
			o := outgoing{ledger: &ledger{failSend: fault == "send", balances: map[string]int64{}}, fault: fault}
			result := o.run(path)
			fmt.Fprintf(&rows, "%s\t%s\t%s\t%s\t%d\t%d\t%d\t%d\n", path, fault, result, strings.Join(o.calls, ","), o.balance(senderAddr, o.denom), o.balance(moduleAddr, o.denom), o.balance(o.escrow, o.denom), o.total)
		}
	}
	if err := os.WriteFile("debits.tsv", []byte(rows.String()), 0644); err != nil {
		panic(err)
	}
}
