// Exercise the Go message servers directly. ValidateBasic and application
// signer checks run outside these keepers.
package main

import (
	"bytes"
	"errors"
	"fmt"
	"strings"

	store "cosmossdk.io/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
	"github.com/cosmos/tokenfactory/x/tokenfactory/keeper"
	"github.com/cosmos/tokenfactory/x/tokenfactory/types"
)

func (s registryStore) Get(key []byte) []byte {
	r := s.r
	if r.expectedAdmin != "" && bytes.Equal(key, append(types.GetDenomPrefixStore(r.denom), types.DenomAuthorityMetadataKey...)) {
		r.mark("read")
		r.reads++
		if r.scenario == "bad-read" || (r.scenario == "bad-reload" && r.reads == 2) {
			return []byte{0xff}
		}
	}
	return s.KVStore.Get(key)
}

func authority(op, scenario string) {
	key := store.NewKVStoreKey(types.StoreKey)
	transient := store.NewTransientStoreKey("transient")
	ctx := testutil.DefaultContext(key, transient)
	r := &registry{trace: &trace{scenario: scenario, sender: bytes.Repeat([]byte{1}, 20), other: bytes.Repeat([]byte{2}, 20)}}
	r.denom = "factory/" + r.sender.String() + "/coin"
	r.expectedAdmin = r.other.String()
	if scenario == "same" {
		r.expectedAdmin = r.sender.String()
	}
	if scenario == "invalid" {
		r.expectedAdmin = "invalid"
	}
	k := registrationKeeper(ctx, key, transient, r, types.DefaultParams())
	if scenario != "missing" {
		current := types.DenomAuthorityMetadata{Admin: r.sender.String()}
		if scenario == "unauthorized" {
			current.Admin = r.other.String()
		}
		encoded, err := current.Marshal()
		if err != nil {
			panic(err)
		}
		ctx.KVStore(key).Set(append(types.GetDenomPrefixStore(r.denom), types.DenomAuthorityMetadataKey...), encoded)
	}
	ctx = ctx.WithMultiStore(registryStores{ctx.MultiStore(), r})
	server := keeper.NewMsgServerImpl(k)
	var err error
	if op == "admin" {
		_, err = server.ChangeAdmin(ctx, &types.MsgChangeAdmin{Sender: r.sender.String(), Denom: r.denom, NewAdmin: r.expectedAdmin})
	} else {
		data := bank.Metadata{Base: r.denom, Display: r.denom, Name: r.denom, Symbol: r.denom, DenomUnits: []*bank.DenomUnit{{Denom: r.denom}}}
		if scenario == "invalid" || scenario == "disabled-invalid" {
			data.Name = ""
		}
		_, err = server.SetDenomMetadata(ctx, &types.MsgSetDenomMetadata{Sender: r.sender.String(), Metadata: data})
	}
	result := "ok"
	switch {
	case err == nil:
	case errors.Is(err, types.ErrUnauthorized):
		result = "unauthorized"
	case scenario == "bad-read" || scenario == "bad-reload":
		result = "decode"
	case strings.Contains(err.Error(), "name field cannot be blank"):
		result = "invalid"
	default:
		result = classify(err, scenario)
	}
	if len(r.calls) == 0 {
		r.calls = append(r.calls, "-")
	}
	fmt.Printf("%s\t%s\t%s\t%s\n", op, scenario, result, strings.Join(r.calls, ","))
}

func authorities() {
	for _, op := range []string{"admin", "metadata"} {
		for _, scenario := range []string{"success", "unauthorized", "missing", "bad-read", "bad-reload", "invalid"} {
			authority(op, scenario)
		}
	}
	authority("admin", "same")
	authority("metadata", "disabled")
	authority("metadata", "disabled-invalid")
}
