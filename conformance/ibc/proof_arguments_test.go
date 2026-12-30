// Exercise the argument checks at the public commitment API. The caller
// supplies the concrete MerklePath type for its ibc-go module.
package events_test

import (
	"fmt"
	"os"
	"testing"

	errorsmod "cosmossdk.io/errors"
	commitment "github.com/cosmos/ibc-go/v8/modules/core/23-commitment/types"
	ics23 "github.com/cosmos/ics23/go"
)

func TestProofArguments(t *testing.T) {
	f, err := os.Create("proof-arguments.tsv")
	if err != nil {
		t.Fatal(err)
	}
	defer f.Close()
	for _, c := range []struct {
		proofs, specs, missing, path int
		root                         bool
	}{
		{0, 0, -1, 0, false},
		{0, 2, 0, 1, true},
		{1, 1, -1, 1, false},
		{2, 1, 0, 1, false},
		{1, 0, -1, 2, true},
		{1, 2, 0, 1, true},
		{2, 1, -1, 1, true},
		{2, 2, 1, 2, true},
		{2, 2, 0, 1, true},
		{2, 2, -1, 1, true},
		{1, 1, -1, 2, true},
		{1, 1, -1, 1, true},
	} {
		p := commitment.MerkleProof{}
		for i := 0; i < c.proofs; i++ {
			p.Proofs = append(p.Proofs, &ics23.CommitmentProof{})
		}
		var root commitment.MerkleRoot
		if c.root {
			root = commitment.NewMerkleRoot([]byte{1})
		}
		specs := make([]*ics23.ProofSpec, c.specs)
		for i := range specs {
			if i != c.missing {
				specs[i] = ics23.IavlSpec
			}
		}
		path := proofPath(c.path)
		for _, membership := range []bool{true, false} {
			if membership {
				// A present but empty value is checked last.
				err = p.VerifyMembership(specs, root, path, nil)
			} else {
				if c.root && c.proofs == c.specs && c.specs == c.path && c.missing < 0 {
					continue // The arguments are valid. Stop before proof verification.
				}
				err = p.VerifyNonMembership(specs, root, path)
			}
			if err == nil {
				t.Fatal("expected an argument error")
			}
			space, code, _ := errorsmod.ABCIInfo(err, false)
			if space != "commitment" {
				t.Fatal(err)
			}
			if _, writeErr := fmt.Fprintf(f, "%d\t%d\t%d\t%d\t%t\t%t\t%d\t%s\n", c.proofs, c.specs, c.missing, c.path, c.root, membership, code, err); writeErr != nil {
				t.Fatal(writeErr)
			}
		}
	}
}
