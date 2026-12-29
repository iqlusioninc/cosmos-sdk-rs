package main

import (
	"errors"
	"fmt"
	"time"

	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	crypto "github.com/cosmos/cosmos-sdk/crypto/types"
	store "github.com/cosmos/cosmos-sdk/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/evidence"
	"github.com/cosmos/cosmos-sdk/x/evidence/keeper"
	"github.com/cosmos/cosmos-sdk/x/evidence/types"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
	abci "github.com/tendermint/tendermint/abci/types"
	tm "github.com/tendermint/tendermint/proto/tendermint/types"
)

func (v *recording) ValidatorByConsAddr(sdk.Context, sdk.ConsAddress) staking.ValidatorI {
	v.log("validator")
	if v.flag == "missing" {
		return nil
	}
	val := staking.Validator{Status: staking.Bonded, Jailed: v.flag == "jailed"}
	if v.flag != "no-operator" {
		val.OperatorAddress = sdk.ValAddress(cons).String()
	}
	if v.flag == "unbonded" {
		val.Status = staking.Unbonded
	}
	if v.flag == "unbonding" {
		val.Status = staking.Unbonding
	}
	return val
}
func (r *recording) GetPubkey(sdk.Context, crypto.Address) (crypto.PubKey, error) {
	r.log("pubkey")
	if r.flag == "no-key" {
		return nil, errors.New("no public key")
	}
	return nil, nil
}
func (r *recording) HasValidatorSigningInfo(sdk.Context, sdk.ConsAddress) bool {
	r.log("signing")
	return r.flag != "no-info"
}
func (r *recording) IsTombstoned(sdk.Context, sdk.ConsAddress) bool {
	r.log("tombstoned")
	return r.flag == "tombstone"
}
func (r *recording) SlashFractionDoubleSign(sdk.Context) sdk.Dec {
	r.log("fraction")
	return sdk.ZeroDec()
}
func (r *recording) Slash(_ sdk.Context, _ sdk.ConsAddress, _ sdk.Dec, power, height int64) {
	r.penalty(power, height)
}
func (r *recording) Jail(sdk.Context, sdk.ConsAddress)                       { r.log("jail") }
func (r *recording) JailUntil(_ sdk.Context, _ sdk.ConsAddress, t time.Time) { r.until(t) }
func (r *recording) Tombstone(sdk.Context, sdk.ConsAddress)                  { r.log("tombstone") }

func (r *recording) execute() (string, string) {
	key := store.NewKVStoreKey("evidence")
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient")).WithBlockHeight(99 + r.blocks).WithBlockTime(when.Add(time.Duration(r.nanos)))
	if r.flag != "no-params" {
		ctx = ctx.WithConsensusParams(&abci.ConsensusParams{Evidence: &tm.EvidenceParams{MaxAgeNumBlocks: 10, MaxAgeDuration: 20 * time.Second}})
	}
	registry := codectypes.NewInterfaceRegistry()
	types.RegisterInterfaces(registry)
	k := keeper.NewKeeper(codec.NewProtoCodec(registry), key, r, r)
	ev := abci.Evidence{Type: abci.EvidenceType(r.kind), Validator: abci.Validator{Address: cons, Power: 31}, Height: 99, Time: when, TotalVotingPower: 100}
	evidence.BeginBlocker(ctx, abci.RequestBeginBlock{ByzantineValidators: []abci.Evidence{ev}}, *k)
	it := ctx.KVStore(key).Iterator(nil, nil)
	defer it.Close()
	if !it.Valid() {
		return "ok", ""
	}
	r.log("store")
	data := fmt.Sprintf("%x\t%x", it.Key(), it.Value())
	it.Next()
	if it.Valid() {
		panic("extra writes")
	}
	return "ok", data
}
