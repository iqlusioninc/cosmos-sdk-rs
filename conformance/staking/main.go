// Call the SDK staking keeper, then redeem the shares it approved.
package main

import (
	"bytes"
	"encoding/binary"
	"errors"
	"fmt"
	codectypes "github.com/cosmos/cosmos-sdk/codec/types"
	"github.com/cosmos/cosmos-sdk/crypto/keys/ed25519"
	"os"
	"strings"
	"time"

	sdk "github.com/cosmos/cosmos-sdk/types"
	slashing "github.com/cosmos/cosmos-sdk/x/slashing/types"
	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

type accounts struct{ staking.AccountKeeper }

func (accounts) GetModuleAddress(string) sdk.AccAddress { return owner }

var owner = sdk.AccAddress(make([]byte, 20))
var operator = sdk.ValAddress(make([]byte, 20))

func run(tokens int64, shares, held string, request int64) {
	v := staking.Validator{
		OperatorAddress: operator.String(),
		Tokens:          number(tokens), DelegatorShares: decimal(shares),
	}
	d := staking.Delegation{DelegatorAddress: owner.String(), ValidatorAddress: operator.String(), Shares: decimal(held)}
	fmt.Printf("%d\t%s\t%s\t%d\t", tokens, shares, held, request)
	redeemed, err := check(v, d, request)
	if err != nil {
		fmt.Println(err.Error())
		return
	}
	next, payment := v.RemoveDelShares(redeemed)
	fmt.Printf("%s\t%s\t%s\t%s\n", redeemed, payment, next.Tokens, next.DelegatorShares)
}

// Keep the owner and operator distinct in the two address indexes.
var val = sdk.ValAddress(append([]byte{1}, make([]byte, 19)...))

type request struct{ height, nanos, amount int64 }

var requests = []request{
	{12, 5, 40}, {12, 5, 3}, {13, 5, 7}, {12, 6, 11},
	{12, 5, 9}, {13, 5, 2}, {14, 0, 1}, {14, 999999999, 2},
}

func (m memory) record(key, value []byte) {
	if m.power != nil && m.power.active {
		switch key[0] {
		case 0x11:
			m.power.writes = append(m.power.writes, fmt.Sprintf("%d:%x", key[2], value))
		case 0x12:
			m.power.total = fmt.Sprintf("%x", value)
		}
	}
	if m.slashWrites != nil && key[0] == 0x32 {
		var u staking.UnbondingDelegation
		must(u.Unmarshal(value))
		*m.slashWrites = append(*m.slashWrites, amounts(u))
	}
	m.note("set", key)
	if m.mutations != nil {
		switch key[0] {
		case 0x31, 0x32, 0x34:
			if len(value) == 0 {
				panic("empty primary")
			}
		case 0x33, 0x35, 0x36, 0x71:
			if len(value) != 0 {
				panic("nonempty index")
			}
		default:
			panic("unexpected staking write")
		}
	}
	m.data[string(key)] = value
	if m.writes == nil {
		return
	}
	// The adapter encodes the record and the queue. Compare the record
	// fields below, and keep the raw index and counter values.
	encoded := fmt.Sprintf("%x", key)
	switch key[0] {
	case 0x32, 0x41:
	default:
		encoded += fmt.Sprintf("=%x", value)
	}
	*m.writes = append(*m.writes, encoded)
}

func emit(q request, writes []string, entries []string, queued int) {
	fmt.Printf("%d\t%d\t%d\t%s\t%s\t%d\n", q.height, q.nanos, q.amount, strings.Join(writes, ","), strings.Join(entries, ","), queued)
}

// Compare the staking validator methods and SDK conversion in both directions.
// Include a non-default reduction so an adapter cannot bake in micro units.
func power() {
	for _, scale := range []int64{1, 7, 1_000_000} {
		r := number(scale)
		for _, raw := range []int64{-9223372036854775808, -1000001, -999999, -1, 0, 1, 6, 7, 8, 999999, 1000000, 1000001, 3096794631776, 9223372036854775807} {
			for _, status := range []staking.BondStatus{staking.Unbonded, staking.Unbonding, staking.Bonded} {
				v := staking.Validator{Status: status, Tokens: number(raw)}
				fmt.Printf("%d\t%d\t%d\t%d\t%d\t%s\n", scale, raw, int32(status), v.PotentialConsensusPower(r), v.ConsensusPower(r), sdk.TokensFromConsensusPower(raw, r))
			}
		}
	}
}

// Run the validator method in isolation. Even a zero deposit attempts
// to convert at the existing exchange rate when the supply is nonzero.
func issue(tokens int64, supply string, deposit int64) {
	v := staking.Validator{Tokens: number(tokens), DelegatorShares: decimal(supply)}
	fmt.Printf("%d\t%s\t%d\t", tokens, supply, deposit)
	defer func() {
		if cause := recover(); cause != nil {
			if cause != staking.ErrInsufficientShares {
				panic(cause)
			}
			fmt.Println("no backing")
		}
	}()
	next, issued := v.AddTokensFromDel(number(deposit))
	fmt.Printf("%s\t%s\t%s\n", issued, next.Tokens, next.DelegatorShares)
}

func issuance() {
	for _, pool := range []struct {
		tokens int64
		supply string
	}{
		{0, "0"}, {1, "0"}, {0, "1"}, {0, "0.000000000000000001"},
		{3, "1"}, {7, "3.141592653589793238"}, {6, "2.9"},
		{11, "0.000000000000000003"}, {1, "123456789012345678.999999999999999999"},
		{9223372036854775807, "9223372036854775806.999999999999999999"},
	} {
		for _, deposit := range []int64{0, 1, 2, 7, 11, 1_000_000, 9223372036854775807} {
			issue(pool.tokens, pool.supply, deposit)
		}
	}
}

// Compare the queue encoding and the two-dimensional maturity check
// from the staking keeper at the exact boundary and on either side.
func validatorQueue() {
	blockTime := time.Date(2026, 12, 27, 16, 1, 46, 360704710, time.UTC)
	const blockHeight int64 = 79263517
	for _, offset := range []time.Duration{-time.Second, -1, 0, 1, time.Second} {
		for _, height := range []int64{-1, 0, blockHeight - 1, blockHeight, blockHeight + 1, 1<<63 - 1} {
			due := blockTime.Add(offset)
			key := staking.GetValidatorQueueKey(due, height)
			t, h, err := staking.ParseValidatorQueueKey(key)
			if err != nil || !t.Equal(due) || height != h {
				panic("invalid queue round trip")
			}
			ready := h <= blockHeight && (t.Before(blockTime) || t.Equal(blockTime))
			fmt.Printf("%s\t%d\t%x\t%t\n", sdk.FormatTimeBytes(t), h, key, ready)
		}
	}
}
func main() {
	if len(os.Args) == 2 && os.Args[1] == "charges" {
		historicalCharges()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "validator-indexes" {
		validatorIndexRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "creations" {
		creationCases()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "edits" {
		editCases()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "descriptions" {
		descriptions()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "unjail" {
		unjailCases()
		return
	}
	if len(os.Args) == 2 && (os.Args[1] == "slashing-params" || os.Args[1] == "slashing-nil") {
		slashingParams(os.Args[1] == "slashing-nil")
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "dequeue" {
		dequeue()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "downtime-penalties" {
		downtimePenalties()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "downtime" {
		downtime()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "signing-info" {
		signingInfo()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "ranked" {
		rankedOperators()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "selection" {
		validatorSelection()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "powers" {
		votingPowers()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "entries" {
		entries()
		return
	}

	if len(os.Args) == 2 && os.Args[1] == "redelegation-slashes" {
		redelegationSlashes()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "last-share" {
		lastShare()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "unbonding-slashes" {
		unbondingSlashes()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "slashes" {
		slashes()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "removals" {
		removals()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "completions" {
		completions()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "commissions" {
		commissions()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "unbonding-limit" {
		unbondingLimit()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "self-delegation" {
		selfDelegation()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "queue-bounds" {
		queueBounds()
		return
	}

	if len(os.Args) == 2 && os.Args[1] == "pools" {
		poolRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "prerequisites" {
		prerequisites()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "delegations" {
		delegationRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "records" {
		recordRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "redelegate" {
		redelegations()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "queue-times" {
		timeRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "authorization" {
		stakeGrants()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "validator-queue" {
		validatorQueue()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "issue" {
		issuance()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "history" {
		history()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "cancel" {
		cancellations()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "power" {
		power()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "unbond" {
		unbond()
		return
	}
	for _, pool := range []struct {
		tokens       int64
		shares, held string
	}{
		{0, "3", "1"},
		{1, "1", "1"},
		{3, "10", "3.333333333333333333"},
		{3, "10", "3.333333333333333332"},
		{7, "3", "3"},
		{45, "45.000000000000000001", "45.000000000000000001"},
		{99, "120.125", "100.1"},
		{100, "1.000000000000000001", "1"},
		{101, "0.000000000000000001", "0.000000000000000001"},
		{9007199254740993, "15007199254740993.123456789123456789", "15007199254740993.123456789123456789"},
	} {
		for _, request := range []int64{0, 1, 2, 7, 15, pool.tokens / 2, pool.tokens, pool.tokens + 1} {
			run(pool.tokens, pool.shares, pool.held, request)
		}
	}
}

// The first two entries can have the same creation height but different
// deadlines. The first entry has lost three tokens to a slash.
func cancellations() {
	for _, count := range []int{1, 3} {
		for _, q := range []request{
			{10, 4, 1}, {10, 5, 6}, {10, 5, 7}, {10, 5, 8},
			{10, 6, 1}, {10, 6, 8}, {11, 4, 1}, {12, 0, 3}, {12, 1, 4},
		} {
			v := staking.Validator{
				OperatorAddress: val.String(), Status: staking.Unbonded,
				Tokens: number(23), DelegatorShares: decimal("27"), MinSelfDelegation: number(1),
			}
			u := staking.UnbondingDelegation{
				DelegatorAddress: owner.String(), ValidatorAddress: val.String(),
				Entries: []staking.UnbondingDelegationEntry{
					{CreationHeight: 10, CompletionTime: deadline(5), InitialBalance: number(10), Balance: number(7)},
					{CreationHeight: 10, CompletionTime: deadline(6), InitialBalance: number(9), Balance: number(9)},
					{CreationHeight: 12, CompletionTime: deadline(0), InitialBalance: number(3), Balance: number(3)},
				}[:count],
			}
			m := staking.MsgCancelUnbondingDelegation{
				DelegatorAddress: owner.String(), ValidatorAddress: val.String(), CreationHeight: q.height,
				Amount: sdk.NewCoin(staking.DefaultParams().BondDenom, number(q.amount)),
			}
			entries, err := cancel(q, v, u, m)
			var result []string
			if err != nil {
				switch {
				case strings.Contains(err.Error(), "entry is not found"):
					result = []string{"missing"}
				case strings.Contains(err.Error(), "amount is greater"):
					result = []string{"insufficient"}
				case strings.Contains(err.Error(), "already processed"):
					result = []string{"completed"}
				default:
					panic(err)
				}
			} else {
				for _, e := range entries {
					result = append(result, fmt.Sprintf("%d:%d:%s:%s", e.CreationHeight, e.CompletionTime.Nanosecond(), e.InitialBalance, e.Balance))
				}
				if len(entries) == 0 {
					result = []string{"removed"}
				}
			}
			fmt.Printf("%d\t%d\t%d\t%d\t%s\n", count, q.height, q.nanos, q.amount, strings.Join(result, ","))
		}
	}
}

func deadline(nanos int64) time.Time { return time.Unix(1720000000, nanos).UTC() }

// Track only history accesses. Params and last validator powers use other
// stores or prefixes, depending on the release.
func (m memory) note(action string, key []byte) {
	if m.power != nil && m.power.active && action == "del" && key[0] == 0x11 {
		m.power.removed = append(m.power.removed, fmt.Sprint(key[2]))
	}
	m.traceCompletion(action, key)
	if m.removals != nil && (action == "set" || action == "del") {
		*m.removals = append(*m.removals, fmt.Sprintf("%s:%x", action, key))
	}
	if m.commissionReads != nil && action == "get" && (bytes.Equal(key, []byte{0x51}) || bytes.HasSuffix(key, []byte("/MinCommissionRate"))) {
		(*m.commissionReads)++
	}
	if m.checks != nil && *m.checks != nil && action == "get" {
		var operation string
		switch {
		case bytes.Equal(key, staking.GetValidatorKey(val)):
			operation = "source"
		case bytes.Equal(key, staking.GetValidatorKey(destination)):
			operation = "destination"
		case bytes.Equal(key, staking.GetREDKey(owner, val, destination)):
			operation = "record"
		case bytes.Equal(key, []byte{0x51}) || bytes.HasSuffix(key, []byte("/MaxEntries")):
			operation = "limit"
		case bytes.Equal(key, staking.GetDelegationKey(owner, val)):
			// Unbond has begun. The prerequisite checks are complete.
			return
		default:
			panic(fmt.Sprintf("unexpected prerequisite read %x", key))
		}
		*m.checks = append(*m.checks, operation)
	}
	if m.mutations != nil && (action == "set" || action == "del") {
		*m.mutations = append(*m.mutations, fmt.Sprintf("%s:%x", action, key))
	}
	// Observe parameter reads after setup or the final source lookup.
	if m.readTime != nil && action == "get" {
		if bytes.Equal(key, staking.GetValidatorKey(val)) {
			*m.readTime = false
		}
		if bytes.Equal(key, []byte{0x51}) || bytes.HasSuffix(key, []byte("/UnbondingTime")) || bytes.HasSuffix(key, []byte("/MaxEntries")) {
			*m.readTime = true
		}
	}
	if m.trace != nil && bytes.HasPrefix(key, staking.HistoricalInfoKey) {
		*m.trace = append(*m.trace, fmt.Sprintf("%s:%x", action, key))
	}
}

func (i *powers) Valid() bool { return i.pos < len(i.keys) }
func (i *powers) Next()       { i.pos++ }
func (i *powers) Key() []byte { return i.keys[i.pos] }
func (i *powers) Value() []byte {
	if i.values != nil {
		return i.values[string(i.Key())]
	}
	return []byte{1}
}
func (i *powers) Error() error { return nil }
func (i *powers) Close() error { return nil }

func (m memory) last(start, end []byte) *powers {
	if m.slashWrites != nil && len(start) > 0 && (start[0] == 0x33 || start[0] == 0x35) {
		*m.slashWrites = append(*m.slashWrites, fmt.Sprintf("%x", start[0]))
		return m.ranked(start, end, false)
	}
	if m.power != nil {
		return m.ranked(start, end, false)
	}
	if m.bounds != nil {
		*m.bounds = append(*m.bounds, fmt.Sprintf("%x\t%x", start, end))
	}
	if m.checks != nil && *m.checks != nil {
		prefix := staking.GetREDsByDelToValDstIndexKey(owner, val)
		if !bytes.Equal(start, prefix) || !bytes.Equal(end, prefixEnd(prefix)) {
			panic("wrong receiving index range")
		}
		*m.checks = append(*m.checks, "receiving")
	}
	i := &powers{}
	if m.completion != nil {
		i.values = m.data
	}
	for _, k := range m.keys {
		if bytes.Compare(k, start) < 0 || bytes.Compare(k, end) >= 0 {
			panic("unexpected index range")
		}
		i.keys = append(i.keys, k)
	}
	return i
}

func must(err error) {
	if err != nil {
		panic(err)
	}
}

func history() {
	for _, q := range []struct {
		height int64
		keep   uint32
		prior  []int64
	}{
		{12, 10, []int64{1, 2, 3}}, {12, 10, []int64{0, 2, 3}},
		{12, 10, []int64{1, 3}}, {12, 2, []int64{3, 6, 7, 8, 9, 10, 11}},
		{3, 3, []int64{0}}, {3, 4, nil}, {12, 0, []int64{11}},
		{12, 0, []int64{10, 11, 12}}, {1<<40 + 1, 1, []int64{1 << 40}},
	} {
		m := memory{data: make(map[string][]byte)}
		var ranks []string
		var validators []staking.Validator
		for index, power := range []int64{3, 7, 3, 7, 1} {
			op := sdk.ValAddress(bytes.Repeat([]byte{byte(index + 1)}, 20))
			m.keys = append(m.keys, staking.GetLastValidatorPowerKey(op))
			pub := &ed25519.PubKey{Key: bytes.Repeat([]byte{byte(10 + index)}, 32)}
			key, err := codectypes.NewAnyWithValue(pub)
			must(err)
			v := staking.Validator{OperatorAddress: op.String(), ConsensusPubkey: key, Status: staking.Bonded,
				Tokens: number(power*1000000 + int64(index)), DelegatorShares: decimal("1")}
			validators = append(validators, v)
			ranks = append(ranks, fmt.Sprintf("%d:%x", power, []byte(pub.Address())))
		}
		old, err := (&staking.HistoricalInfo{}).Marshal()
		must(err)
		var existing []string
		for _, h := range q.prior {
			m.data[string(staking.GetHistoricalInfoKey(h))] = old
			existing = append(existing, fmt.Sprint(h))
		}
		var trace []string
		m.trace = &trace
		m.track(q.height, q.keep, validators)
		var ordered []string
		if raw, ok := m.data[string(staking.GetHistoricalInfoKey(q.height))]; ok {
			var info staking.HistoricalInfo
			must(info.Unmarshal(raw))
			for _, v := range info.Valset {
				for i, candidate := range validators {
					if v.OperatorAddress == candidate.OperatorAddress {
						ordered = append(ordered, fmt.Sprint(i))
					}
				}
			}
		}
		fmt.Printf("%d\t%d\t%s\t%s\t%s\t%s\n", q.height, q.keep, strings.Join(existing, ","), strings.Join(trace, ","), strings.Join(ordered, ","), strings.Join(ranks, ","))
	}
}

// StakeAuthorization.Accept charges in list order. Observe the SDK's
// decision and meter directly for every allow/deny and limit combination.
func stakeGrants() {
	val := "candidate"
	coin := func(denom string, n int64) *sdk.Coin { v := sdk.NewInt64Coin(denom, n); return &v }
	for _, policy := range []string{"allow", "deny"} {
		for _, members := range [][]string{nil, {"candidate", "later"}, {"other", "candidate", "later"}, {"other", "other", "candidate"}, {"other", "later"}} {
			for _, max := range []*sdk.Coin{nil, coin("uatom", 8), coin("uatom", 9), coin("uatom", 7), coin("uosmo", 8)} {
				ctx := sdk.Context{}.WithGasMeter(meter())
				grant := staking.StakeAuthorization{MaxTokens: max, AuthorizationType: staking.AuthorizationType_AUTHORIZATION_TYPE_DELEGATE}
				list := &staking.StakeAuthorization_Validators{Address: members}
				if policy == "allow" {
					grant.Validators = &staking.StakeAuthorization_AllowList{AllowList: list}
				} else {
					grant.Validators = &staking.StakeAuthorization_DenyList{DenyList: list}
				}
				msg := &staking.MsgDelegate{ValidatorAddress: val, Amount: *coin("uatom", 8)}
				response, err := grant.Accept(ctx, msg)
				result := ""
				switch {
				case err != nil:
					if strings.Contains(err.Error(), "cannot delegate/undelegate") {
						result = "denied"
					} else {
						result = err.Error()
					}
				case !response.Accept:
					panic("unexpected refusal")
				case response.Delete:
					result = "delete"
				default:
					updated := response.Updated.(*staking.StakeAuthorization)
					if updated.AuthorizationType != grant.AuthorizationType || updated.Validators != grant.Validators {
						panic("changed authorization")
					}
					result = "rewrite"
					if updated.MaxTokens != nil {
						result = updated.MaxTokens.String()
					}
				}
				denom, amount := "", ""
				if max != nil {
					denom = max.Denom
					amount = max.Amount.String()
				}
				fmt.Printf("%s\t%s\t%s\t%s\t%s\t%d\n", policy, strings.Join(members, ","), denom, amount, result, ctx.GasMeter().GasConsumed())
			}
		}
	}
}

// Check every accepted time spelling against the keeper's actual parser.
// Maturity compares instants, even if the stored spelling differs.
func timeRows() {
	deadline := time.Date(2000, 2, 29, 9, 4, 5, 6, time.UTC)
	check := func(input string) {
		parsed, err := sdk.ParseTimeBytes([]byte(input))
		if err != nil {
			fmt.Printf("%s\t-\tfalse\n", input)
			return
		}
		key := staking.GetValidatorQueueKey(deadline, 42)
		key = append(key[:1], sdk.Uint64ToBigEndian(uint64(len(input)))...)
		key = append(key, input...)
		key = append(key, sdk.Uint64ToBigEndian(42)...)
		queued, h, err := staking.ParseValidatorQueueKey(key)
		if err != nil || h != 42 || !queued.Equal(parsed) {
			panic("invalid validator queue timestamp")
		}
		fmt.Printf("%s\t%s\t%t\n", input, sdk.FormatTimeBytes(parsed), !queued.After(deadline))
	}
	for _, hour := range []string{"0", "00", "8", "08", "9", "09", "10", "23", "24", "009"} {
		for _, sep := range []string{".", ","} {
			for _, ns := range []string{"000000006", "000000007"} {
				check("2000-02-29T" + hour + ":04:05" + sep + ns)
			}
		}
	}
	for _, input := range []string{
		"1900-02-29T9:04:05.000000006", "2000-02-29T:04:05.000000006",
		"2000-02-29T9:4:05.000000006", "2000-02-29T9:04:5,000000006",
		"2000-02-29T9:04:05,00000006", "2000-02-29T9:04:05,0000000060",
		"2000-02-29T9:04:05:000000006", "2000-02-29T9:04:05,000000006Z",
		// The fixed layout feeds nine bytes to time.atoi, including a sign.
		"2000-02-29T09:04:05.+00000006", "2000-02-29T9:04:05,+00000007",
		"2000-02-29T09:04:05.-00000000", "2000-02-29T9:04:05,-00000001",
		"2000-02-29T09:04:05.+0000006", "2000-02-29T9:04:05.+000000006",
	} {
		check(input)
	}
}

func makeValidator(op sdk.ValAddress, phase staking.BondStatus) staking.Validator {
	pub, err := codectypes.NewAnyWithValue(&ed25519.PubKey{Key: bytes.Repeat([]byte{op[0] + 1}, 32)})
	must(err)
	return staking.Validator{
		OperatorAddress: op.String(), ConsensusPubkey: pub, Status: phase, MinSelfDelegation: number(1),
		UnbondingTime: deadline(24), UnbondingHeight: 7,
		Tokens: number(2), DelegatorShares: decimal("2"),
	}
}

var destination = sdk.ValAddress(bytes.Repeat([]byte{3}, 20))

type precondition struct {
	name                                         string
	same, haveSource, haveDestination, receiving bool
	entries                                      int
}

// The missing delegation deliberately stops Unbond at its first read.
// Reaching it means every BeginRedelegation prerequisite passed.
func prerequisites() {
	for _, q := range []precondition{
		{name: "self", same: true},
		{name: "both-absent"},
		{name: "missing-destination", haveSource: true},
		{name: "missing-source", haveDestination: true},
		{name: "receiving", haveSource: true, haveDestination: true, receiving: true, entries: 2},
		{name: "full", haveSource: true, haveDestination: true, entries: 2},
		{name: "over", haveSource: true, haveDestination: true, entries: 3},
		{name: "existing", haveSource: true, haveDestination: true, entries: 1},
		{name: "new", haveSource: true, haveDestination: true},
	} {
		var reads []string
		m := memory{data: make(map[string][]byte), checks: &reads}
		if q.receiving {
			m.keys = [][]byte{staking.GetREDByValDstIndexKey(owner, destination, val)}
		}
		err := m.checkMove(q)
		var code uint32
		if !errors.Is(err, staking.ErrNoDelegatorForAddress) {
			var sdkError interface{ ABCICode() uint32 }
			if !errors.As(err, &sdkError) {
				panic(fmt.Sprintf("unexpected check result %v", err))
			}
			code = sdkError.ABCICode()
		}
		if len(reads) == 0 {
			reads = []string{"-"}
		}
		fmt.Printf("%s\t%d\t%s\n", q.name, code, strings.Join(reads, ","))
	}
}

// BeginRedelegation first removes the source shares, then re-reads the
// validator to decide when to complete. Only an unbonded validator with
// no remaining shares is removed by Unbond.
func redelegations() {
	for _, phase := range []staking.BondStatus{staking.Bonded, staking.Unbonding, staking.Unbonded} {
		for _, shares := range []string{"1", "2"} {
			dst := sdk.ValAddress(bytes.Repeat([]byte{3}, 20))
			d := staking.Delegation{DelegatorAddress: owner.String(), ValidatorAddress: val.String(), Shares: decimal("2")}
			var params bool
			completion, height, err := moveShares(makeValidator(val, phase), makeValidator(dst, phase), d, dst, shares, &params)
			result := completion.Format(time.RFC3339Nano)
			if err != nil {
				if !errors.Is(err, staking.ErrNoValidatorFound) {
					panic(err)
				}
				result = "missing"
			}
			fmt.Printf("%s\t%s\t%t\t%s\t%d\n", phase, shares, params, result, height)
		}
	}
}

// Set and remove records using independent account and operator addresses.
// Mixed lengths make a swapped or missing length prefix visible.
func recordRows() {
	for _, lengths := range [][3]int{{20, 20, 20}, {32, 20, 20}, {20, 32, 20}, {32, 20, 32}} {
		del := sdk.AccAddress(bytes.Repeat([]byte{1}, lengths[0])).String()
		src := sdk.ValAddress(bytes.Repeat([]byte{2}, lengths[1])).String()
		dst := sdk.ValAddress(bytes.Repeat([]byte{3}, lengths[2])).String()
		ubd := staking.UnbondingDelegation{DelegatorAddress: del, ValidatorAddress: src}
		red := staking.Redelegation{DelegatorAddress: del, ValidatorSrcAddress: src, ValidatorDstAddress: dst}
		var trace []string
		m := memory{data: make(map[string][]byte), mutations: &trace}
		m.changeRecords(ubd, red)
		if len(m.data) != 0 {
			panic("orphaned staking record")
		}
		fmt.Printf("%d\t%d\t%d\t%s\n", lengths[0], lengths[1], lengths[2], strings.Join(trace, ","))
	}
}

func delegationRows() {
	for _, size := range []int{20, 32} {
		for _, opSize := range []int{20, 32} {
			record := staking.Delegation{
				DelegatorAddress: sdk.AccAddress(bytes.Repeat([]byte{1}, size)).String(),
				ValidatorAddress: sdk.ValAddress(bytes.Repeat([]byte{2}, opSize)).String(),
				Shares:           decimal("2"),
			}
			var trace []string
			m := memory{data: make(map[string][]byte), mutations: &trace}
			m.changeDelegation(record)
			if len(m.data) != 0 {
				panic("orphaned delegation")
			}
			fmt.Printf("%d\t%d\t%s\n", size, opSize, strings.Join(trace, ","))
		}
	}
}

// Only the SDK staking keeper decides whether a bank call is needed.
// Record the module names before balances or chain-specific hooks apply.
type poolBank struct {
	staking.BankKeeper
	call string
}

func (b *poolBank) transfer(from, to string, coins sdk.Coins) error {
	if b.call != "" || len(coins) != 1 || !coins[0].Amount.Equal(number(1)) || coins[0].Denom != staking.DefaultParams().BondDenom {
		panic("unexpected bank call")
	}
	b.call = from + ">" + to
	return nil
}

func (b *poolBank) SendCoinsFromModuleToModule(_ bankContext, from, to string, coins sdk.Coins) error {
	return b.transfer(from, to, coins)
}

func (b *poolBank) DelegateCoinsFromAccountToModule(_ bankContext, sender sdk.AccAddress, to string, coins sdk.Coins) error {
	if !sender.Equals(owner) {
		panic("unexpected delegator")
	}
	return b.transfer("account", to, coins)
}

func poolCase(from, to staking.BondStatus, account bool) (result string) {
	b := &poolBank{}
	defer func() {
		if r := recover(); r != nil {
			switch r {
			case "delegation token source cannot be bonded", "invalid validator status", "unknown token source bond status":
				if b.call != "" {
					panic("sent before rejecting status")
				}
				result = "error:" + r.(string)
			default:
				panic(r)
			}
		}
	}()
	k, ctx := delegationKeeper(b, nil)
	_, err := k.Delegate(ctx, owner, number(1), from, makeValidator(val, to), account)
	must(err)
	if b.call == "" {
		return "stay"
	}
	return b.call
}

func poolRows() {
	for _, account := range []bool{false, true} {
		for from := staking.BondStatus(0); from <= staking.Bonded; from++ {
			for to := staking.BondStatus(0); to <= staking.Bonded; to++ {
				fmt.Printf("%d\t%d\t%t\t%s\n", int(from), int(to), account, poolCase(from, to, account))
			}
		}
	}
}

// Read the actual ranges the keeper requests, including the byte just
// beyond a record at the cutoff and the validator height suffix.
func queueBounds() {
	for i, h := range []int64{0, 1, 255, 256, 1<<32 + 1, 1<<63 - 1} {
		instant := []time.Time{
			{}, time.Unix(0, 0), deadline(1), deadline(999999999),
			deadline(123456789).In(time.FixedZone("offset", -7*3600)),
			time.Date(9999, 12, 31, 23, 59, 59, 999999999, time.UTC),
		}[i]
		var ranges []string
		memory{bounds: &ranges}.observeQueues(instant, h)
		if len(ranges) != 3 {
			panic("unexpected queue range count")
		}
		for index, name := range []string{"unbonding", "redelegation", "validator"} {
			fmt.Printf("%s\t%s\t%d\t%s\n", name, sdk.FormatTimeBytes(instant), h, ranges[index])
		}
	}
}

// Run Unbond with one share removed and inspect the updated validator.
// The final two fractions differ by a single atom at decimal precision.
func selfDelegation() {
	for _, q := range []struct {
		tokens            int64
		supply, remaining string
		minimum           int64
	}{
		{10, "10", "0", 1}, {10, "10", "1", 1}, {10, "10", "2", 3},
		{7, "10", "4.2", 3}, {7, "10", "4.3", 3},
		{2, "6", "2.999999999999999998", 1}, {2, "6", "2.999999999999999999", 1},
	} {
		for _, self := range []bool{false, true} {
			for _, jailed := range []bool{false, true} {
				op := val
				if self {
					op = operator
				}
				v := makeValidator(op, staking.Bonded)
				v.Tokens = number(q.tokens)
				v.DelegatorShares = decimal(q.supply)
				v.MinSelfDelegation = number(q.minimum)
				v.Jailed = jailed
				d := staking.Delegation{DelegatorAddress: owner.String(), ValidatorAddress: op.String(), Shares: decimal(q.remaining).Add(decimal("1"))}
				updated, ok := afterUnbond(op, v, d, "1")
				if !ok {
					panic("missing self-delegation validator")
				}
				after := updated.Jailed
				fmt.Printf("%d\t%s\t%s\t%d\t%t\t%t\t%t\n", q.tokens, q.supply, q.remaining, q.minimum, self, jailed, after)
			}
		}
	}
}

// A missing record and a stored empty record differ on the oldest SDK.
// Use positive limits accepted by the parameter setter on every release.
func unbondingLimit() {
	for _, limit := range []uint32{2, 1} {
		for _, count := range []int{-1, 0, 1, 2, 3} {
			var record *staking.UnbondingDelegation
			if count >= 0 {
				record = &staking.UnbondingDelegation{DelegatorAddress: owner.String(), ValidatorAddress: val.String()}
				for i := 0; i < count; i++ {
					record.Entries = append(record.Entries, staking.UnbondingDelegationEntry{
						CreationHeight: int64(i + 1), CompletionTime: deadline(int64(i)),
						InitialBalance: number(1), Balance: number(1),
					})
				}
			}
			full, read := checkUnbondingLimit(record, limit)
			fmt.Printf("%d\t%d\t%t\t%t\n", count, limit, full, read)
		}
	}
}

// Exercise the staking types and keeper rather than the transaction decoder.
func commissions() {
	for _, args := range [][3]string{
		{"0", "0", "0"},
		{"1", "1", "1"},
		{"0.1", "0.9", "0.02"},
		{"-1", "-1", "-1"},
		{"-1", "1.000000000000000001", "0"},
		{"-0.01", "0.2", "-1"},
		{"0.200000000000000001", "0.2", "-1"},
		{"0.1", "0.2", "-0.1"},
		{"0.1", "0.2", "0.200000000000000001"},
		{"0.1", "0.2", "0.2"},
	} {
		r := staking.CommissionRates{Rate: decimal(args[0]), MaxRate: decimal(args[1]), MaxChangeRate: decimal(args[2])}
		fmt.Printf("%s\t%s\t%s\t-\t0\t0\t%v\n", args[0], args[1], args[2], r.Validate())
	}

	const day = 24 * time.Hour
	for _, q := range []struct {
		rate    string
		elapsed time.Duration
	}{
		{"-0.1", -1},
		{"0.1", 0},
		{"-0.1", day - 1},
		{"0.1", day - 1},
		{"-0.1", day},
		{"0.300000000000000001", day},
		{"0.150000000000000001", day},
		{"0.15", day},
		{"0.1", day + 1},
		{"0.04", day},
		{"0.039999999999999999", day},
		{"0", 2 * day},
	} {
		var reads int
		k, ctx := commissionKeeper(&reads)
		r := staking.CommissionRates{Rate: decimal("0.1"), MaxRate: decimal("0.3"), MaxChangeRate: decimal("0.05")}
		v := staking.Validator{Commission: staking.Commission{CommissionRates: r, UpdateTime: ctx.BlockTime().Add(-q.elapsed)}}
		reads = 0
		next, err := k.UpdateValidatorCommission(ctx, v, decimal(q.rate))
		if err == nil && (!next.Rate.Equal(decimal(q.rate)) || !next.UpdateTime.Equal(ctx.BlockTime())) {
			panic("unexpected validator commission")
		}
		fmt.Printf("0.1\t0.3\t0.05\t%s\t%d\t%d\t%v\n", q.rate, q.elapsed, reads, err)
	}
}

// Queue fixtures use distinct operator keys with the same deadline.
func queueAddress(i int) sdk.ValAddress { return bytes.Repeat([]byte{byte(i + 1)}, 20) }
func queuedValidator(i int, kind rune) staking.Validator {
	v := makeValidator(queueAddress(i), staking.Unbonding)
	if kind == 'z' {
		v.Tokens = number(0)
		v.DelegatorShares = decimal("0")
	}
	return v
}

func (m memory) traceCompletion(action string, key []byte) {
	if action == "get" || m.completion == nil || *m.completion == nil {
		return
	}
	var step string
	switch key[0] {
	case 0x21:
		step = fmt.Sprintf("%s-v%d", action, key[len(key)-1])
	case 0x22, 0x23:
		// Index cleanup is internal to RemoveValidator.
		return
	case 0x38:
		step = fmt.Sprintf("%s-id%d", action, binary.BigEndian.Uint64(key[1:]))
	case 0x43:
		step = action + "-queue"
	default:
		panic(fmt.Sprintf("%s: unexpected completion key %x", action, key))
	}
	*m.completion = append(*m.completion, step)
}

func completions() {
	// Plain, indexed, held and zero-share validators. The legacy
	// protobuf lacks holds and IDs, so h and i are plain there.
	for _, batch := range []string{"", "p", "i", "z", "h", "pp", "hi", "ih", "hh", "hipzh"} {
		key := staking.GetValidatorQueueKey(deadline(24), 7)
		var trace []string
		m := memory{keys: [][]byte{key}, data: map[string][]byte{}, completion: &trace}
		m.finishQueue(batch)
		var left []string
		if raw, ok := m.data[string(key)]; ok {
			var stored staking.ValAddresses
			must(stored.Unmarshal(raw))
			for _, addr := range stored.Addresses {
				raw, err := sdk.ValAddressFromBech32(addr)
				must(err)
				left = append(left, fmt.Sprint(raw[0]))
			}
		}
		fmt.Printf("%s\t[%s]\t[%s]\n", batch, strings.Join(trace, ","), strings.Join(left, ","))
	}
}

// SDK v0.46 panics on an invalid removal, later releases return an error.
// Compare the cause and record exactly the keys touched by the real keeper.
func removeStatus(m memory, v staking.Validator, op sdk.ValAddress, present bool) (status string) {
	defer func() {
		if cause := recover(); cause != nil {
			status = fmt.Sprint(cause)
		}
	}()
	if err := m.removeValidator(v, op, present); err != nil {
		return err.Error()
	}
	return "ok"
}

func removals() {
	for i, test := range []struct {
		status  staking.BondStatus
		tokens  int64
		present bool
	}{
		{staking.Unbonded, 0, false},
		{staking.Bonded, 0, true},
		{staking.Unbonding, 0, true},
		{staking.Unbonding, 1, true},
		{staking.Unbonded, 1, true},
		{staking.Unbonded, 1_000_000, true},
		{staking.Unbonded, 0, true},
		{staking.Unbonded, 0, true},
	} {
		op := queueAddress(i)
		if i == 7 {
			op[0] = 255
			op[19] = 0
		}
		v := makeValidator(op, test.status)
		v.Tokens = number(test.tokens)
		v.DelegatorShares = decimal("0")
		cons, err := v.GetConsAddr()
		must(err)
		var writes []string
		m := memory{data: map[string][]byte{}, removals: &writes}
		got := removeStatus(m, v, op, test.present)
		if got != "ok" {
			matched := false
			for _, cause := range []string{"cannot call RemoveValidator on bonded or unbonding validators", "attempting to remove a validator which still contains tokens"} {
				if strings.Contains(got, cause) {
					got = cause
					matched = true
					break
				}
			}
			if !matched {
				panic(got)
			}
		}
		fmt.Printf("%x\t%x\t%t\t%d\t%d\t%s\t[%s]\t%x\t%x\n", []byte(op), []byte(cons), test.present, test.status, test.tokens, got, strings.Join(writes, ","), slashing.ValidatorSigningInfoKey(cons), slashing.AddrPubkeyRelationKey(cons))
	}
}

// Exercise the final stake charge at the infraction height, independently
// of the keeper's historical unbonding and redelegation scans.
type slashTrace struct {
	writes []string
	staking.BankKeeper
	staking.StakingHooks
	modified               bool
	fraction, pool, amount string
}

func (t *slashTrace) BeforeValidatorModified(_ bankContext, _ sdk.ValAddress) error {
	if t.modified {
		panic("duplicate modification")
	}
	t.modified = true
	return nil
}

func (t *slashTrace) BeforeValidatorSlashed(_ bankContext, _ sdk.ValAddress, fraction slashDecimal) error {
	if !t.modified || t.fraction != "" {
		panic("unexpected slash hook")
	}
	t.fraction = fraction.String()
	return nil
}

func (t *slashTrace) BurnCoins(_ bankContext, pool string, coins sdk.Coins) error {
	if t.pool != "" || len(coins) != 1 || coins[0].Denom != staking.DefaultParams().BondDenom {
		panic("unexpected burn")
	}
	t.pool = pool
	t.amount = coins[0].Amount.String()
	return nil
}

func slashes() {
	for _, status := range []staking.BondStatus{staking.Bonded, staking.Unbonding} {
		for _, test := range []struct {
			tokens, power int64
			factor        string
		}{
			{0, 1, "0.5"}, {1, 0, "1"}, {1, 1, "0"},
			{1000000, 1, "0.000000999999999999"}, {1000000, 1, "0.000001"},
			{3, 1, "0.000001"}, {7, 1, "0.000002"},
			{1, 1, "1"}, {5000000, 5, "0.01"}, {5000000, 7, "1"},
			{2000000000, 33, "0.123456789123456789"},
			{9000000000000000000, 777777, "0.000000123456789123"},
		} {
			t := new(slashTrace)
			v := makeValidator(operator, status)
			v.Tokens = number(test.tokens)
			burned := applySlash(t, v, test.power, decimal(test.factor))
			if !t.modified || t.amount != "" && t.amount != burned {
				panic("inconsistent keeper result")
			}
			if t.pool == "" {
				t.pool = "-"
			}
			fmt.Printf("%d\t%d\t%d\t%s\t%s\t%s\t%s\n", status, test.tokens, test.power, test.factor, burned, t.fraction, t.pool)
		}
	}
}

func amounts(u staking.UnbondingDelegation) string {
	var s []string
	for _, e := range u.Entries {
		s = append(s, e.Balance.String())
	}
	return strings.Join(s, ",")
}

// The second entry finishes exactly at block time. The last has already
// lost its whole balance and still contributes to the assessed charge.
func unbondingSlashes() {
	for _, held := range []bool{false, true} {
		for _, height := range []int64{6, 7, 8, 9, 10} {
			for _, factor := range []string{"0", "0.01", "0.333333333333333333", "0.7", "1"} {
				t := new(slashTrace)
				u := staking.UnbondingDelegation{
					DelegatorAddress: owner.String(), ValidatorAddress: operator.String(),
					Entries: []staking.UnbondingDelegationEntry{
						{CreationHeight: 6, CompletionTime: deadline(4), InitialBalance: number(100), Balance: number(31)},
						{CreationHeight: 7, CompletionTime: deadline(5), InitialBalance: number(40), Balance: number(40)},
						{CreationHeight: 8, CompletionTime: deadline(6), InitialBalance: number(103), Balance: number(5)},
						{CreationHeight: 8, CompletionTime: deadline(7), InitialBalance: number(15), Balance: number(14)},
						{CreationHeight: 9, CompletionTime: deadline(6), InitialBalance: number(63), Balance: number(0)},
					},
				}
				total := applyUnbondingSlash(t, u, height, decimal(factor), held)
				if t.amount == "" {
					t.amount = "0"
				} else if t.pool != staking.NotBondedPoolName {
					panic("wrong burn pool")
				}
				fmt.Printf("%t\t%d\t%s\t%s\t%s\t%s\t[%s]\n", held, height, factor, total, t.amount, amounts(u), strings.Join(t.writes, ";"))
			}
		}
	}
}

// Unbond removes a validator only after its final share is gone and its
// status is already unbonded. Observe the stored record after the call.
func lastShare() {
	for _, phase := range []staking.BondStatus{staking.Unbonded, staking.Unbonding, staking.Bonded} {
		for _, jailed := range []bool{false, true} {
			for _, amount := range []string{"1", "1.999999999999999999", "2"} {
				v := makeValidator(val, phase)
				v.Jailed = jailed
				d := staking.Delegation{DelegatorAddress: owner.String(), ValidatorAddress: val.String(), Shares: v.DelegatorShares}
				after, found := afterUnbond(val, v, d, amount)
				expected := v.DelegatorShares.Sub(decimal(amount))
				if found && !after.DelegatorShares.Equal(expected) {
					panic("wrong remaining shares")
				}
				fmt.Printf("%d\t%t\t%s\t%t\n", phase, jailed, amount, !found)
			}
		}
	}
}

// The modern keeper first charges the destination's pending withdrawals.
// It may still unbond all calculated shares after a partial debit.
type redelegationTrace struct {
	staking.BankKeeper
	writes, burns []string
}

func (t *redelegationTrace) BurnCoins(_ bankContext, pool string, coins sdk.Coins) error {
	if len(coins) != 1 || coins[0].Denom != staking.DefaultParams().BondDenom {
		panic("unexpected redelegation burn")
	}
	t.burns = append(t.burns, pool+":"+coins[0].Amount.String())
	return nil
}

func redelegationSlashes() {
	for _, phase := range []staking.BondStatus{staking.Bonded, staking.Unbonding, staking.Unbonded} {
		for _, held := range []bool{false, true} {
			for _, q := range []struct {
				height            int64
				delegated, factor string
			}{
				{6, "12", "0"}, {6, "12", "0.01"}, {6, "12", "0.333333333333333333"}, {6, "12", "0.5"},
				{7, "12", "0.7"}, {8, "12", "1"}, {9, "12", "1"}, {6, "1.5", "1"}, {6, "0", "1"},
			} {
				t := new(redelegationTrace)
				dst := makeValidator(val, phase)
				dst.Tokens = number(23)
				dst.DelegatorShares = decimal("20")
				d := staking.Delegation{DelegatorAddress: owner.String(), ValidatorAddress: val.String(), Shares: decimal(q.delegated)}
				r := staking.Redelegation{
					DelegatorAddress: owner.String(), ValidatorSrcAddress: operator.String(), ValidatorDstAddress: val.String(),
					Entries: []staking.RedelegationEntry{
						{CreationHeight: 6, CompletionTime: deadline(5), InitialBalance: number(10), SharesDst: decimal("4")},
						{CreationHeight: 7, CompletionTime: deadline(6), InitialBalance: number(13), SharesDst: decimal("7.5")},
						{CreationHeight: 8, CompletionTime: deadline(7), InitialBalance: number(1), SharesDst: decimal("0.5")},
					},
				}
				u := staking.UnbondingDelegation{
					DelegatorAddress: owner.String(), ValidatorAddress: val.String(),
					Entries: []staking.UnbondingDelegationEntry{
						{CreationHeight: 6, CompletionTime: deadline(6), InitialBalance: number(6), Balance: number(3)},
						{CreationHeight: 7, CompletionTime: deadline(5), InitialBalance: number(2), Balance: number(2)},
						{CreationHeight: 8, CompletionTime: deadline(7), InitialBalance: number(3), Balance: number(1)},
					},
				}
				assessed, after := applyRedelegationSlash(t, dst, d, r, u, q.height, decimal(q.factor), held)
				fmt.Printf("%d\t%t\t%d\t%s\t%s\t%s\t%s\t%s\t[%s]\t[%s]\n", phase, held, q.height, q.delegated, q.factor, assessed, after.Tokens.String(), after.DelegatorShares.String(), strings.Join(t.writes, ";"), strings.Join(t.burns, ";"))
			}
		}
	}
}

// DeleteValidatorQueue switched from matching stored strings to matching
// decoded bytes. Include repeated addresses, empty batches and decode errors.
func dequeue() {
	a, b := queueAddress(0).String(), queueAddress(1).String()
	upper := strings.ToUpper(a)
	for _, target := range []string{a, b, upper, "unknown"} {
		for _, batch := range [][]string{
			{}, {a}, {b, a, b, a}, {upper, b, a}, {b, "unknown", a}, {"unknown", b},
		} {
			v := staking.Validator{OperatorAddress: target, UnbondingTime: deadline(24), UnbondingHeight: 7}
			m := memory{data: make(map[string][]byte)}
			remaining, err := m.dequeue(v, batch)
			result := strings.Join(remaining, ",")
			if err != nil {
				result = "error"
			} else if (len(remaining) == 0) != (len(m.data) == 0) {
				panic("unexpected queue key after deletion")
			} else if len(remaining) == 0 {
				result = "delete"
			}
			fmt.Printf("%s\t%s\t%s\n", target, strings.Join(batch, ","), result)
		}
	}
}

// Query the actual staking keeper through x/slashing, including its
// missing-record errors. One unit of time here is a nanosecond.
func unjailCases() {
	pub := &ed25519.PubKey{Key: bytes.Repeat([]byte{0x24}, 32)}
	cons := sdk.ConsAddress(pub.Address())
	stamp := time.Unix(1750000000, 100).UTC()
	emit := func(held string, jailed bool, state string) {
		key, err := codectypes.NewAnyWithValue(pub)
		must(err)
		v := staking.Validator{OperatorAddress: operator.String(), ConsensusPubkey: key, Status: staking.Unbonded, Jailed: jailed,
			Tokens: number(100), DelegatorShares: decimal("3"), MinSelfDelegation: number(40)}
		d := staking.Delegation{DelegatorAddress: sdk.AccAddress(operator).String(), ValidatorAddress: operator.String()}
		if held != "-" {
			d.Shares = decimal(held)
		}
		var info *slashing.ValidatorSigningInfo
		if state != "none" {
			end := stamp.Add(map[string]time.Duration{"expired": -1, "future": 1, "tombstone": -1}[state])
			info = &slashing.ValidatorSigningInfo{Address: cons.String(), JailedUntil: end, Tombstoned: state == "tombstone"}
		}
		err = tryUnjail(v, d, held != "-", state != "missing", stamp, cons, info)
		space, code, _ := abciError(err, false)
		result := "ok"
		if err != nil {
			result = err.Error()
		}
		fmt.Printf("%s\t%t\t%s\t%s\t%d\t%s\n", held, jailed, state, space, code, result)
	}
	for _, held := range []string{"0", "1", "1.199999999999999999", "1.2", "1.5"} {
		for _, jailed := range []bool{false, true} {
			for _, state := range []string{"none", "expired", "equal", "future", "tombstone"} {
				emit(held, jailed, state)
			}
		}
	}
	emit("-", true, "none")
	emit("-", true, "missing")
}

// Exercise the message server as well as Commission.ValidateNewRate.
// The old validator permits any rate. Only the chain's ceiling and
// minimum can reject an otherwise valid proposal.
func editCases() {
	emit := func(label string, description staking.Description, rate string, minimum int64) {
		r := staking.CommissionRates{Rate: decimal("0.1"), MaxRate: decimal("1"), MaxChangeRate: decimal("1")}
		v := staking.Validator{
			OperatorAddress: operator.String(), Tokens: number(100), DelegatorShares: decimal("100"),
			MinSelfDelegation: number(1), Commission: staking.Commission{CommissionRates: r},
		}
		msg := staking.MsgEditValidator{ValidatorAddress: operator.String(), Description: description}
		if rate != "-" {
			proposed := decimal(rate)
			msg.CommissionRate = &proposed
		}
		if minimum != -2 {
			n := number(minimum)
			msg.MinSelfDelegation = &n
		}
		reads, err := tryEdit(v, msg)
		space, code, _ := abciError(err, false)
		result := "-"
		if err == nil {
			space = "-"
		} else {
			result = err.Error()
		}
		fmt.Printf("%s\t%s\t%d\t%d\t%s\t%d\t%s\n", label, rate, minimum, reads, space, code, result)
	}
	desc := staking.Description{Moniker: "updated"}
	for _, minimum := range []int64{-2, -1, 0, 1, 2, 100, 101} {
		emit("threshold", desc, "-", minimum)
		emit("threshold", desc, "0.10", minimum)
	}
	for _, rate := range []string{"-0.01", "0", "0.039999999999999999", "0.04", "0.25", "0.250000000000000001", "0.6", "0.600000000000000001", "1", "1.000000000000000001"} {
		emit("commission", desc, rate, 2)
	}
	emit("empty", staking.Description{}, "1.1", 0)
	emit("nonpositive", desc, "1.1", 0)
	emit("minimum", desc, "0.01", 1)
	emit("maximum", desc, "0.7", 101)
}

// The keeper iterates a validator prefix, then rebuilds each primary key
// from the empty secondary entry. Use asymmetric lengths to expose swaps.
func validatorIndexRows() {
	for _, lengths := range [][3]int{{20, 20, 20}, {32, 20, 20}, {20, 32, 20}, {32, 20, 32}, {1, 2, 3}, {33, 32, 21}} {
		del := sdk.AccAddress(bytes.Repeat([]byte{1}, lengths[0]))
		src := sdk.ValAddress(bytes.Repeat([]byte{2}, lengths[1]))
		dst := sdk.ValAddress(bytes.Repeat([]byte{3}, lengths[2]))
		emit := func(name string, prefix, index, primary []byte, reverse func([]byte) []byte) {
			if !bytes.HasPrefix(index, prefix) || !bytes.Equal(primary, reverse(index)) {
				panic("validator index did not resolve to its primary")
			}
			fmt.Printf("%s\t%x\t%x\t%x\n", name, prefix, index, reverse(index))
		}
		emit("unbonding", staking.GetUBDsByValIndexKey(src), staking.GetUBDByValIndexKey(del, src), staking.GetUBDKey(del, src), staking.GetUBDKeyFromValIndexKey)
		emit("outgoing", staking.GetREDsFromValSrcIndexKey(src), staking.GetREDByValSrcIndexKey(del, src, dst), staking.GetREDKey(del, src, dst), staking.GetREDKeyFromValSrcIndexKey)
		emit("incoming", staking.GetREDsToValDstIndexKey(dst), staking.GetREDByValDstIndexKey(del, src, dst), staking.GetREDKey(del, src, dst), staking.GetREDKeyFromValDstIndexKey)
	}
}

// No funds remain in the withdrawal or at the destination. Both original
// amounts can still reduce the charge assessed against the source.
func historicalCharges() {
	for _, height := range []int64{6, 7, 8, 9} {
		for _, power := range []int64{1, 2} {
			for _, factor := range []string{"0", "0.1", "0.333333333333333333", "1"} {
				t := new(slashTrace)
				src := makeValidator(operator, staking.Bonded)
				src.Tokens = number(1500000)
				u := staking.UnbondingDelegation{
					DelegatorAddress: owner.String(), ValidatorAddress: operator.String(),
					Entries: []staking.UnbondingDelegationEntry{
						{CreationHeight: 6, CompletionTime: deadline(6), InitialBalance: number(600001), Balance: number(0)},
					},
				}
				r := staking.Redelegation{
					DelegatorAddress: owner.String(), ValidatorSrcAddress: operator.String(), ValidatorDstAddress: val.String(),
					Entries: []staking.RedelegationEntry{
						{CreationHeight: 8, CompletionTime: deadline(7), InitialBalance: number(499999), SharesDst: decimal("10.5")},
					},
				}
				burned := historicalCharge(t, src, u, r, height, power, decimal(factor))
				if !t.modified || (t.amount != "" && t.amount != burned) {
					panic("inconsistent historical charge")
				}
				if t.fraction == "" {
					t.fraction = "-"
				}
				fmt.Printf("%d\t%d\t%s\t%s\t%s\t%s\n", height, power, factor, strings.Join(t.writes, ","), burned, t.fraction)
			}
		}
	}
}
