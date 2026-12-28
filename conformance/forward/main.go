// Compare packet-forward middleware values with each chain's selected module.
package main

import (
	"fmt"
	"math"

	sdk "github.com/cosmos/cosmos-sdk/types"
	pfm "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward"
	keeper "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward/keeper"
	types "github.com/cosmos/ibc-apps/middleware/packet-forward-middleware/v8/packetforward/types"
)

func main() {
	fmt.Printf("config\t%s\t%s\t%d\n", types.ModuleName, types.StoreKey, keeper.DefaultForwardTransferPacketTimeoutTimestamp.Nanoseconds())
	for _, channel := range []string{"channel-0", "channel-208", "channel-18446744073709551615"} {
		for _, sender := range []string{"", "sender", "a/b", "é猫", "t\x00st", "a\xffb", "axelar1qhkzptmhwt78jpzx34hpljz6megz0gtj00wtjp"} {
			receiver, err := pfm.GetReceiver(channel, sender)
			if err != nil {
				panic(err)
			}
			addr, err := sdk.AccAddressFromBech32(receiver)
			if err != nil {
				panic(err)
			}
			fmt.Printf("receiver\t%s\t%x\t%x\n", channel, sender, []byte(addr))
		}
		for _, port := range []string{"transfer", "custom-port"} {
			for _, seq := range []uint64{0, 1, 1744671, math.MaxUint64} {
				fmt.Printf("key\t%s\t%s\t%d\t%x\n", channel, port, seq, types.RefundPacketKey(channel, port, seq))
			}
		}
	}
}
