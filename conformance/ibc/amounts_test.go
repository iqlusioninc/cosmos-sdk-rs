package events_test

import (
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"testing"

	sdk "github.com/cosmos/cosmos-sdk/types"
	sdkerrors "github.com/cosmos/cosmos-sdk/types/errors"
	authtypes "github.com/cosmos/cosmos-sdk/x/auth/types"
	vesting "github.com/cosmos/cosmos-sdk/x/auth/vesting/types"
	transfer "github.com/cosmos/ibc-go/v8/modules/apps/transfer/types"
	ibctesting "github.com/cosmos/ibc-go/v8/testing"
)

// Run the keeper with a real bank, channel and transfer module. Each case
// uses the same parent context. Discard both successful and failed sends.
func TestAmounts(t *testing.T) {
	c := ibctesting.NewCoordinator(t, 2)
	a, b := c.GetChain(ibctesting.GetChainID(1)), c.GetChain(ibctesting.GetChainID(2))
	p := ibctesting.NewTransferPath(a, b)
	c.Setup(p)
	app := a.GetSimApp()
	from := a.SenderAccount.GetAddress()
	denom := sdk.DefaultBondDenom
	all := sdk.NewCoin(denom, transfer.UnboundedSpendLimit())
	total := app.BankKeeper.GetBalance(a.GetContext(), from, denom)
	lock := sdk.NewInt64Coin(denom, 17)
	exact := sdk.NewInt64Coin(denom, 7)
	file, err := os.Create("amount.tsv")
	if err != nil {
		t.Fatal(err)
	}
	for _, tc := range []struct{ amount, locked sdk.Coin }{
		{exact, sdk.Coin{}}, {exact, lock}, {exact, total}, {all, sdk.Coin{}}, {all, lock}, {all, total},
	} {
		ctx, _ := a.GetContext().CacheContext()
		ctx = ctx.WithEventManager(sdk.NewEventManager())
		spendable := total.Amount
		if tc.locked.Denom != "" {
			base := app.AccountKeeper.GetAccount(ctx, from).(*authtypes.BaseAccount)
			delayed, err := vesting.NewDelayedVestingAccount(base, sdk.NewCoins(tc.locked), ctx.BlockTime().Unix()+3600)
			if err != nil {
				t.Fatal(err)
			}
			app.AccountKeeper.SetAccount(ctx, delayed)
			spendable = spendable.Sub(tc.locked.Amount)
		}
		msg := transfer.NewMsgTransfer(p.EndpointA.ChannelConfig.PortID, p.EndpointA.ChannelID, tc.amount, from.String(), b.SenderAccount.GetAddress().String(), b.GetTimeoutHeight(), 0, "")
		_, err := app.TransferKeeper.Transfer(ctx, msg)
		outcome := "ok"
		bank, packet, emitted := "-", "-", "-"
		switch {
		case errors.Is(err, sdkerrors.ErrInsufficientFunds):
			outcome = "insufficient"
		case errors.Is(err, transfer.ErrInvalidAmount):
			outcome = "invalid"
		case err != nil:
			t.Fatal(err)
		default:
			balance := app.BankKeeper.GetBalance(ctx, from, denom)
			bank = total.Amount.Sub(balance.Amount).String()
			for _, ev := range ctx.EventManager().Events() {
				for _, attr := range ev.Attributes {
					if ev.Type == "send_packet" && attr.Key == "packet_data_hex" {
						data, err := hex.DecodeString(attr.Value)
						if err != nil {
							t.Fatal(err)
						}
						var body transfer.FungibleTokenPacketData
						if err := json.Unmarshal(data, &body); err != nil {
							t.Fatal(err)
						}
						packet = body.Amount
					}
					if ev.Type == "ibc_transfer" && attr.Key == "amount" {
						emitted = attr.Value
					}
				}
			}
			if bank != packet || emitted == "-" {
				t.Fatalf("unexpected bank %s, packet %s, event %s", bank, packet, emitted)
			}
		}
		if _, err := fmt.Fprintf(file, "%s\t%s\t%s\t%s\t%s\t%s\t%s\n", tc.amount.Amount, total.Amount, spendable, outcome, bank, packet, emitted); err != nil {
			t.Fatal(err)
		}
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
}

// Capture the actual per-denomination bytes, including deletion after
// returning to zero. The query alone cannot distinguish an encoded zero.
func TestTotalEscrow(t *testing.T) {
	c := ibctesting.NewCoordinator(t, 2)
	a := c.GetChain(ibctesting.GetChainID(1))
	app := a.GetSimApp()
	ctx, _ := a.GetContext().CacheContext()
	denom := "uatom"
	key := transfer.TotalEscrowForDenomKey(denom)
	store := ctx.KVStore(app.GetKey(transfer.StoreKey))
	file, err := os.Create("escrow.tsv")
	if err != nil {
		t.Fatal(err)
	}
	if store.Has(key) || !app.TransferKeeper.GetTotalEscrowForDenom(ctx, denom).IsZero() {
		t.Fatal("initial escrow")
	}
	for _, coin := range []sdk.Coin{
		sdk.NewInt64Coin(denom, 0), sdk.NewInt64Coin(denom, 1),
		sdk.NewInt64Coin(denom, 123456789), sdk.NewCoin(denom, transfer.UnboundedSpendLimit()),
		sdk.NewInt64Coin(denom, 0),
	} {
		app.TransferKeeper.SetTotalEscrowForDenom(ctx, coin)
		got := app.TransferKeeper.GetTotalEscrowForDenom(ctx, denom)
		if store.Has(key) == coin.IsZero() || !got.Amount.Equal(coin.Amount) {
			t.Fatal("wrong escrow balance")
		}
		if _, err := fmt.Fprintf(file, "%s\t%s\t0x%x\n", coin.Amount, got.Amount, store.Get(key)); err != nil {
			t.Fatal(err)
		}
	}
	if err := file.Close(); err != nil {
		t.Fatal(err)
	}
}
