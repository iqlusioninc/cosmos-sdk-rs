package main

import (
	"bytes"
	"fmt"
	"time"

	"github.com/cosmos/cosmos-sdk/codec"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	store "github.com/cosmos/cosmos-sdk/store/types"
	"github.com/cosmos/cosmos-sdk/testutil"
	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/gov/keeper"
	gov "github.com/cosmos/cosmos-sdk/x/gov/types"
	v1 "github.com/cosmos/cosmos-sdk/x/gov/types/v1"
	v1beta1 "github.com/cosmos/cosmos-sdk/x/gov/types/v1beta1"
)

type depositParams struct {
	gov.ParamSubspace
	c contribution
}

func (s depositParams) Get(_ sdk.Context, key []byte, ptr interface{}) {
	period, regular := time.Hour, 2*time.Hour
	switch {
	case bytes.Equal(key, v1.ParamStoreKeyDepositParams):
		*ptr.(*v1.DepositParams) = v1.DepositParams{MinDeposit: amount(s.c.ordinary), MaxDepositPeriod: &period}
	case bytes.Equal(key, v1.ParamStoreKeyVotingParams):
		*ptr.(*v1.VotingParams) = v1.VotingParams{VotingPeriod: &regular}
	default:
		panic(fmt.Sprintf("unexpected key %x", key))
	}
}

type depositBank struct{ gov.BankKeeper }

func (depositBank) SendCoinsFromAccountToModule(_ sdk.Context, _ sdk.AccAddress, module string, _ sdk.Coins) error {
	if module != gov.ModuleName {
		panic(module)
	}
	return nil
}

func runDeposit(c contribution, visit func([]byte, []byte)) string {
	return runSubmission(c, visit, standardText("example"))
}

func runSubmission(c contribution, visit func([]byte, []byte), text proposalText) string {
	key := store.NewKVStoreKey("gov")
	dc := codec.NewProtoCodec(codectypes.NewInterfaceRegistry())
	ctx := testutil.DefaultContext(key, store.NewTransientStoreKey("transient")).WithBlockTime(now)
	cfg := gov.DefaultConfig()
	cfg.MaxMetadataLen = text.limit
	k := keeper.NewKeeper(dc, key, depositParams{c: c}, accounts{}, depositBank{}, nil, v1beta1.NewRouter(), nil, cfg)
	k.SetProposalID(ctx, proposal)
	server := keeper.NewMsgServerImpl(k)
	msg := &v1.MsgSubmitProposal{InitialDeposit: amount(c.first), Proposer: voter.String(), Metadata: text.metadata}
	if err := msg.ValidateBasic(); err != nil {
		return failure("first", err)
	}
	_, err := server.SubmitProposal(sdk.WrapSDKContext(ctx), msg)
	if err != nil {
		return failure("first", err)
	}
	if c.next != "-" {
		_, err := server.Deposit(sdk.WrapSDKContext(ctx), &v1.MsgDeposit{ProposalId: proposal, Depositor: voter.String(), Amount: amount(c.next)})
		if err != nil {
			return failure("next", err)
		}
	}
	prop, ok := k.GetProposal(ctx, proposal)
	if !ok {
		panic("missing proposal")
	}
	dep, ok := k.GetDeposit(ctx, proposal, voter)
	total := sdk.Coins(prop.TotalDeposit).String()
	if !ok || sdk.Coins(dep.Amount).String() != total {
		panic("inconsistent deposit")
	}
	if visit != nil {
		it := ctx.KVStore(key).Iterator(nil, nil)
		defer it.Close()
		for ; it.Valid(); it.Next() {
			visit(it.Key(), it.Value())
		}
	}
	return fmt.Sprintf("%d:%s", prop.Status, total)
}
