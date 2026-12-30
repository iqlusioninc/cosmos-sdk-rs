package main

import (
	"context"
	"fmt"
	"time"

	"cosmossdk.io/collections"
	"cosmossdk.io/core/store"
	storetypes "cosmossdk.io/store/types"
	db "github.com/cosmos/cosmos-db"
	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/gov/keeper"
	gov "github.com/cosmos/cosmos-sdk/x/gov/types"
	v1 "github.com/cosmos/cosmos-sdk/x/gov/types/v1"
)

type depositDB struct{ *db.MemDB }

func (m depositDB) OpenKVStore(context.Context) store.KVStore { return m }

type depositBank struct{ gov.BankKeeper }

func (depositBank) SendCoinsFromAccountToModule(_ context.Context, _ sdk.AccAddress, module string, _ sdk.Coins) error {
	if module != gov.ModuleName {
		panic(module)
	}
	return nil
}

func runDeposit(c contribution, visit func([]byte, []byte)) string {
	return runSubmission(c, visit, standardText("example"))
}

func runSubmission(c contribution, visit func([]byte, []byte), text proposalText) string {
	m := depositDB{db.NewMemDB()}
	defer m.Close()
	dc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	cfg := gov.DefaultConfig()
	cfg.MaxMetadataLen = text.limit
	k := keeper.NewKeeper(dc, m, accounts{}, depositBank{}, nil, nil, nil, cfg, voter.String())
	ctx := sdk.Context{}.WithEventManager(sdk.NewEventManager()).WithBlockTime(now).WithGasMeter(storetypes.NewInfiniteGasMeter())
	period, regular, fast := time.Hour, 2*time.Hour, 30*time.Minute
	p := v1.Params{
		MinDeposit: amount(c.ordinary), ExpeditedMinDeposit: amount(c.fast),
		MinInitialDepositRatio: c.initial, MinDepositRatio: c.ratio,
		MaxDepositPeriod: &period, VotingPeriod: &regular, ExpeditedVotingPeriod: &fast,
	}
	if err := k.Params.Set(ctx, p); err != nil {
		panic(err)
	}
	if err := k.ProposalID.Set(ctx, proposal); err != nil {
		panic(err)
	}
	server := keeper.NewMsgServerImpl(k)
	msg := &v1.MsgSubmitProposal{
		InitialDeposit: amount(c.first), Proposer: voter.String(), Metadata: text.metadata,
		Title: text.title, Summary: text.summary, Expedited: c.expedited,
	}
	_, err := server.SubmitProposal(ctx, msg)
	if err != nil {
		return failure("first", err)
	}
	if c.next != "-" {
		_, err := server.Deposit(ctx, &v1.MsgDeposit{ProposalId: proposal, Depositor: voter.String(), Amount: amount(c.next)})
		if err != nil {
			return failure("next", err)
		}
	}
	prop, err := k.Proposals.Get(ctx, proposal)
	if err != nil {
		panic(err)
	}
	dep, err := k.Deposits.Get(ctx, collections.Join(proposal, voter))
	if err != nil {
		panic(err)
	}
	total := sdk.Coins(prop.TotalDeposit).String()
	if sdk.Coins(dep.Amount).String() != total {
		panic("per-user deposit does not equal proposal total")
	}
	index, err := k.VotingPeriodProposals.Has(ctx, proposal)
	if err != nil || index != (prop.Status == v1.StatusVotingPeriod) {
		panic("inconsistent voting index")
	}
	if visit != nil {
		it, err := m.Iterator(nil, nil)
		if err != nil {
			panic(err)
		}
		defer it.Close()
		for ; it.Valid(); it.Next() {
			visit(it.Key(), it.Value())
		}
	}
	return fmt.Sprintf("%d:%s", prop.Status, total)
}
