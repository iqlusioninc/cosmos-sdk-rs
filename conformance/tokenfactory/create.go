// Compare creation on a real SDK context. Record the bank calls, the
// explicit gas charge, and the order and contents of the factory writes.
package main

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"strings"

	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
	"github.com/cosmos/tokenfactory/x/tokenfactory/keeper"
	"github.com/cosmos/tokenfactory/x/tokenfactory/types"
)

type registry struct {
	*trace
	sub, denom, expectedAdmin string
	reads                     int
}

func (r *registry) HasSupply(_ context.Context, sub string) bool {
	if sub != r.sub {
		panic("wrong supply denomination")
	}
	r.mark("supply")
	return r.scenario == "native" || r.scenario == "native-invalid"
}

func (r *registry) GetDenomMetaData(_ context.Context, denom string) (bank.Metadata, bool) {
	if denom != r.denom {
		panic("wrong metadata denomination")
	}
	r.mark("metadata")
	r.reads++
	return bank.Metadata{}, r.scenario == "duplicate" || (r.reads > 1 && r.scenario == "appeared")
}

func (r *registry) SetDenomMetaData(_ context.Context, data bank.Metadata) {
	if data.Base != r.denom || data.Name != r.denom || data.Display != r.denom || data.Symbol != r.denom ||
		len(data.DenomUnits) != 1 || data.DenomUnits[0].Denom != r.denom || data.DenomUnits[0].Exponent != 0 {
		panic("unexpected bank metadata")
	}
	r.mark("install")
}

func (r *registry) FundCommunityPool(_ context.Context, fee sdk.Coins, source sdk.AccAddress) error {
	if !source.Equals(r.sender) {
		panic("wrong fee payer")
	}
	if len(fee) == 0 {
		return r.mark("empty")
	}
	if fee.String() != "7ucoin" {
		panic("wrong creation fee")
	}
	return r.mark("fund")
}

type registryMeter struct {
	store.GasMeter
	r *registry
}

func (m registryMeter) ConsumeGas(n store.Gas, label string) {
	if label == "consume denom creation gas" {
		if n != 1234 {
			panic("wrong creation gas")
		}
		m.r.mark("gas")
	}
	m.GasMeter.ConsumeGas(n, label)
}

type registryStores struct {
	store.MultiStore
	r *registry
}
type registryStore struct {
	store.KVStore
	r *registry
}

func (s registryStores) GetKVStore(key store.StoreKey) store.KVStore {
	return registryStore{s.MultiStore.GetKVStore(key), s.r}
}
func (s registryStore) Set(key, value []byte) {
	r := s.r
	switch {
	case bytes.Equal(key, append(types.GetDenomPrefixStore(r.denom), types.DenomAuthorityMetadataKey...)):
		var admin types.DenomAuthorityMetadata
		want := r.expectedAdmin
		if want == "" {
			want = r.sender.String()
		}
		if admin.Unmarshal(value) != nil || admin.Admin != want {
			panic("wrong admin")
		}
		r.mark("admin")
	case bytes.Equal(key, append(types.GetCreatorPrefix(r.sender.String()), r.denom...)):
		if string(value) != r.denom {
			panic("wrong creator entry")
		}
		r.mark("index")
	default:
		panic("unexpected factory write")
	}
	s.KVStore.Set(key, value)
}

func registerDenom(scenario string) {
	key := store.NewKVStoreKey(types.StoreKey)
	transient := store.NewTransientStoreKey("transient")
	ctx := testutil.DefaultContext(key, transient)
	r := &registry{trace: &trace{scenario: scenario, sender: bytes.Repeat([]byte{1}, 20)}, sub: "unit"}
	switch scenario {
	case "invalid", "native-invalid":
		r.sub = strings.Repeat("x", 45)
	case "slashes":
		r.sub = "a/b"
	}
	r.denom = "factory/" + r.sender.String() + "/" + r.sub
	p := types.Params{DenomCreationFee: sdk.NewCoins(sdk.NewInt64Coin("ucoin", 7)), DenomCreationGasConsume: 1234}
	switch scenario {
	case "no-fee":
		p.DenomCreationFee = nil
	case "empty":
		p.DenomCreationFee = sdk.NewCoins()
	case "no-gas":
		p.DenomCreationGasConsume = 0
	}
	k := registrationKeeper(ctx, key, transient, r, p)
	ctx = ctx.WithMultiStore(registryStores{ctx.MultiStore(), r}).WithGasMeter(registryMeter{store.NewInfiniteGasMeter(), r})
	reply, err := keeper.NewMsgServerImpl(k).CreateDenom(ctx, &types.MsgCreateDenom{Sender: r.sender.String(), Subdenom: r.sub})
	result := "ok"
	switch {
	case err == nil:
		if reply.NewTokenDenom != r.denom {
			panic("wrong created denom")
		}
	case errors.Is(err, types.ErrDenomExists):
		result = "duplicate"
	case errors.Is(err, stopped):
		result = "bank"
	case strings.Contains(err.Error(), "same as a native denom"):
		result = "native"
	case errors.Is(err, types.ErrInvalidDenom) || errors.Is(err, types.ErrSubdenomTooLong):
		result = "invalid"
	default:
		panic(err)
	}
	if len(r.calls) == 0 {
		r.calls = append(r.calls, "-")
	}
	fmt.Printf("%s\t%s\t%s\n", scenario, result, strings.Join(r.calls, ","))
}

func registrations() {
	for _, s := range []string{"paid", "slashes", "no-fee", "empty", "no-gas", "fund-error", "native", "duplicate", "appeared", "invalid", "native-invalid", "burn", "burn-error"} {
		registerDenom(s)
	}
}
