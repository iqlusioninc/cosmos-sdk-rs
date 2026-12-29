package main

import (
	"fmt"
	"os"
	"testing"
)

// Only catch a panic inside SendCoins. A failure constructing the keeper or
// looking up the resulting balance should fail the comparison.
func sendResult(send func() error) (out string) {
	defer func() {
		if v := recover(); v != nil {
			out = fmt.Sprintf("panic %v", v)
		}
	}()
	if err := send(); err != nil {
		return err.Error()
	}
	return "ok"
}

func spendableResult(query func() string) (out string) {
	defer func() {
		if v := recover(); v != nil {
			out = fmt.Sprintf("panic %v", v)
		}
	}()
	return query()
}

func TestDebits(t *testing.T) {
	output, err := os.Create(os.Getenv("DEBIT_FIXTURE"))
	if err != nil {
		t.Fatal(err)
	}
	for _, tc := range [][3]int{
		{9, 0, 2}, {9, 0, 9}, {9, 0, 10}, {0, 0, 1},
		{9, 4, 4}, {9, 4, 5}, {9, 4, 6}, {9, 9, 1},
		{9, 10, 1}, {0, 5, 1},
	} {
		send, remaining, query := debitCase(tc[0], tc[1], tc[2])
		spendable := spendableResult(query)
		result := sendResult(send)
		if _, err := fmt.Fprintf(output, "%d\t%d\t%d\t%s\t%s\t%s\n", tc[0], tc[1], tc[2], remaining(), result, spendable); err != nil {
			t.Fatal(err)
		}
	}
	if err := output.Close(); err != nil {
		t.Fatal(err)
	}
}
