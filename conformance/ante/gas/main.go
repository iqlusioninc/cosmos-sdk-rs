// Exercise the SDK's ante gas consumers, including parameter multiplication,
// the simulated amino length, and charge order on a rejected key.
package main

import (
	"fmt"
	"math"
	"strings"

	"github.com/cosmos/cosmos-sdk/codec/legacy"
	"github.com/cosmos/cosmos-sdk/crypto/keys/ed25519"
	"github.com/cosmos/cosmos-sdk/crypto/keys/multisig"
	"github.com/cosmos/cosmos-sdk/crypto/keys/secp256k1"
	"github.com/cosmos/cosmos-sdk/crypto/keys/secp256r1"
	cryptotypes "github.com/cosmos/cosmos-sdk/crypto/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/types/tx/signing"
	"github.com/cosmos/cosmos-sdk/x/auth/ante"
	authsigning "github.com/cosmos/cosmos-sdk/x/auth/signing"
	auth "github.com/cosmos/cosmos-sdk/x/auth/types"
)

type meter struct {
	sdkMeter
	charges     []uint64
	descriptors []string
}

func (m *meter) ConsumeGas(amount uint64, descriptor string) {
	m.charges = append(m.charges, amount)
	m.descriptors = append(m.descriptors, descriptor)
}

type keeper struct {
	ante.AccountKeeper
	params  auth.Params
	account *auth.BaseAccount
}

type transaction struct{ authsigning.SigVerifiableTx }

func (transaction) GetSignaturesV2() ([]signing.SignatureV2, error) { return nil, nil }
func next(ctx sdk.Context, _ sdk.Tx, _ bool) (sdk.Context, error)   { return ctx, nil }

func main() {
	k1 := &secp256k1.PubKey{Key: make([]byte, 33)}
	ed := &ed25519.PubKey{Key: make([]byte, 32)}
	keys := []struct {
		name string
		key  cryptotypes.PubKey
	}{
		{"ed25519", ed}, {"secp256k1", k1}, {"secp256r1", &secp256r1.PubKey{}},
	}
	for _, cost := range []uint64{0, 1, 1001, math.MaxUint64} {
		params := auth.Params{SigVerifyCostED25519: cost / 3, SigVerifyCostSecp256k1: cost}
		for _, k := range keys {
			gas := &meter{}
			err := ante.DefaultSigVerificationGasConsumer(gas, signing.SignatureV2{PubKey: k.key}, params)
			if err != nil && (k.name != "ed25519" || !strings.Contains(err.Error(), "ED25519 public keys are unsupported")) {
				panic(err)
			}
			if len(gas.charges) != 1 {
				panic("signature meter calls")
			}
			fmt.Printf("verify\t%s\t%d\t%d\t%d\t%s\t%t\n", k.name, params.SigVerifyCostED25519, cost, gas.charges[0], gas.descriptors[0], err != nil)
		}
	}
	group := multisig.NewLegacyAminoPubKey(2, []cryptotypes.PubKey{k1, ed, k1, ed})
	for _, key := range []cryptotypes.PubKey{k1, ed, group} {
		for _, limit := range []uint64{0, 7, math.MaxUint64} {
			for _, rate := range []uint64{0, 10, math.MaxUint64} {
				k := keeper{params: auth.Params{TxSizeCostPerByte: rate, TxSigLimit: limit}, account: &auth.BaseAccount{}}
				if err := k.account.SetPubKey(key); err != nil {
					panic(err)
				}
				gas := &meter{}
				ctx := sdk.Context{}.WithTxBytes(make([]byte, 137)).WithGasMeter(gas)
				_, err := ante.NewConsumeGasForTxSizeDecorator(&k).AnteHandle(ctx, transaction{}, true, next)
				if err != nil {
					panic(err)
				}
				if len(gas.charges) != 2 || gas.descriptors[0] != "txSize" || gas.descriptors[1] != "txSize" {
					panic("size meter calls")
				}
				_, multi := key.(*multisig.LegacyAminoPubKey)
				fmt.Printf("size\t%d\t%t\t%d\t%d\t%d\t%d\t%d\n", len(legacy.Cdc.MustMarshal(key)), multi, limit, rate, len(ctx.TxBytes()), gas.charges[0], gas.charges[1])
			}
		}
	}
}
