package main

import (
	"bytes"
	"errors"
	"fmt"
	"strings"

	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
	"github.com/cosmos/tokenfactory/x/tokenfactory/keeper"
	"github.com/cosmos/tokenfactory/x/tokenfactory/types"
)

type forceProvider struct {
	name    string
	enabled bool
}

func forcePermissions() map[string][]string {
	return map[string][]string{
		"auction":      nil,
		"fixture":      nil,
		"tokenfactory": {auth.Minter, auth.Burner},
	}
}

type forceScenario struct{ name string }

type recordingMultiStore struct {
	store.MultiStore
	trace *trace
}

func (m recordingMultiStore) GetKVStore(key store.StoreKey) store.KVStore {
	return recordingKVStore{KVStore: m.MultiStore.GetKVStore(key), trace: m.trace}
}

type recordingKVStore struct {
	store.KVStore
	trace *trace
}

func (s recordingKVStore) Get(key []byte) []byte {
	s.trace.calls = append(s.trace.calls, "authority")
	return s.KVStore.Get(key)
}

func forceCases() {
	cases := []forceScenario{
		{name: "success"},
		{name: "unauthorized-before-invalid-source"},
		{name: "missing-record-empty-admin"},
		{name: "bad-denom-before-invalid-source"},
		{name: "bad-source"},
		{name: "bad-destination"},
		{name: "missing-module"},
		{name: "module-source-auction"},
		{name: "module-destination-tokenfactory"},
		{name: "blocked-recipient"},
		{name: "send-error"},
	}
	fmt.Println("provider\tcapability\tcase\toutcome\tcalls\tevents")
	for _, provider := range forceProviders() {
		for _, scenario := range cases {
			fmt.Println(runForce(provider, scenario))
		}
	}
}

func runForce(provider forceProvider, scenario forceScenario) string {
	key := store.NewKVStoreKey(types.StoreKey)
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient"))
	trace := &trace{
		scenario:       scenario.name,
		sender:         bytes.Repeat([]byte{1}, 20),
		other:          bytes.Repeat([]byte{2}, 20),
		module:         auth.NewModuleAddress("fixture"),
		moduleAccounts: map[string]sdk.ModuleAccountI{},
		force:          true,
	}
	for _, name := range []string{"auction", "fixture", "tokenfactory"} {
		trace.moduleAccounts[name] = auth.NewEmptyModuleAccount(name)
	}
	denom := "factory/" + trace.sender.String() + "/unit"
	from, to, admin := trace.sender.String(), trace.other.String(), trace.sender.String()
	switch scenario.name {
	case "unauthorized-before-invalid-source":
		admin, from = trace.other.String(), "invalid"
	case "bad-denom-before-invalid-source":
		denom, from = "notfactory", "invalid"
	case "bad-source":
		from = "invalid"
	case "bad-destination":
		to = "invalid"
	case "missing-module":
		trace.missingModule = "fixture"
	case "module-source-auction":
		from = trace.moduleAccounts["auction"].GetAddress().String()
	case "module-destination-tokenfactory":
		to = trace.moduleAccounts["tokenfactory"].GetAddress().String()
		trace.blockedTarget = trace.moduleAccounts["tokenfactory"].GetAddress()
	case "blocked-recipient":
		trace.blockedTarget = trace.other
	}

	k := newKeeper(key, trace, provider.enabled)
	if scenario.name != "missing-record-empty-admin" {
		authority := types.DenomAuthorityMetadata{Admin: admin}
		value, err := authority.Marshal()
		if err != nil {
			panic(err)
		}
		k.GetDenomPrefixStore(ctx, denom).Set([]byte(types.DenomAuthorityMetadataKey), value)
	}
	ctx = ctx.WithMultiStore(recordingMultiStore{MultiStore: ctx.MultiStore(), trace: trace})
	msg := types.NewMsgForceTransfer(trace.sender.String(), sdk.NewInt64Coin(denom, 7), from, to)
	_, err := keeper.NewMsgServerImpl(k).ForceTransfer(ctx, msg)
	outcome := forceOutcome(err)
	events := forceEvents(ctx)
	calls := strings.Join(trace.calls, ",")
	if calls == "" {
		calls = "-"
	}
	capability := "disabled"
	if provider.enabled {
		capability = "enabled"
	} else if provider.name == "osmosis-v33" {
		capability = "none"
	}
	return fmt.Sprintf("%s\t%s\t%s\t%s\t%s\t%s", provider.name, capability, scenario.name, outcome, calls, events)
}

func forceOutcome(err error) string {
	if err == nil {
		return "ok"
	}
	switch {
	case disabledForce(err):
		return "capability"
	case errors.Is(err, types.ErrUnauthorized):
		return "unauthorized"
	case errors.Is(err, types.ErrInvalidDenom):
		return "denom"
	case errors.Is(err, stopped):
		return "bank-error"
	case strings.Contains(err.Error(), "blocked address"):
		return "blocked"
	case strings.Contains(err.Error(), "send from module acc not available"), strings.Contains(err.Error(), "send to module acc not available"):
		return "module"
	case strings.Contains(err.Error(), "account fixture not found"):
		return "missing-module"
	case addressError(err):
		return "address"
	default:
		panic(err)
	}
}

func forceEvents(ctx sdk.Context) string {
	var events []string
	for _, event := range ctx.EventManager().Events() {
		parts := []string{event.Type}
		for _, attribute := range event.Attributes {
			parts = append(parts, string(attribute.Key)+"="+string(attribute.Value))
		}
		events = append(events, strings.Join(parts, ","))
	}
	if len(events) == 0 {
		return "-"
	}
	return strings.Join(events, ";")
}

func validateForceCases() {
	sender := sdk.AccAddress(bytes.Repeat([]byte{1}, 20)).String()
	from := sdk.AccAddress(bytes.Repeat([]byte{2}, 20)).String()
	to := sdk.AccAddress(bytes.Repeat([]byte{3}, 20)).String()
	cases := []struct{ name, sender, from, to string }{
		{name: "valid", sender: sender, from: from, to: to},
		{name: "bad-sender", sender: "invalid", from: from, to: to},
		{name: "bad-from", sender: sender, from: "invalid", to: to},
		{name: "bad-to", sender: sender, from: from, to: "invalid"},
	}
	denom := "factory/" + sender + "/unit"
	fmt.Println("provider\tcase\terror")
	for _, provider := range forceProviders() {
		for _, scenario := range cases {
			msg := types.NewMsgForceTransfer(scenario.sender, sdk.NewInt64Coin(denom, 1), scenario.from, scenario.to)
			err := msg.ValidateBasic()
			result := "-"
			if err != nil {
				result = err.Error()
			}
			fmt.Printf("%s\t%s\t%s\n", provider.name, scenario.name, result)
		}
	}
}
