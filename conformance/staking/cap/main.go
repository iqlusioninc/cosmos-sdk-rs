// The modern Celestia SDK fork exports a global commission ceiling.
package main

import (
	"fmt"

	staking "github.com/cosmos/cosmos-sdk/x/staking/types"
)

func main() {
	fmt.Println(staking.MaxCommissionRate)
}
