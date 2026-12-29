package main

import (
	"context"
	"errors"
	"fmt"
	"time"

	"cosmossdk.io/core/address"
	"cosmossdk.io/core/comet"
	"cosmossdk.io/math"
	store "cosmossdk.io/store/types"
	"cosmossdk.io/x/evidence/keeper"
	"cosmossdk.io/x/evidence/types"
	tm "github.com/cometbft/cometbft/proto/tendermint/types"
	"github.com/cosmos/cosmos-sdk/codec"
	addr "github.com/cosmos/cosmos-sdk/codec/address"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	crypto "github.com/cosmos/cosmos-sdk/crypto/types"
	"github.com/cosmos/cosmos-sdk/runtime"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

type block struct {
	comet.BlockInfo
	scenario
}

func (b block) GetCometBlockInfo(context.Context) comet.BlockInfo { return b }
func (b block) GetEvidence() comet.EvidenceList                   { return b }
func (b block) Len() int                                          { return 1 }
func (b block) Get(i int) comet.Evidence {
	if i != 0 {
		panic(i)
	}
	return b
}
func (b block) Type() comet.MisbehaviorType { return comet.MisbehaviorType(b.kind) }
func (b block) Validator() comet.Validator  { return b }
func (b block) Height() int64               { return 99 }
func (b block) Time() time.Time             { return when }
func (b block) TotalVotingPower() int64     { return 100 }
func (b block) Address() []byte             { return cons }
func (b block) Power() int64                { return 31 }

type validators struct {
	types.StakingKeeper
	*recording
}

func (v validators) ConsensusAddressCodec() address.Codec {
	return addr.NewBech32Codec("cosmosvalcons")
}
func (v validators) ValidatorByConsAddr(context.Context, sdk.ConsAddress) (staking.ValidatorI, error) {
	v.log("validator")
	if v.flag == "missing" {
		return nil, staking.ErrNoValidatorFound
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
	return val, nil
}
func (r *recording) GetPubkey(context.Context, crypto.Address) (crypto.PubKey, error) {
	r.log("pubkey")
	if r.flag == "no-key" {
		return nil, errors.New("no public key")
	}
	return nil, nil
}
func (r *recording) HasValidatorSigningInfo(context.Context, sdk.ConsAddress) bool {
	r.log("signing")
	return r.flag != "no-info"
}
func (r *recording) IsTombstoned(context.Context, sdk.ConsAddress) bool {
	r.log("tombstoned")
	return r.flag == "tombstone"
}
func (r *recording) SlashFractionDoubleSign(context.Context) (math.LegacyDec, error) {
	r.log("fraction")
	return math.LegacyZeroDec(), nil
}
func (r *recording) Slash(context.Context, sdk.ConsAddress, math.LegacyDec, int64, int64) error {
	panic("unexpected Slash")
}
func (r *recording) SlashWithInfractionReason(_ context.Context, _ sdk.ConsAddress, _ math.LegacyDec, power, height int64, why staking.Infraction) error {
	if why != staking.Infraction_INFRACTION_DOUBLE_SIGN {
		panic(why)
	}
	r.penalty(power, height)
	return nil
}
func (r *recording) Jail(context.Context, sdk.ConsAddress) error { r.log("jail"); return nil }
func (r *recording) JailUntil(_ context.Context, _ sdk.ConsAddress, t time.Time) error {
	r.until(t)
	return nil
}
func (r *recording) Tombstone(context.Context, sdk.ConsAddress) error { r.log("tombstone"); return nil }

func (r *recording) execute() (string, string) {
	key := store.NewKVStoreKey("evidence")
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient")).WithBlockHeight(99 + r.blocks).WithBlockTime(when.Add(time.Duration(r.nanos)))
	if r.flag != "no-params" {
		ctx = ctx.WithConsensusParams(tm.ConsensusParams{Evidence: &tm.EvidenceParams{MaxAgeNumBlocks: 10, MaxAgeDuration: 20 * time.Second}})
	}
	registry := codectypes.NewInterfaceRegistry()
	types.RegisterInterfaces(registry)
	k := keeper.NewKeeper(codec.NewProtoCodec(registry), runtime.NewKVStoreService(key), validators{recording: r}, r, addr.NewBech32Codec("cosmos"), block{scenario: r.scenario})
	if err := k.BeginBlocker(ctx); err != nil {
		if errors.Is(err, staking.ErrNoValidatorFound) {
			return "missing-validator", ""
		}
		panic(err)
	}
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
