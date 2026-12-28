// Record the actual bank query plugin's response bytes under both wasmd versions.
package main

import (
	"bytes"
	"context"
	"encoding/hex"
	"fmt"

	"cosmossdk.io/math"
	"github.com/CosmWasm/wasmd/x/wasm/keeper"
	wasm "github.com/CosmWasm/wasmd/x/wasm/types"
	vm "github.com/CosmWasm/wasmvm/v2/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
)

type bank struct {
	wasm.BankViewKeeper
	owner sdk.AccAddress
	coins sdk.Coins
}

func (b bank) GetAllBalances(_ context.Context, address sdk.AccAddress) sdk.Coins {
	if !bytes.Equal(b.owner, address) {
		panic("wrong address")
	}
	return b.coins
}

func (b bank) GetBalance(ctx context.Context, address sdk.AccAddress, denom string) sdk.Coin {
	coin := b.GetAllBalances(ctx, address)[0]
	if coin.Denom != denom {
		panic("wrong balance denomination")
	}
	return coin
}

func (b bank) GetSupply(_ context.Context, denom string) sdk.Coin {
	if b.coins[0].Denom != denom {
		panic("wrong supply denomination")
	}
	return b.coins[0]
}

func (b bank) record(kind string, q vm.BankQuery) {
	raw, err := keeper.BankQuerier(b)(sdk.Context{}, &q)
	if err != nil {
		panic(err)
	}
	fmt.Printf("%s\t%d\t%s\n", kind, len(b.coins), raw)
}

func main() {
	owner := sdk.AccAddress(bytes.Repeat([]byte{7}, 20))
	b := bank{owner: owner}
	all := vm.BankQuery{AllBalances: &vm.AllBalancesQuery{Address: owner.String()}}
	for _, n := range []int{0, 1, 3, 481} {
		b.coins = nil
		for i := 0; i < n; i++ {
			coin := sdk.NewInt64Coin(fmt.Sprintf("u%04d", i), int64(i+1))
			b.coins = append(b.coins, coin)
		}
		b.record("all", all)
	}
	// Deliberately include non-standard bytes in the mock response to
	// exercise the codec independently of bank denomination validation.
	for _, denom := range []string{"uosmo", "factory/a&b/<c>", "quote\"\\\n\u2028\u2029", string([]byte{'x', 0xff, 'y'})} {
		encoded := hex.EncodeToString([]byte(denom))
		b.coins = sdk.Coins{sdk.Coin{Denom: denom, Amount: math.NewIntFromUint64(18446744073709551615)}}
		b.record("balance-"+encoded, vm.BankQuery{Balance: &vm.BalanceQuery{Address: owner.String(), Denom: denom}})
		b.record("supply-"+encoded, vm.BankQuery{Supply: &vm.SupplyQuery{Denom: denom}})
		b.record("all-"+encoded, all)
	}
}
