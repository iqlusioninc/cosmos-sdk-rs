// Compare classic ICS-04, ICS-07, ICS-20 and ICS-24 encodings.
package main

import (
	"encoding/json"
	"fmt"
	"math"
	"os"
	"strings"

	errorsmod "cosmossdk.io/errors"
	sdkmath "cosmossdk.io/math"
	sdk "github.com/cosmos/cosmos-sdk/types"

	transfer "github.com/cosmos/ibc-go/v8/modules/apps/transfer/types"
	client "github.com/cosmos/ibc-go/v8/modules/core/02-client/types"
	channel "github.com/cosmos/ibc-go/v8/modules/core/04-channel/types"
	host "github.com/cosmos/ibc-go/v8/modules/core/24-host"
	tm "github.com/cosmos/ibc-go/v8/modules/light-clients/07-tendermint"
)

func identifierRows() {
	// Keep the host validators distinct from client and channel sequence parsing.
	inputs := []string{
		"", "a", "ab", "abc", "a-01", "channel", "transfer", "channel-0",
		"07-tendermint-1", "connection-0", "wasm.juno1" + strings.Repeat("x", 58),
		"a01A._+-#[]<>", " ", "\u0085\u3000", "/", "foo/bar", "a:",
		"é", "channel-١", "transfer\n", "\x00x", "\xffa",
	}
	for _, length := range []int{9, 10, 64, 65, 128, 129} {
		inputs = append(inputs, strings.Repeat("x", length))
	}
	for _, id := range inputs {
		fmt.Printf("%x\t%t", id, host.IsValidID(id))
		for _, check := range []func(string) error{
			host.ClientIdentifierValidator, host.ConnectionIdentifierValidator,
			host.ChannelIdentifierValidator, host.PortIdentifierValidator,
		} {
			fmt.Print("\t")
			if err := check(id); err != nil {
				fmt.Printf("%x", err.Error())
			} else {
				fmt.Print("-")
			}
		}
		fmt.Println()
	}
}

func heightRows() {
	for _, raw := range []string{
		"0-0",
		"1-000000000000000000000000000000001",
		"003-044",
		"0-23",
		"42-0",
		"1-5",
		"18446744073709551615-18446744073709551615",
		"",
		"9",
		"--",
		"1-2-3",
		"-1-2",
		"x-1-2",
		"-",
		"-9",
		"+1-2",
		" 1-2",
		"0x10-1",
		"18446744073709551616-1",
		"1-",
		"2-+1",
		"2-1_2",
		"1-2\n",
		"1-٧",
		"5-18446744073709551616",
	} {
		h, err := client.ParseHeight(raw)
		result := h.String()
		if err != nil {
			switch {
			case strings.Contains(err.Error(), "expected height string format"):
				result = "format"
			case strings.Contains(err.Error(), "invalid revision number"):
				result = "revision"
			case strings.Contains(err.Error(), "invalid revision height"):
				result = "height"
			default:
				panic(err)
			}
		}
		fmt.Printf("%x\t%s\n", raw, result)
	}
}

func clientIdentifiers() {
	for _, raw := range []string{
		"09-localhost", "09-localhost-0", "07-tendermint-1", "07-tendermint-01",
		"x-0", "ab-2", "a-b-1", "a--b-1", "_-_", "0-0",
		"_-7", "A_b-01", "client-00000000000000000000", "test-18446744073709551615",
		"test-18446744073709551616", "test-99999999999999999999",
		"test-000000000000000000000", "test-1-2", "test--1", "-test-1",
		"test-+1", "test- 1", "test-", "-0", "07-tendermint",
		"", "client.id-1", "λ-2", "client-０", "08-wasm-42",
	} {
		name, n, err := client.ParseClientIdentifier(raw)
		status := "ok"
		if err != nil {
			status = err.Error()
		}
		fmt.Printf("%s\t%t\t%s\t%d\t%s\t%s\n", raw, client.IsClientIDFormat(raw), name, n, client.FormatClientIdentifier(name, n), status)
	}
}

func parsedRevision(raw string) (result string) {
	defer func() {
		if err := recover(); err != nil {
			result = fmt.Sprint(err)
		}
	}()
	return fmt.Sprint(client.ParseChainID(raw))
}

