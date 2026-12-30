// Command bank records the calls and events made by the linked SDK keeper.
// Run it from a chain module as described in README.md.
package main

import (
	"bytes"
	"context"
	"fmt"
	"runtime/debug"
	"strings"

	"cosmossdk.io/core/address"
	"cosmossdk.io/log"
	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/codec"
	addrcodec "github.com/cosmos/cosmos-sdk/codec/address"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/runtime"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/bank/keeper"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

func addr(n byte) sdk.AccAddress { return bytes.Repeat([]byte{n}, 20) }
func coins(n int) sdk.Coins      { return sdk.NewCoins(sdk.NewInt64Coin("utest", int64(n))) }

type accounts struct {
	bank.AccountKeeper
	ctx      sdk.Context
	count    int
	trace    []string
	scenario string
	observe  func(string, sdk.AccAddress) bool
}

func (a *accounts) flush() {
	ev := a.ctx.EventManager().Events()
	for _, e := range ev[a.count:] {
		switch e.Type {
		case "coin_spent":
			a.trace = append(a.trace, "D")
		case "message":
			a.trace = append(a.trace, "M")
		case "coin_received":
			a.trace = append(a.trace, "C")
		case "transfer":
			for _, attr := range e.Attributes {
				if string(attr.Key) == "recipient" {
					s := string(attr.Value)
					b, err := a.AddressCodec().StringToBytes(s)
					if err != nil {
						panic(err)
					}
					pref := "T"
					if strings.ToUpper(s) == s {
						pref = "U"
					}
					a.trace = append(a.trace, fmt.Sprintf("%s%d", pref, b[0]))
				}
			}
		default:
			panic(e.Type)
		}
	}
	a.count = len(ev)
}
func (a *accounts) mark(sym string, b sdk.AccAddress) {
	if a.observe != nil {
		a.observe(sym, b)
		return
	}
	a.flush()
	a.trace = append(a.trace, fmt.Sprintf("%s%d", sym, b[0]))
}
func (a *accounts) AddressCodec() address.Codec                                 { return addrcodec.NewBech32Codec("cosmos") }
func (a *accounts) HasAccount(_ context.Context, b sdk.AccAddress) bool         { a.mark("A", b); return true }
func (a *accounts) GetAccount(_ context.Context, b sdk.AccAddress) sdk.AccountI { return nil }
func (a *accounts) TrackBeforeSend(_ context.Context, _, to sdk.AccAddress, _ sdk.Coins) {
	a.mark("H", to)
}
func (a *accounts) BlockBeforeSend(_ context.Context, _, to sdk.AccAddress, _ sdk.Coins) error {
	a.mark("B", to)
	if a.scenario == "block" {
		return fmt.Errorf("blocked")
	}
	return nil
}
func (a *accounts) restrict(_ context.Context, _, to sdk.AccAddress, _ sdk.Coins) (sdk.AccAddress, error) {
	a.mark("R", to)
	switch a.scenario {
	case "stop":
		if to[0] == 3 {
			return nil, fmt.Errorf("test stop")
		}
	case "redirect":
		return addr(10), nil
	}
	return to, nil
}

func sdkRevision() (string, string) {
	info, ok := debug.ReadBuildInfo()
	if !ok {
		panic("no module information")
	}
	for _, dep := range info.Deps {
		if dep.Path != "github.com/cosmos/cosmos-sdk" {
			continue
		}
		if dep.Replace != nil {
			dep = dep.Replace
		}
		if dep.Version == "" {
			panic("expected a tagged SDK")
		}
		return dep.Path, dep.Version
	}
	panic("missing SDK dependency")
}

func run(kind string, n int, to byte, scenario string) {
	key := store.NewKVStoreKey(bank.StoreKey)
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient"))
	acc := &accounts{ctx: ctx, scenario: scenario}
	sender := addr(5).String()
	k := keeper.NewBaseKeeper(codec.NewProtoCodec(codectypes.NewInterfaceRegistry()), runtime.NewKVStoreService(key), acc, map[string]bool{}, sender, log.NewNopLogger())
	k.AppendSendRestriction(acc.restrict)
	installHooks(&k, acc)
	state := bank.DefaultGenesisState()
	state.Balances = []bank.Balance{{Address: sender, Coins: coins(64)}}
	k.InitGenesis(ctx, state)
	acc.count = len(ctx.EventManager().Events())

	var err error
	if kind == "send" {
		// Preserve a zero entry to exercise keeper validation.
		amt := sdk.Coins{sdk.NewInt64Coin("utest", int64(n))}
		err = k.SendCoins(ctx, addr(5), addr(to), amt)
	} else {
		outputs := make([]bank.Output, n)
		for i := range outputs {
			s := addr(byte(i%4 + 1)).String()
			if scenario == "upper" {
				s = strings.ToUpper(s)
			}
			outputs[i] = bank.Output{Address: s, Coins: coins(1)}
		}
		err = k.InputOutputCoins(ctx, bank.Input{Address: sender, Coins: coins(n)}, outputs)
	}
	acc.flush()
	final := to
	if scenario == "redirect" {
		final = 10
	}
	balance := func(id byte) string { return k.GetBalance(ctx, addr(id), "utest").Amount.String() }
	fmt.Printf("%s\t%d\t%d\t%s\t%t\t%s\t%s\t[%s]\n", kind, n, to, scenario, err != nil, balance(5), balance(final), strings.Join(acc.trace, ","))
}

func main() {
	path, tag := sdkRevision()
	fmt.Printf("%s\t%s\n", path, tag)
	fmt.Println("operation\tamount\twatch\tscenario\tfailed\tsender\twatched\ttrace")
	for _, n := range []int{0, 1, 64, 65} {
		run("send", n, 3, "normal")
	}
	run("send", 17, 5, "normal")
	for _, scenario := range []string{"stop", "block", "redirect"} {
		run("send", 7, 3, scenario)
	}
	for _, scenario := range []string{"normal", "upper", "stop"} {
		run("multi", 5, 1, scenario)
	}
}
