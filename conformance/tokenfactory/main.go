// Exercise each Go message server with a real authority store and a
// recording bank. Each call has a fresh SDK context, including failed calls.
package main

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"os"
	"strings"

	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
	"github.com/cosmos/tokenfactory/x/tokenfactory/keeper"
	"github.com/cosmos/tokenfactory/x/tokenfactory/types"
)

type trace struct {
	types.AccountKeeper
	types.BankKeeper
	calls                 []string
	scenario              string
	sender, other, module sdk.AccAddress
	blockedTarget         sdk.AccAddress
	missingModule         string
	moduleAccounts        map[string]sdk.ModuleAccountI
	force                 bool
}

var stopped = errors.New("bank stop")

func (t *trace) mark(name string) error {
	t.calls = append(t.calls, name)
	if t.scenario == name+"-error" {
		return stopped
	}
	return nil
}

func (t *trace) role(addr sdk.AccAddress) string {
	switch {
	case addr.Equals(t.sender):
		return "sender"
	case addr.Equals(t.other):
		return "other"
	case addr.Equals(t.module):
		return "module"
	}
	for name, account := range t.moduleAccounts {
		if account.GetAddress().Equals(addr) {
			return "module-" + name
		}
	}
	panic("unexpected account")
}

func (t *trace) GetDenomMetaData(context.Context, string) (bank.Metadata, bool) {
	_ = t.mark("metadata")
	return bank.Metadata{}, t.scenario != "missing"
}

func (t *trace) GetAccount(_ context.Context, addr sdk.AccAddress) sdk.AccountI {
	if string(addr) == "invalid" {
		_ = t.mark("text-invalid")
		return nil
	}
	decoded, err := sdk.AccAddressFromBech32(string(addr))
	if err != nil {
		panic(err)
	}
	_ = t.mark("text-" + t.role(decoded))
	if t.scenario == "module-query" {
		return auth.NewEmptyModuleAccount("fixture")
	}
	return nil
}

func (t *trace) BlockedAddr(addr sdk.AccAddress) bool {
	_ = t.mark("blocked-" + t.role(addr))
	return addr.Equals(t.module) || addr.Equals(t.blockedTarget)
}

func (t *trace) GetModuleAccount(_ context.Context, name string) sdk.ModuleAccountI {
	t.calls = append(t.calls, "module-"+name)
	if name == t.missingModule {
		return nil
	}
	return t.moduleAccounts[name]
}

func (t *trace) SendCoins(_ context.Context, from, to sdk.AccAddress, _ sdk.Coins) error {
	t.calls = append(t.calls, "send-"+t.role(from)+"-to-"+t.role(to))
	if t.scenario == "send-error" {
		return stopped
	}
	return nil
}

func (t *trace) MintCoins(context.Context, string, sdk.Coins) error { return t.mark("mint") }
func (t *trace) BurnCoins(context.Context, string, sdk.Coins) error { return t.mark("burn") }

func (t *trace) SendCoinsFromModuleToAccount(_ context.Context, _ string, recipient sdk.AccAddress, _ sdk.Coins) error {
	return t.mark("credit-" + t.role(recipient))
}
func (t *trace) SendCoinsFromAccountToModule(_ context.Context, owner sdk.AccAddress, _ string, _ sdk.Coins) error {
	return t.mark("debit-" + t.role(owner))
}

func addressError(err error) bool {
	_, want := sdk.AccAddressFromBech32("invalid")
	return want != nil && err.Error() == want.Error()
}

func run(op, scenario string, enabled bool) {
	key := store.NewKVStoreKey(types.StoreKey)
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient"))
	t := &trace{scenario: scenario, sender: bytes.Repeat([]byte{1}, 20), other: bytes.Repeat([]byte{2}, 20), module: auth.NewModuleAddress("fixture")}
	k := newKeeper(key, t, enabled)
	denom := "factory/" + t.other.String() + "/unit"
	if scenario == "denom" {
		denom = "notfactory"
	}
	admin := t.sender.String()
	if scenario == "unauthorized" || scenario == "missing" {
		admin = t.other.String()
	}
	authority := types.DenomAuthorityMetadata{Admin: admin}
	raw, err := authority.Marshal()
	if err != nil {
		panic(err)
	}
	k.GetDenomPrefixStore(ctx, denom).Set([]byte(types.DenomAuthorityMetadataKey), raw)
	server := keeper.NewMsgServerImpl(k)
	coin := sdk.NewInt64Coin(denom, 7)
	address := ""
	switch scenario {
	case "same":
		address = t.sender.String()
	case "named", "unauthorized", "module-query":
		address = t.other.String()
	case "module":
		address = t.module.String()
	case "invalid":
		address = "invalid"
	}
	if op == "mint" {
		_, err = server.Mint(ctx, &types.MsgMint{Sender: t.sender.String(), Amount: coin, MintToAddress: address})
	} else {
		_, err = server.Burn(ctx, &types.MsgBurn{Sender: t.sender.String(), Amount: coin, BurnFromAddress: address})
	}
	outcome := "ok"
	switch {
	case err == nil:
	case errors.Is(err, types.ErrDenomDoesNotExist):
		outcome = "missing"
	case errors.Is(err, types.ErrUnauthorized):
		outcome = "unauthorized"
	case errors.Is(err, stopped):
		outcome = "bank"
	case errors.Is(err, types.ErrInvalidDenom):
		outcome = "denom"
	default:
		outcome = classify(err, scenario)
	}
	if len(t.calls) == 0 {
		t.calls = append(t.calls, "-")
	}
	fmt.Printf("%s\t%s\t%t\t%s\t%s\n", op, scenario, enabled, outcome, strings.Join(t.calls, ","))
}

func main() {
	if len(os.Args) > 1 && os.Args[1] == "force" {
		forceCases()
		return
	}
	if len(os.Args) > 1 && os.Args[1] == "force-validate" {
		validateForceCases()
		return
	}
	if len(os.Args) > 1 && os.Args[1] == "authority" {
		authorities()
		return
	}
	if len(os.Args) > 1 && os.Args[1] == "create" {
		registrations()
		return
	}
	for _, op := range []string{"mint", "burn"} {
		cases := []string{"default", "named", "same", "module", "unauthorized", "denom", "invalid"}
		if op == "mint" {
			cases = append(cases, "missing", "mint-error", "credit-sender-error")
		} else {
			cases = append(cases, "module-query", "debit-sender-error", "burn-error")
		}
		for _, scenario := range cases {
			run(op, scenario, false)
		}
	}
	for _, scenario := range []string{"named", "same", "module", "invalid"} {
		run("burn", scenario, true)
	}
}