func revisionRows() {
	for _, raw := range []string{
		"", "celestia", "osmosis-1", "cosmoshub-4", "test-net-7",
		"a-0", "a-01", "a-+1", "a--1", "-3", "a-1-2", "a--b-1",
		"a-1\n", "a\nb-1", "a\rb-1", "a -3", "α-2", "a-２", "a-",
		"a-9223372036854775807", "a-9223372036854775808",
		"a-18446744073709551615", "a-18446744073709551616", "a-123456789012345678901234",
	} {
		fmt.Printf("x%x\t%t\tx%x", raw, client.IsRevisionFormat(raw), parsedRevision(raw))
		for _, target := range []uint64{0, 9, math.MaxInt64, 1 << 63, math.MaxUint64} {
			updated, err := client.SetRevisionNumber(raw, target)
			if err != nil {
				fmt.Print("\t-")
			} else {
				fmt.Printf("\tx%x", updated)
			}
		}
		fmt.Println()
	}
}

func main() {
	if len(os.Args) == 2 && os.Args[1] == "ack-decode" {
		acknowledgementDecodeRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "transfer-check" {
		transferCheckRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "denom-check" {
		denomCheckRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "ack-codec" {
		acknowledgementCodecRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "revisions" {
		revisionRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "client-ids" {
		clientIdentifiers()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "clients" {
		clientParamRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "basic" {
		packetBasicRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "acknowledgements" {
		acknowledgementRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "blocks" {
		blockRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "heights" {
		heightRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "delays" {
		delayRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "identifiers" {
		identifierRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "refund" {
		for _, raw := range traceInputs() {
			refund(raw, "channel-0")
			refund(raw, "08-wasm-1369")
		}
		refund("transfer/channel-8/transfer/channel-212/ucrbrus", "channel-8")
		refund("factory/issuer/umilkTIA", "channel-19774")
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "send" {
		for _, x := range []struct{ channel, path, base string }{
			{"channel-0", "", "uatom"},
			{"channel-19774", "", "factory/osmo1f5vfcph2dvfeqcqkhetwv75fda69z7e5c2dldm3kvgj23crkv6wqcn47a0/umilkTIA"},
			{"channel-0", "transfer/channel-0", "uatom"},
			{"channel-0", "transfer/channel-00", "uatom"},
			{"channel-0", "transfer/channel-01", "uatom"},
			{"channel-0", "other/channel-0", "uatom"},
			{"channel-0", "transfer/channel-0/transfer/channel-8", "factory/creator/t7s"},
			{"channel-8", "transfer/channel-0/transfer/channel-8", "uatom"},
			{"channel-0", "", "transfer/channel-0/uatom"},
			{"08-wasm-1369", "transfer/08-wasm-1369", "uosmo"},
			{"08-wasm-1369", "", "transfer/08-wasm-1369/ucoin"},
			{"channel-208", "transfer/channel-208", "uusdc"},
		} {
			full, returning := send(x.channel, x.path, x.base)
			escrow := "-"
			if !returning {
				escrow = fmt.Sprintf("%x", []byte(transfer.GetEscrowAddress("transfer", x.channel)))
			}
			fmt.Printf("%s\t%s\t%s\t%s\t%s\n", x.channel, x.path, x.base, full, escrow)
		}
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "pruning" {
		pruningRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "history" {
		historyRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "receive" {
		for _, raw := range traceInputs() {
			receive(raw, "channel-0", "channel-12")
			receive(raw, "08-wasm-1369", "channel-12")
		}
		receive("transfer/channel-8/transfer/channel-212/ucrbrus", "channel-8", "channel-122")
		receive("transfer/channel-0/transfer/channel-0/uatom", "channel-0", "channel-0")
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "prefix" {
		fmt.Printf("%x", transfer.DenomTraceKey)
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "hashes" {
		hashRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "destinations" {
		destinationRows()
		return
	}
	if len(os.Args) == 2 {
		switch os.Args[1] {
		case "packet-json":
			packetJSONRows(decodePacketJSON)
			return
		case "packet-module":
			packetJSONRows(modulePacket)
			return
		case "packet-struct":
			packetJSONRows(structPacket)
			return
		}
	}
	if len(os.Args) == 2 && os.Args[1] == "packets" {
		packetRows()
		return
	}
	if len(os.Args) == 2 && os.Args[1] == "traces" {
		traceRows()
		return
	}
	const id, port, ch = "07-tendermint-12", "transfer", "channel-141"
	const max = math.MaxUint64
	for i, v := range [][4]uint64{{0, 0, 0, 0}, {0, 1, 1, 1}, {4, 10, 1798466495198840600, 4667860}, {9, 0, 0, 10}, {1, max, max, 12345}, {max, max, max, max}} {
		put := func(name string, b []byte) { fmt.Printf("%d\t%s\t%x\n", i, name, b) }
		h := client.NewHeight(v[0], v[1])
		p := channel.Packet{TimeoutHeight: h, TimeoutTimestamp: v[2], Data: []byte{0, byte(i), 0xff}}
		put("packet", channel.CommitPacket(nil, p))
		put("ack", channel.CommitAcknowledgement(p.Data))
		put("client", host.FullClientStateKey(id))
		put("consensus", host.FullConsensusStateKey(id, h))
		put("connection", host.ConnectionKey("connection-7"))
		put("connections", host.ClientConnectionsKey(id))
		put("channel", host.ChannelKey(port, ch))
		put("nextSend", host.NextSequenceSendKey(port, ch))
		put("nextRecv", host.NextSequenceRecvKey(port, ch))
		put("nextAck", host.NextSequenceAckKey(port, ch))
		put("commitment", host.PacketCommitmentKey(port, ch, v[3]))
		put("ackKey", host.PacketAcknowledgementKey(port, ch, v[3]))
		put("receipt", host.PacketReceiptKey(port, ch, v[3]))
		put("processedTime", tm.ProcessedTimeKey(h))
		put("processedHeight", tm.ProcessedHeightKey(h))
		put("index", tm.IterationKey(h))
		denom := []string{"uosmo", "transfer/channel-0/uatom", "transfer/channel-7/transfer/channel-9/factory/a/token", "factory/a/b", "transfer/channel-10/ibc/AB", "transfer/channel-42/gamm/pool/8"}[i]
		d := transfer.ParseDenomTrace(denom)
		put("denom", []byte(d.IBCDenom()))
		put("denomHash", []byte(d.Hash()))
		put("escrow", []byte(transfer.GetEscrowAddress(port, ch)))
		put("total", transfer.TotalEscrowForDenomKey(d.IBCDenom()))
	}
}

// The same inputs exercise the two transfer path grammars. Keep the
// original base denomination intact, including slashes and empty parts.
func traceInputs() []string {
	denoms := []string{
		"", "/", "//", "uosmo", "gamm/pool/1", "factory/osmo1example/sub/denom",
		"transfer/channel-0", "transfer/channel-0/", "transfer/channel-0/uatom",
		"transfer/channel-0/transfer/channel-20", "transfer/channel-0/transfer/channel-20/",
		"transfer/channel-0/transfer/channel-11/gamm/pool/8",
		"transfer/channel-0/transfer/08-wasm-1369/0xabc",
		"transfer/08-wasm-1369/0xabc", "transfer/07-tendermint-17/uatom",
		"transfer/09-localhost/coin", "transfer/09-localhost-9/coin",
		"transfer/channel-0//abc", "/channel-0/coin", "transfer//coin",
		"transfer/channel-0/μcoin", "transfer/channel-0/工場/owner/name",
		"transfer/channel-0/transfer/channel-02/transfer/08-wasm-0001//test",
		"transfer/channel-0/transfer/channel-02/transfer/channel-9",
	}
	for _, id := range []string{
		"channel-1", "channel-00", "channel-18446744073709551615",
		"channel-18446744073709551616", "channel-000000000000000000000",
		"channel-+1", "channel--1", "channel-", "channel-١", "channel-1.0",
		"channel--a-1", "-abc-1", "abc--1", "a--b-1", "a_b-1", "_-000",
		"07-tendermint-18446744073709551615", "08-wasm-18446744073709551616",
		"wasm-0", "a-1", "a-b-1", "a.b-1", "é-1", "a+1-8", "09-localhost",
	} {
		denoms = append(denoms, "p/"+id+"/coin")
	}
	return denoms
}

func traceRows() {
	for _, raw := range traceInputs() {
		d := transfer.ParseDenomTrace(raw)
		fmt.Printf("%s\t%s\t%s\t%s\t%t\t%t\n", raw, d.BaseDenom, d.GetFullDenomPath(), d.IBCDenom(),
			transfer.ReceiverChainIsSource("transfer", "channel-0", raw),
			transfer.SenderChainIsSource("transfer", "channel-0", raw))
	}
}

// Compare packet commitments' input bytes with the JSON obtained by
// marshaling the struct directly, including empty fields and Go strings.
func packetRows() {
	emit := func(data transfer.FungibleTokenPacketData) {
		raw, err := json.Marshal(data)
		if err != nil {
			panic(err)
		}
		fmt.Printf("%x\t%x\t%x\t%x\t%x\t%x\t%x\n", data.Denom, data.Amount,
			data.Sender, data.Receiver, data.Memo, data.GetBytes(), raw)
	}
	for mask := 0; mask < 32; mask++ {
		fields := []string{"transfer/channel-3/factory/osmo1abc/alloyed/allBTC", "1200", "osmo1sender", "cosmos1receiver", "{\"forward\":{}}"}
		for i := range fields {
			if mask&(1<<i) == 0 {
				fields[i] = ""
			}
		}
		emit(transfer.FungibleTokenPacketData{
			Denom: fields[0], Amount: fields[1], Sender: fields[2], Receiver: fields[3], Memo: fields[4],
		})
	}
	for _, s := range []string{
		"\b\f\t\r\n", "\x00\x01\x0b\x1f\x7f", "\"\\/", "<a>&", "\u2028\u2029",
		"𐐀ĩ水", "\ufffd", "\\ufffd", "\xff", "\xe2\x82", "\xc0\xaf", "a\xed\xa0\x80b",
	} {
		emit(transfer.FungibleTokenPacketData{
			Denom: "ibc/" + s, Amount: "1", Sender: s, Receiver: "x" + s, Memo: s + "/memo",
		})
	}
}

func destinationRows() {
	sender := sdk.AccAddress([]byte("01234567890123456789")).String()
	for _, receiver := range []struct {
		pattern string
		count   int
	}{
		{"x", 0}, {"\x20", 2049}, {"\u00a0\u0085\u200a\u3000\t", 1}, {"\u200b", 1}, {"a", 1},
		{"b", 2048}, {"b", 2049}, {"é", 1024}, {"é", 1025}, {"\xff", 2048}, {"\xff", 2049},
	} {
		for _, memo := range []struct {
			pattern string
			count   int
		}{{"c", 0}, {"d", 7324}, {"😀", 8192}, {"m", 32768}, {"m", 32769}, {"\xff", 32769}} {
			msg := transfer.MsgTransfer{
				SourcePort: "transfer", SourceChannel: "channel-0",
				Sender: sender, Token: sdk.NewInt64Coin("uatom", 1),
				Receiver:      strings.Repeat(receiver.pattern, receiver.count),
				Memo:          strings.Repeat(memo.pattern, memo.count),
				TimeoutHeight: client.NewHeight(1, 1),
			}
			result := "ok"
			if err := msg.ValidateBasic(); err != nil {
				result, _, _ = strings.Cut(err.Error(), ":")
			}
			fmt.Printf("%x\t%d\t%x\t%d\t%s\n", receiver.pattern, receiver.count, memo.pattern, memo.count, result)
		}
	}
}

func hashRows() {
	write := func(input string) {
		hash, err := transfer.ParseHexHash(input)
		if err != nil {
			fmt.Printf("0x%x\terror\t0x%x\n", input, err.Error())
			return
		}
		fmt.Printf("0x%x\tok\t0x%x\n", input, []byte(hash))
	}
	for _, size := range []int{0, 1, 2, 3, 4, 31, 32, 33, 62, 63, 64, 65, 66, 128} {
		write(strings.Repeat("A", size))
	}
	write(strings.Repeat("f0A4", 16))
	write("ABC?")
	write("AA?1A")
	write("é")
	for b := 0; b <= 255; b++ {
		write(string([]byte{'1', 'A', byte(b)}))
	}
}

// Use the ABCI error interface without registering codes a keeper owns.
type ackError struct {
	space string
	code  uint32
}

func (e ackError) Error() string     { return "log omitted" }
func (e ackError) ABCICode() uint32  { return e.code }
func (e ackError) Codespace() string { return e.space }

// Compare the exact classic acknowledgement bytes that ICS-04 commits.
func acknowledgementRows() {
	for _, result := range [][]byte{{}, {1}, {0xfb, 0xff}, {0, 1, 2}, []byte("contract result"), {0x00, 0x80, 0xff, 0x7f}} {
		ack := channel.NewResultAcknowledgement(result)
		fmt.Printf("result\t%x\t0\t%x\n", result, ack.Acknowledgement())
	}
	for _, test := range []struct {
		space string
		code  uint32
	}{
		{"wasm-hooks", 6}, {"wasm", 17}, {"sdk", 5}, {"transfer", 16}, {"a<&>b", 23}, {"bad\xffspace", 42}, {"x\"/\n", 0xffffffff},
	} {
		e := ackError{test.space, test.code}
		fmt.Printf("code\t%x\t%d\t%x\n", test.space, test.code, channel.NewErrorAcknowledgement(e).Acknowledgement())
		fmt.Printf("space\t%x\t%d\t%x\n", test.space, test.code, channel.NewErrorAcknowledgementWithCodespace(e).Acknowledgement())
	}
	for _, message := range []string{"", "failed", "<&>\"\t\\", "a\u2028b\u2029c", "\x00\x01\b\f", "bad\xffutf8", "π / 水"} {
		ack := channel.Acknowledgement{Response: &channel.Acknowledgement_Error{Error: message}}
		fmt.Printf("text\t%x\t0\t%x\n", message, ack.Acknowledgement())
	}
}

// Check classic Packet.ValidateBasic in the exact ibc-go module selected
// by the application. Keep invalid fields together to check error order.
func packetBasicRows() {
	standard := channel.Packet{
		Sequence: 1, SourcePort: "transfer", DestinationPort: "wasm.remote",
		SourceChannel: "channel-0", DestinationChannel: "channel-13",
		TimeoutHeight: client.NewHeight(1, 3),
		Data:          []byte{1},
	}
	emit := func(p channel.Packet) {
		err := p.ValidateBasic()
		outcome := "ok"
		if err != nil {
			ns, code, _ := errorsmod.ABCIInfo(err, false)
			outcome = fmt.Sprintf("%s/%d:%s", ns, code, err)
		}
		fmt.Printf("%x\t%x\t%x\t%x\t%d\t%d\t%d\t%d\t%d\t%s\n",
			p.SourcePort, p.DestinationPort, p.SourceChannel, p.DestinationChannel, p.Sequence,
			p.TimeoutHeight.RevisionNumber, p.TimeoutHeight.RevisionHeight, p.TimeoutTimestamp, len(p.Data), outcome)
	}
	for _, size := range []int{0, 1, 262143, 262144, 262145} {
		p := standard
		p.Data = make([]byte, size)
		emit(p)
		p.TimeoutHeight = client.Height{}
		p.TimeoutTimestamp = math.MaxUint64
		emit(p)
	}
	p := standard
	p.TimeoutHeight = client.NewHeight(9, 0)
	emit(p)
	p.TimeoutHeight = client.Height{}
	emit(p)
	p.Data = nil
	emit(p)
	p.Sequence = 0
	emit(p)
	p.DestinationChannel = "channel/x"
	emit(p)
	p.SourceChannel = "a"
	emit(p)
	p.DestinationPort = ""
	emit(p)
	p.SourcePort = "bad%"
	emit(p)
	p = standard
	p.SourcePort = strings.Repeat("x", 129)
	emit(p)
	p = standard
	p.DestinationChannel = "channel-!1"
	emit(p)
}

// Params.Validate and Params.IsAllowedClient are separate calls. Query
// malformed lists too, since an exact lookup does not run validation.
func clientParamRows() {
	emit := func(n int, query string, extra ...string) {
		types := make([]string, 0, n+len(extra))
		for i := 0; i < n; i++ {
			types = append(types, fmt.Sprintf("client-%d", i))
		}
		p := client.NewParams(append(types, extra...)...)
		validation := "ok"
		if err := p.Validate(); err != nil {
			validation = err.Error()
		}
		fields := []string{}
		for _, s := range extra {
			fields = append(fields, fmt.Sprintf("x%x", s))
		}
		fmt.Printf("%d\t%s\tx%x\t%t\t%s\n", n, strings.Join(fields, ","), query, p.IsAllowedClient(query), validation)
	}
	emit(0, "07-tendermint")
	emit(0, "07-tendermint", "*")
	emit(0, "", "*")
	emit(0, "\u3000\t", "*")
	emit(0, "07-tendermint", "07-tendermint", "08-wasm")
	emit(0, "07-Tendermint", "07-tendermint")
	emit(0, " 07-tendermint ", "07-tendermint")
	emit(0, " 07-tendermint ", " 07-tendermint ")
	emit(0, "07-tendermint", "*", "08-wasm")
	emit(0, "07-tendermint", "07-tendermint", "*")
	emit(0, "x", "", "*")
	emit(0, "x", "x", "x", "")
	emit(0, "x", "x", "\u3000", "x")
	emit(0, "x", "", "")
	emit(199, "08-wasm", "08-wasm")
	emit(200, "client-199")
	emit(201, "client-200")
	emit(200, "client-0", "*")
	emit(200, "client-0", "client-0")
	emit(200, "client-0", "")
}

// The channel authenticates Acknowledgement(), while the ICS-20 module
// compares its codec's JSON directly to the bytes it received.
func acknowledgementCodecRows() {
	write := func(kind string, input []byte, ack channel.Acknowledgement) {
		fmt.Printf("%s\t%x\t%t\t%x\t%x\n", kind, input, ack.Success(), transfer.ModuleCdc.MustMarshalJSON(&ack), ack.Acknowledgement())
	}
	write("empty", nil, channel.Acknowledgement{})
	write("nil", nil, channel.Acknowledgement{Response: &channel.Acknowledgement_Result{}})
	for _, data := range [][]byte{{}, {1}, {0xff, 0x80, 0x00, 0x01}} {
		write("result", data, channel.NewResultAcknowledgement(data))
	}
	for _, message := range []string{"", "remote failure", "a<&>b", "\x00\n\"\\", "\u2028\u2029", "π", "bad\xffutf8"} {
		write("error", []byte(message), channel.Acknowledgement{Response: &channel.Acknowledgement_Error{Error: message}})
	}
}

// Validate packet denoms through the public packet entry point. The
// other fields pass validation in both versions of the module.
func denomCheckRows() {
	denoms := append(traceInputs(),
		"  ", "base/ ", "/factory/", "transfer/channel-4/factory/a/b/",
		"transfer/channel-4/transfer/channel-5", "transfer/channel-4/transfer/channel-5/ ",
		"transfer/channel-4/p/channel-5/base", "p/channel-4/base", "path!/channel-4/base",
		"transfer/a-1/base", "transfer/a-1234567/base", "transfer/foo-1/coin",
		"transfer/channel-1/transfer/08-wasm-1/coin", "transfer/09-localhost/",
		"transfer/channel-1/transfer/a-1/coin", "transfer/channel-1/transfer/a-1/",
		"transfer/channel-1//channel-9/coin", "x/channel-1/",
		strings.Repeat("p", 128)+"/channel-1/coin",
		strings.Repeat("p", 129)+"/channel-1/coin",
		"\u00a0/channel-1/foo", "\u2003", "transfer/channel-7/\u2003", "denom/with/slashes/",
	)
	for _, raw := range denoms {
		data := transfer.FungibleTokenPacketData{Denom: raw, Amount: "1", Sender: "s", Receiver: "r"}
		err := data.ValidateBasic()
		if err == nil {
			fmt.Printf("%x\tok\t0\t-\n", raw)
			continue
		}
		space, code, _ := errorsmod.ABCIInfo(err, false)
		fmt.Printf("%x\t%s\t%d\t%x\n", raw, space, code, err.Error())
	}
}

// A nonpositive amount uses %d on a struct containing a pointer. Compare the
// stable message and the actual parsed number separately.
func transferCheckRows() {
	row := func(amount, sender, receiver, denom string) {
		data := transfer.FungibleTokenPacketData{Denom: denom, Amount: amount, Sender: sender, Receiver: receiver}
		err := data.ValidateBasic()
		n, ok := sdkmath.NewIntFromString(amount)
		parsed := "-"
		if ok {
			parsed = n.String()
		}
		fmt.Printf("%x\t%x\t%x\t%x\t%s\t", amount, sender, receiver, denom, parsed)
		if err == nil {
			fmt.Println("ok\t0\t-")
			return
		}
		space, code, _ := errorsmod.ABCIInfo(err, false)
		text := err.Error()
		if before, after, found := strings.Cut(text, "amount must be strictly positive: got "); found && before == "" {
			if !ok || n.IsPositive() || !strings.HasSuffix(after, ": invalid token amount") {
				panic(text)
			}
			text = "amount must be strictly positive: invalid token amount"
		}
		fmt.Printf("%s\t%d\t%x\n", space, code, text)
	}
	amounts := []string{"", " ", " 1", "1 ", "0", "-0", "+0", "1", "-2", "+2", "0x10", "010", "080", "0o10", "0b101", "0x_f0", "1_000", "_1", "1_", "00_7", "0b2", "1.5", "2e9", "１２", strings.Repeat("0", 200) + "1", "0x" + strings.Repeat("f", 64), "-0x" + strings.Repeat("f", 64), "0x1" + strings.Repeat("0", 64), strings.Repeat("9", 79)}
	for _, a := range amounts {
		row(a, "sender", "receiver", "base")
		row(a, "", "", "")
	}
	for _, a := range []string{"", " ", "\t", "\u00a0", "\u2003", "\u200b", "a", strings.Repeat("a", 2049)} {
		row("1", a, "r", "base")
		row("1", "s", a, "base")
		row("1", a, a, "p/channel-9/foo")
	}
	row("1", "s", "r", "transfer/channel-7/base/")
	row("1", "s", "r", "transfer/channel-7/transfer/channel-8")
}

// Exercise each decoder before ValidateBasic. The v10 transfer app decodes
// into a populated proto.Message interface, which null clears.
func packetJSONRows(decode func([]byte) (*transfer.FungibleTokenPacketData, error)) {
	emit := func(input string) {
		d, err := decode([]byte(input))
		switch {
		case err != nil:
			fmt.Printf("%x\terr\t%x\n", input, err.Error())
		case d == nil:
			fmt.Printf("%x\tnil\n", input)
		default:
			fmt.Printf("%x\t%x\t%x\t%x\t%x\t%x\tok\n", input, d.Denom, d.Amount, d.Sender, d.Receiver, d.Memo)
		}
	}
	for _, input := range []string{
		"", " ", "null", "{}", "[]", "42", "false", "\"text\"",
		`{"sender":"s","receiver":"r","memo":"m","amount":"2","denom":"u"}`,
		`  {"denom":"ab\u0000c","receiver":"\ud83e\udd80","sender":"\ud800"} `,
		"{\"receiver\":\"\xff\"}", `{"unknown":"v"}`, `{"\u017fender":"a"}`,
		`{"sender":"a","SENDER":"b","sender":null}`,
		`{"receiver":"x","rece\u0069ver":"y"}`, `{"amount":false,"denom":[]}`,
		`{"unknown":1,"memo":3}`, `{"memo":3,"unknown":1}`, `{"amount":1e400}`,
		`{"memo":"ok"} null`, `{"sender":"s"}trailing`, `{"memo":`, `{"memo":true,}`,
		`{"memo":"\q"}`, `{"a\nb":"x"}`, `{"@type":""}`, `{"memo":{},"memo":"ok"}`,
	} {
		emit(input)
	}
	for _, name := range []string{"denom", "amount", "sender", "receiver", "memo"} {
		for _, value := range []string{"null", `"value"`, "1", "true", "[]", "{}"} {
			emit(fmt.Sprintf(`{%q:%s}`, name, value))
		}
		emit(fmt.Sprintf(`{%q:"first",%q:null}`, name, name))
		emit(fmt.Sprintf(`{%q:false,%q:"last"}`, name, name))
		emit(fmt.Sprintf(`{%q:"mixed"}`, strings.ToUpper(name)))
	}
}

func modulePacket(raw []byte) (*transfer.FungibleTokenPacketData, error) {
	var d transfer.FungibleTokenPacketData
	err := transfer.ModuleCdc.UnmarshalJSON(raw, &d)
	return &d, err
}

func structPacket(raw []byte) (*transfer.FungibleTokenPacketData, error) {
	var d transfer.FungibleTokenPacketData
	err := json.Unmarshal(raw, &d)
	return &d, err
}

// The channel and transfer module use separate instances of the codec.
// Each parses the first JSON value, before the keeper compares wire bytes.
// A single oneof alternative makes the reference output deterministic
// across the older Go module's map iteration orders.
func acknowledgementDecodeRows() {
	inputs := []string{
		"", " ", "{", "null", "{}", "[]", "true", "1", "\"x\"",
		"{\"response\":null}", "{\"response\":1}", "{\"response\":{}}",
		"{\"Response\":null}", "{\"Result\":null}", "{\"unknown\":null}",
		"{\"result\":null}", "{\"result\":\"\"}", "{\"result\":[]}",
		"{\"result\":[0,255,null]}", "{\"result\":[256]}", "{\"result\":[-1]}",
		"{\"result\":[1.0]}", "{\"result\":[1e0]}", "{\"result\":[false]}",
		"{\"result\":[\"1\"]}", "{\"result\":{}}", "{\"result\":false}",
		"{\"result\":\"AQ==\"}", "{\"result\":\"AR==\"}", "{\"result\":\"AQ\"}",
		"{\"result\":\"/w==\"}", "{\"result\":\"_w==\"}", "{\"result\":\"A Q==\"}",
		"{\"result\":\"A\\rQ=\\n=\"}", "{\"result\":\"IQ==\\n\"}",
		"{\"result\":\"+///\"}", "{\"result\":\"\\u0041Q==\"}",
		"{\"result\":false,\"result\":\"AA==\"}", "{\"result\":\"AQ==\",\"result\":null}",
		"{\"result\":null,\"response\":null}", "{\"result\":\"AQ==\"} null",
		"{\"error\":null}", "{\"error\":\"\"}", "{\"error\":\" \"}", "{\"error\":1}",
		"{\"error\":[]}", "{\"error\":\"denied\"}", "{\"error\":\"<π>&\"}",
		"{\"error\":\"\\ud800\"}", "{\"error\":\"\\ud83d\\udd25\"}",
		"{\"error\":\"\\ue000\\uf000\"}", "{\"error\":\"bad\xffutf8\"}",
		"{\"error\":\"a\",\"error\":\"b\"}", "{\"e\\u0072ror\":\"error\"}",
		"{\"error\":\"x\"}junk", "{\"error\":\"x\", \"other\":true}",
		"{\"error\":\"\\n\\t\\u0000\"}", "{\"result\":null,\"result\":[1,2,3]}",
	}
	for _, input := range inputs {
		raw := []byte(input)
		var ack, other channel.Acknowledgement
		err := channel.SubModuleCdc.UnmarshalJSON(raw, &ack)
		otherErr := transfer.ModuleCdc.UnmarshalJSON(raw, &other)
		if fmt.Sprint(err) != fmt.Sprint(otherErr) {
			panic(fmt.Sprintf("channel vs transfer error for %q: %v vs %v", input, err, otherErr))
		}
		if err != nil {
			fmt.Printf("%x\treject\t%x\n", raw, err.Error())
			continue
		}
		wire := transfer.ModuleCdc.MustMarshalJSON(&ack)
		if string(wire) != string(transfer.ModuleCdc.MustMarshalJSON(&other)) {
			panic(fmt.Sprintf("channel vs transfer response for %q", input))
		}
		fmt.Printf("%x\t%t\t%x\n", raw, ack.Success(), wire)
	}
}
