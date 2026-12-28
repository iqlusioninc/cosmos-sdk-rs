// Compare registered wasmd errors before and after a keeper adds context.
package main

import (
	"fmt"

	errorsmod "cosmossdk.io/errors"
	wasm "github.com/CosmWasm/wasmd/x/wasm/types"
)

func main() {
	for _, base := range []error{
		wasm.ErrCreateFailed, wasm.ErrAccountExists, wasm.ErrInstantiateFailed,
		wasm.ErrExecuteFailed, wasm.ErrGasLimit, wasm.ErrInvalidGenesis,
		wasm.ErrNotFound, wasm.ErrQueryFailed, wasm.ErrInvalidMsg,
		wasm.ErrMigrationFailed, wasm.ErrEmpty, wasm.ErrLimit, wasm.ErrInvalid,
		wasm.ErrDuplicate, wasm.ErrMaxIBCChannels, wasm.ErrUnsupportedForContract,
		wasm.ErrPinContractFailed, wasm.ErrUnpinContractFailed, wasm.ErrUnknownMsg,
		wasm.ErrInvalidEvent, wasm.ErrNoSuchContractFn("address"),
		wasm.ErrExceedMaxQueryStackSize, wasm.ErrNoSuchCodeFn(7),
		wasm.ErrVMError, wasm.ErrExceedMaxCallDepth, wasm.ErrSyncPinnedCodesFailed,
	} {
		for _, context := range []string{"", "call: details"} {
			err := base
			if context != "" {
				err = wasm.MarkErrorDeterministic(errorsmod.Wrap(base, context))
			}
			space, code, text := errorsmod.ABCIInfo(err, false)
			fmt.Printf("%s\t%d\t%s\t%s\n", space, code, context, text)
		}
	}
}
