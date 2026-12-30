package main

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"strings"

	storetypes "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	banktypes "github.com/cosmos/cosmos-sdk/x/bank/types"
)

var moduleAddr = sdk.AccAddress(bytes.Repeat([]byte{1}, 20))
var receiverAddr = sdk.AccAddress(bytes.Repeat([]byte{2}, 20))
var senderAddr = sdk.AccAddress(bytes.Repeat([]byte{3}, 20))

type caseSpec struct {
	name       string
	timeout    bool
	denom      string
	recipient  string
	blocked    string
	failMint   bool
	failSend   bool
	escrowSeed int64
}

func (spec caseSpec) parties() (sdk.AccAddress, sdk.AccAddress) {
	sender, receiver := senderAddr, receiverAddr
	if spec.recipient == "module" {
		if spec.timeout {
			sender = moduleAddr
		} else {
			receiver = moduleAddr
		}
	}
	return sender, receiver
}

type ledger struct {
	blocked  sdk.AccAddress
	failMint bool
	failSend bool
	calls    []string
	balances map[string]int64
}

func (l *ledger) GetModuleAddress(name string) sdk.AccAddress {
	if name != "transfer" {
		panic("unexpected module " + name)
	}
	return moduleAddr
}
func (l *ledger) GetModuleAccount(_ context.Context, _ string) sdk.ModuleAccountI { return nil }
func (l *ledger) BlockedAddr(addr sdk.AccAddress) bool {
	l.calls = append(l.calls, "BlockedAddr")
	return addr.Equals(l.blocked) && len(l.blocked) != 0
}
func (l *ledger) HasDenomMetaData(_ context.Context, _ string) bool {
	l.calls = append(l.calls, "HasDenomMetaData")
	return false
}
func (l *ledger) SetDenomMetaData(_ context.Context, _ banktypes.Metadata) {
	l.calls = append(l.calls, "SetDenomMetaData")
}
func (l *ledger) MintCoins(_ context.Context, name string, coins sdk.Coins) error {
	if name != "transfer" || len(coins) != 1 {
		panic("unexpected mint")
	}
	l.calls = append(l.calls, "MintCoins")
	if l.failMint {
		return errors.New("synthetic mint failure")
	}
	l.add(moduleAddr, coins[0].Denom, coins[0].Amount.Int64())
	return nil
}
func (l *ledger) SendCoinsFromModuleToAccount(_ context.Context, name string, to sdk.AccAddress, coins sdk.Coins) error {
	if name != "transfer" {
		panic("unexpected sender module")
	}
	l.calls = append(l.calls, "SendCoinsFromModuleToAccount")
	if len(coins) != 1 {
		panic("unexpected module send")
	}
	return l.move(moduleAddr, to, coins[0])
}
func (l *ledger) SendCoins(_ context.Context, from, to sdk.AccAddress, coins sdk.Coins) error {
	l.calls = append(l.calls, "SendCoins")
	if len(coins) != 1 {
		panic("unexpected send")
	}
	return l.move(from, to, coins[0])
}
func (l *ledger) SendCoinsFromAccountToModule(ctx context.Context, from sdk.AccAddress, name string, coins sdk.Coins) error {
	return l.SendCoins(ctx, from, l.GetModuleAddress(name), coins)
}
func (l *ledger) BurnCoins(_ context.Context, _ string, _ sdk.Coins) error {
	panic("unexpected burn")
}
func (l *ledger) IsSendEnabledCoin(_ context.Context, _ sdk.Coin) bool      { return true }
func (l *ledger) IsSendEnabledCoins(_ context.Context, _ ...sdk.Coin) error { return nil }
func (l *ledger) GetBalance(_ context.Context, addr sdk.AccAddress, denom string) sdk.Coin {
	return sdk.NewInt64Coin(denom, l.balance(addr, denom))
}
func (l *ledger) SpendableCoin(_ context.Context, addr sdk.AccAddress, denom string) sdk.Coin {
	return sdk.NewInt64Coin(denom, l.balance(addr, denom))
}
func (l *ledger) GetAllBalances(_ context.Context, _ sdk.AccAddress) sdk.Coins { return nil }
func (l *ledger) balance(addr sdk.AccAddress, denom string) int64 {
	return l.balances[balanceKey(addr, denom)]
}
func (l *ledger) add(addr sdk.AccAddress, denom string, amount int64) {
	l.balances[balanceKey(addr, denom)] += amount
}
func (l *ledger) move(from, to sdk.AccAddress, coin sdk.Coin) error {
	if l.failSend {
		return errors.New("synthetic send failure")
	}
	key := balanceKey(from, coin.Denom)
	if l.balances[key] < coin.Amount.Int64() {
		return errors.New("insufficient escrow balance")
	}
	if from.Equals(to) {
		return nil
	}
	l.balances[key] -= coin.Amount.Int64()
	l.add(to, coin.Denom, coin.Amount.Int64())
	return nil
}
func balanceKey(addr sdk.AccAddress, denom string) string { return fmt.Sprintf("%x/%s", addr, denom) }

type row struct {
	Name            string
	Method          string
	WireDenom       string
	Recipient       string
	Blocked         uint8
	InjectedFailure string
	InitialEscrow   int64
	Denom           string
	Calls           string
	Outcome         string
	EscrowBank      int64
	EscrowTotal     int64
}

