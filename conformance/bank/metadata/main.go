// Compare ordinary x/bank Metadata.Validate for every pinned SDK.
// The genesis validator in some applications has separate exceptions.
package main

import (
	"fmt"
	"strconv"
	"strings"

	bank "github.com/cosmos/cosmos-sdk/x/bank/types"
)

func main() {
	// Each row has name, symbol, base, display and units. The unit
	// notation is denom,exponent[,alias...] separated by spaces.
	rows := [][5]string{
		{"Coin", "COIN", "uatom", "atom", "uatom,0 atom,6"},
		{"Coin", "COIN", "uatom", "uatom", "uatom,0"},
		{"Coin", "COIN", "uatom", "uatom", "uatom,0,alias atom,6,alias"},
		{"Coin", "COIN", "uatom", "uatom", "uatom,0,Alias,alias,uatom"},
		{"Coin", "COIN", "aBC", "aBC", "aBC,0 abc,4294967295"},
		{"Coin", "COIN", "foo", "foo", "foo,0 bar,1,? baz,2"},
		{"Coin", "COIN", "u東", "u東", "u東,0"},
		{"Coin", "COIN", "uatom", "u٩", "uatom,0 u٩,3"},
		{"Coin", "COIN", "uatom", "uatom", "uatom,0 u東,1"},
		{"Coin", "COIN", "factory/alice/vault/share", "share", "factory/alice/vault/share,0 share,6"},
		{"", "", "x", "y", ""},
		{"\u00a0\u2003", "COIN", "uatom", "atom", "uatom,0 atom,6"},
		{"Coin", "\u3000", "x", "coin", ""},
		{"Coin", "", "x", "coin", ""},
		{"Coin", "COIN", "ab", "x", ""},
		{"Coin", "COIN", "uatom", "a", ""},
		{"Coin", "COIN", "uatom", "atom", ""},
		{"Coin", "COIN", "uatom", "atom", "uatom,0"},
		{"Coin", "COIN", "uatom", "atom", "atom,5 uatom,0"},
		{"Coin", "COIN", "uatom", "atom", "uatom,1 atom,6"},
		{"Coin", "COIN", "uatom", "atom", "uatom,0 uatom,0"},
		{"Coin", "COIN", "uatom", "atom", "uatom,0 atom,6 foo,5"},
		{"Coin", "COIN", "uatom", "atom", "uatom,0 atom,6 atom,9"},
		{"Coin", "COIN", "uatom", "atom", "uatom,0 z,1 atom,6"},
		{"Coin", "COIN", "uatom", "atom", "uatom,0,one,one atom,6"},
		{"Coin", "COIN", "uatom", "atom", "uatom,0, atom,6"},
		{"Coin", "COIN", "uatom", "atom", "uatom,0,one,\u2003 atom,6"},
		{"Coin", "COIN", "uatom", "atom", "uatom,0 atom,6,test,test,"},
		{"Coin", "COIN", "uatom", "atom", "uatom,0 atom,6,one,,one"},
		{"Coin", "COIN", "uatom", "atom", "uatom,0 #bad,0,one,one"},
		{"Coin", "COIN", "uatom", "atom", "uatom,0 bad!,5,one,one"},
		{"Coin", "COIN", "uatom", "atom", "uatom,0 atom,6 atom,9,"},
	}
	for _, row := range rows {
		m := bank.Metadata{Name: row[0], Symbol: row[1], Base: row[2], Display: row[3]}
		for _, entry := range strings.FieldsFunc(row[4], func(r rune) bool { return r == ' ' }) {
			parts := strings.Split(entry, ",")
			power, err := strconv.ParseUint(parts[1], 10, 32)
			if err != nil {
				panic(err)
			}
			m.DenomUnits = append(m.DenomUnits, &bank.DenomUnit{Denom: parts[0], Exponent: uint32(power), Aliases: parts[2:]})
		}
		result := "ok"
		if err := m.Validate(); err != nil {
			result = err.Error()
		}
		fmt.Printf("%s\t%s\n", strings.Join(row[:], "\t"), result)
	}
}
