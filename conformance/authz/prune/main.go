// Compare the full BeginBlock grant prune, including ordering and limits.
package main

import (
	"bytes"
	"fmt"
	"time"

	sdk "github.com/cosmos/cosmos-sdk/types"
	"github.com/cosmos/cosmos-sdk/x/authz"
	"github.com/cosmos/cosmos-sdk/x/authz/keeper"
)

var now = time.Date(2026, 12, 27, 16, 0, 0, 123, time.UTC)

type entry struct {
	key, value []byte
	deletions  [][]byte
}
type trace struct {
	records []entry
	deleted [][]byte
}

func (t *trace) scan(start, end []byte) *cursor {
	expected := append([]byte{2}, sdk.FormatTimeBytes(now)...)
	if !bytes.Equal(start, []byte{2}) || !bytes.Equal(end, append(expected, 0)) {
		panic(fmt.Sprintf("unexpected range %x..%x", start, end))
	}
	it := &cursor{}
	for _, r := range t.records {
		if bytes.Compare(r.key, start) >= 0 && bytes.Compare(r.key, end) < 0 {
			it.rows = append(it.rows, r)
		}
	}
	return it
}
func (c *cursor) Valid() bool   { return c.i < len(c.rows) }
func (c *cursor) Next()         { c.i++ }
func (c *cursor) Key() []byte   { return c.rows[c.i].key }
func (c *cursor) Value() []byte { return c.rows[c.i].value }
func (c *cursor) Close() error  { return nil }
func (c *cursor) Error() error  { return nil }

func record(i int, expires time.Time) entry {
	owner := sdk.AccAddress(bytes.Repeat([]byte{byte(i + 1)}, 20))
	delegate := sdk.AccAddress(bytes.Repeat([]byte{0x5a}, 32))
	key := keeper.GrantQueueKey(expires, owner, delegate)
	item := authz.GrantQueueItem{MsgTypeUrls: []string{"/a", "/b"}[:i%3]}
	value, err := item.Marshal()
	if err != nil {
		panic(err)
	}
	r := entry{key, value, [][]byte{key}}
	for _, url := range item.MsgTypeUrls {
		grant := append([]byte{1, 20}, owner...)
		grant = append(append(grant, 32), delegate...)
		r.deletions = append(r.deletions, append(grant, url...))
	}
	return r
}

func main() {
	for _, n := range []int{0, 1, 2, 3, 75, 199, 200, 201, 225} {
		t := &trace{}
		// One entry exactly at the threshold and one in the future.
		for i := 0; i < n+2; i++ {
			t.records = append(t.records, record(i, now.Add(time.Duration(i-n))))
		}
		begin(t)
		count, pos := 0, 0
		for pos < len(t.deleted) {
			if count >= n {
				panic("early deletion")
			}
			for _, want := range t.records[count].deletions {
				if !bytes.Equal(t.deleted[pos], want) {
					panic(fmt.Sprintf("wrong deletion %d", pos))
				}
				pos++
			}
			count++
		}
		fmt.Printf("%d\t%d\t%d\n", n, count, pos)
	}
}