func main() {
	recordDebits()
	cases := []caseSpec{
		{name: "recv-blocked-mint", denom: "uatom", blocked: "receiver"},
		{name: "recv-module-release", denom: "transfer/channel-2/uatom", recipient: "module", blocked: "module", escrowSeed: 11},
		{name: "recv-release-send-failure", denom: "transfer/channel-2/uatom", failSend: true, escrowSeed: 11},
		{name: "timeout-refund-blocked-mint", timeout: true, denom: "transfer/channel-2/uatom", blocked: "sender"},
		{name: "timeout-refund-to-module", timeout: true, denom: "transfer/channel-2/uatom", recipient: "module", blocked: "module"},
		{name: "recv-mint-raw", denom: "uatom"},
		{name: "recv-release-voucher", denom: "transfer/channel-2/uatom", escrowSeed: 11},
		{name: "recv-blocked-recipient", denom: "transfer/channel-2/uatom", blocked: "receiver", escrowSeed: 11},
		{name: "recv-to-blocked-transfer-module", denom: "uatom", recipient: "module", blocked: "module"},
		{name: "recv-mint-failure", denom: "uatom", failMint: true},
		{name: "recv-send-failure", denom: "uatom", failSend: true},
		{name: "timeout-refund-mint-voucher", timeout: true, denom: "transfer/channel-2/uatom"},
		{name: "timeout-refund-release-native", timeout: true, denom: "uatom", escrowSeed: 11},
		{name: "timeout-refund-blocked-sender", timeout: true, denom: "uatom", blocked: "sender", escrowSeed: 11},
		{name: "timeout-refund-mint-failure", timeout: true, denom: "transfer/channel-2/uatom", failMint: true},
		{name: "timeout-refund-send-panic", timeout: true, denom: "transfer/channel-2/uatom", failSend: true},
		{name: "timeout-release-insufficient", timeout: true, denom: "uatom", escrowSeed: 3},
		{name: "timeout-release-send-failure", timeout: true, denom: "uatom", escrowSeed: 11, failSend: true},
	}
	fmt.Println("name\tmethod\twire_denom\trecipient\tblocked\tinjected_failure\tinitial_escrow\tdenom\tcalls\toutcome\tescrow_bank\tescrow_total")
	for _, spec := range cases {
		r := run(spec)
		fmt.Printf("%s\t%s\t%s\t%s\t%d\t%s\t%d\t%s\t%s\t%s\t%d\t%d\n", r.Name, r.Method, r.WireDenom, r.Recipient, r.Blocked, r.InjectedFailure, r.InitialEscrow, r.Denom, r.Calls, r.Outcome, r.EscrowBank, r.EscrowTotal)
	}
}

func run(spec caseSpec) (out row) {
	out.Name = spec.name
	out.WireDenom = spec.denom
	out.InitialEscrow = spec.escrowSeed
	if spec.timeout {
		out.Method = "timeout"
		out.Recipient = "sender"
	} else {
		out.Method = "receive"
		out.Recipient = "user"
	}
	if spec.recipient == "module" {
		out.Recipient = "module"
	}
	if spec.blocked != "" {
		out.Blocked = 1
	}
	out.InjectedFailure = "none"
	if spec.failMint {
		out.InjectedFailure = "mint"
	} else if spec.failSend {
		out.InjectedFailure = "send"
	}
	l := &ledger{failMint: spec.failMint, failSend: spec.failSend, balances: map[string]int64{}}
	if spec.blocked == "receiver" {
		l.blocked = receiverAddr
	} else if spec.blocked == "sender" {
		l.blocked = senderAddr
	} else if spec.blocked == "module" {
		l.blocked = moduleAddr
	}
	if spec.blocked != "" {
		sender, intended := spec.parties()
		if spec.timeout {
			intended = sender
		}
		if !intended.Equals(l.blocked) {
			panic("blocked target does not match intended recipient")
		}
	}
	defer func() {
		if recovered := recover(); recovered != nil {
			message := fmt.Sprint(recovered)
			expected := spec.name == "timeout-refund-send-panic" && strings.Contains(message, "unable to send coins from module to account despite previously minting coins to module account")
			if !expected {
				panic(recovered)
			}
			out.Outcome = "refund panic"
		}
		out.Calls = strings.Join(l.calls, ",")
	}()
	key := storetypes.NewKVStoreKey("transfer")
	ctx := testutil.DefaultContext(key, storetypes.NewTransientStoreKey("transient"))
	if err := execute(ctx, key, l, spec, &out); err != nil {
		switch {
		case spec.blocked != "" && strings.Contains(err.Error(), "is not allowed to receive funds"):
			out.Outcome = "blocked"
		case spec.failMint && strings.Contains(err.Error(), "synthetic mint failure"):
			out.Outcome = "mint failure"
		case spec.failSend && strings.Contains(err.Error(), "synthetic send failure"),
			spec.escrowSeed < 7 && strings.Contains(err.Error(), "insufficient escrow balance"):
			out.Outcome = "send failure"
		default:
			panic(err)
		}
	} else {
		out.Outcome = "ok"
	}
	return out
}
