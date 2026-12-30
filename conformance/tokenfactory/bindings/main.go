package main

import (
	"encoding/json"
	"flag"
	"fmt"
)

type corpusCase struct {
	name string
	json string
}

type decoded struct {
	selection string
	body      any
	err       error
}

func main() {
	queries := flag.Bool("queries", false, "compare custom queries instead of messages")
	flag.Parse()
	cases, decode := corpus, decodeMessage
	if *queries {
		cases, decode = queryCases, decodeQuery
	}
	fmt.Println("case\trelease\tselection\tpayload_json\tdecode_error\tinput_json")
	for _, test := range cases {
		result := decode([]byte(test.json))
		payload := ""
		if result.err == nil && result.body != nil {
			encoded, err := json.Marshal(result.body)
			if err != nil {
				panic(err)
			}
			payload = string(encoded)
		}
		input, err := json.Marshal(test.json)
		if err != nil {
			panic(err)
		}
		errText := ""
		if result.err != nil {
			errText = result.err.Error()
		}
		fmt.Printf("%s\t%s\t%s\t%s\t%s\t%s\n", test.name, releaseName, result.selection, payload, errText, input)
	}
}

var corpus = []corpusCase{
	{name: "empty-object", json: `{}`},
	{name: "top-level-array", json: `[]`},
	{name: "unknown-only", json: `{"unrelated":{"x":1}}`},
	{name: "null-create", json: `{"create_denom":null}`},
	{name: "empty-create", json: `{"create_denom":{}}`},
	{name: "case-fold-create", json: `{"CREATE_DENOM":{"subdenom":"folded"}}`},
	{name: "duplicate-create-merge", json: `{"create_denom":{"subdenom":"merged"},"CREATE_DENOM":{}}`},
	{name: "duplicate-create-null-reset", json: `{"create_denom":{"subdenom":"reset"},"CREATE_DENOM":null}`},
	{name: "create-precedes-mint", json: `{"mint_tokens":{"denom":"ucoin","amount":"7","mint_to_address":"osmo1x"},"create_denom":{"subdenom":"first"}}`},
	{name: "create-plus-numeric-mint-error", json: `{"create_denom":{"subdenom":"first"},"mint_tokens":{"denom":"ucoin","amount":7}}`},
	{name: "create-plus-bad-subdenom-type", json: `{"create_denom":{"subdenom":7}}`},
	{name: "change-admin-selected", json: `{"change_admin":{"denom":"factory/osmo1creator/unit","new_admin_address":"osmo1admin"}}`},
	{name: "change-admin-precedes-burn", json: `{"burn_tokens":{"denom":"ucoin","amount":"2"},"change_admin":{"denom":"ucoin","new_admin_address":"osmo1admin"}}`},
	{name: "mint-precedes-change-and-burn", json: `{"burn_tokens":{"denom":"ucoin","amount":"2"},"change_admin":{"denom":"ucoin","new_admin_address":"osmo1admin"},"mint_tokens":{"denom":"ucoin","amount":"1"}}`},
	{name: "mint-missing-amount", json: `{"mint_tokens":{"denom":"ucoin","mint_to_address":"osmo1x"}}`},
	{name: "mint-null-amount", json: `{"mint_tokens":{"denom":"ucoin","amount":null}}`},
	{name: "mint-zero-quoted", json: `{"mint_tokens":{"denom":"ucoin","amount":"0"}}`},
	{name: "mint-quoted-decimal", json: `{"mint_tokens":{"denom":"ucoin","amount":"42"}}`},
	{name: "mint-quoted-prefixed-hex", json: `{"mint_tokens":{"denom":"ucoin","amount":"0x2a"}}`},
	{name: "mint-quoted-signed", json: `{"mint_tokens":{"denom":"ucoin","amount":"+42"}}`},
	{name: "mint-ordinary-invalid-int-text", json: `{"mint_tokens":{"denom":"ucoin","amount":"forty-two"}}`},
	{name: "mint-256-bit-plus-one", json: `{"mint_tokens":{"denom":"ucoin","amount":"115792089237316195423570985008687907853269984665640564039457584007913129639936"}}`},
	{name: "mint-unquoted-number", json: `{"mint_tokens":{"denom":"ucoin","amount":42}}`},
	{name: "mint-bad-denom-string-type", json: `{"mint_tokens":{"denom":7,"amount":"1"}}`},
	{name: "mint-duplicate-pointer-merge", json: `{"mint_tokens":{"denom":"ucoin"},"MINT_TOKENS":{"amount":"8","mint_to_address":"osmo1x"}}`},
	{name: "mint-duplicate-amount-refill", json: `{"mint_tokens":{"amount":"1"},"MINT_TOKENS":{"amount":"2"}}`},
	{name: "mint-duplicate-amount-null-clear", json: `{"mint_tokens":{"amount":"1"},"MINT_TOKENS":{"amount":null}}`},
	{name: "mint-and-burn-precedence", json: `{"burn_tokens":{"denom":"ucoin","amount":"2"},"mint_tokens":{"denom":"ucoin","amount":"1"}}`},
	{name: "burn-missing-fields", json: `{"burn_tokens":{}}`},
	{name: "create-valid-gaia-metadata", json: `{"create_denom":{"subdenom":"meta","metadata":{"description":"rich","denom_units":[{"denom":"unit","exponent":0,"aliases":["u","unit"]}],"base":"unit","display":"unit","name":"Name","symbol":"SYM"}}}`},
	{name: "create-invalid-gaia-metadata", json: `{"create_denom":{"subdenom":"meta","metadata":{"denom_units":[{"denom":"unit","exponent":"bad"}]}}}`},
	{name: "set-metadata-defaults", json: `{"set_metadata":{"denom":"ucoin"}}`},
	{name: "set-metadata-empty-units", json: `{"set_metadata":{"denom":"ucoin","metadata":{"denom_units":[]}}}`},
	{name: "set-metadata-aliases", json: `{"set_metadata":{"denom":"ucoin","metadata":{"base":"unit","denom_units":[{"denom":"unit","exponent":0,"aliases":["one","uno"]},{"denom":"munit","exponent":3,"aliases":[]}]}}}`},
	{name: "set-metadata-aliases-null", json: `{"set_metadata":{"metadata":{"denom_units":[{"denom":"unit","aliases":null}]}}}`},
	{name: "set-metadata-case-duplicate-merge", json: `{"set_metadata":{"denom":"ucoin","metadata":{"base":"unit"}},"SET_METADATA":{"metadata":{"display":"unit"}}}`},
	{name: "set-metadata-invalid-exponent", json: `{"set_metadata":{"metadata":{"denom_units":[{"exponent":"bad"}]}}}`},
	{name: "force-transfer-defaults", json: `{"force_transfer":{}}`},
	{name: "force-transfer-full", json: `{"force_transfer":{"denom":"ucoin","amount":"5","from_address":"osmo1from","to_address":"osmo1to"}}`},
	{name: "force-transfer-unquoted-amount", json: `{"force_transfer":{"denom":"ucoin","amount":5,"from_address":"osmo1from","to_address":"osmo1to"}}`},
	{name: "mint-precedes-invalid-force-transfer", json: `{"mint_tokens":{"denom":"ucoin","amount":"1"},"force_transfer":{"amount":5}}`},
	{name: "set-metadata-precedes-force-transfer", json: `{"force_transfer":{"denom":"ucoin","amount":"5"},"set_metadata":{"denom":"ucoin"}}`},
	{name: "mint-control-in-amount", json: `{"mint_tokens":{"amount":"\u0000\u0007\b\t\f\n\r\u000b\u001f\u007f"}}`},
	{name: "mint-unicode-in-amount", json: `{"mint_tokens":{"amount":"a\"\\\u00a0\u200b\u0301é👋\udb80\udc00"}}`},
	{name: "wrong-mint-object", json: `{"mint_tokens":false}`},
	{name: "repeated-invalid-before-valid", json: `{"create_denom":{"subdenom":4},"CREATE_DENOM":{"subdenom":"new"}}`},
}

// Both adapters receive these same inputs. Selection mirrors their actual
// CustomQuerier switch order, while JSON decoding uses the pinned Go types.
var queryCases = []corpusCase{
	{name: "empty-object", json: `{}`},
	{name: "top-level-array", json: `[]`},
	{name: "top-level-string", json: `"query"`},
	{name: "unknown-only", json: `{"unrelated":{"x":1}}`},
	{name: "full-denom-valid", json: `{"full_denom":{"creator_addr":"osmo1creator","subdenom":"unit"}}`},
	{name: "full-denom-empty-defaults", json: `{"full_denom":{}}`},
	{name: "full-denom-case-fold", json: `{"FULL_DENOM":{"CREATOR_ADDR":"osmo1creator","SUBDENOM":"unit"}}`},
	{name: "full-denom-duplicate-merge", json: `{"full_denom":{"creator_addr":"osmo1creator"},"FULL_DENOM":{"subdenom":"unit"}}`},
	{name: "full-denom-duplicate-null-reset", json: `{"full_denom":{"subdenom":"unit"},"FULL_DENOM":null}`},
	{name: "full-denom-bad-string-type", json: `{"full_denom":{"creator_addr":7}}`},
	{name: "full-denom-precedence-all", json: `{"params":{},"denoms_by_creator":{"creator":"x"},"metadata":{"denom":"x"},"admin":{"denom":"x"},"denom_admin":{"subdenom":"x"},"full_denom":{"creator_addr":"osmo1creator","subdenom":"unit"}}`},
	{name: "denom-admin-valid", json: `{"denom_admin":{"subdenom":"factory/osmo1creator/unit"}}`},
	{name: "admin-valid", json: `{"admin":{"denom":"factory/osmo1creator/unit"}}`},
	{name: "metadata-valid", json: `{"metadata":{"denom":"factory/osmo1creator/unit"}}`},
	{name: "denoms-by-creator-valid", json: `{"denoms_by_creator":{"creator":"osmo1creator"}}`},
	{name: "params-valid-empty", json: `{"params":{}}`},
	{name: "params-null", json: `{"params":null}`},
	{name: "metadata-duplicate-merge", json: `{"metadata":{"denom":"first"},"METADATA":{"denom":"second"}}`},
	{name: "metadata-duplicate-null-reset", json: `{"metadata":{"denom":"first"},"METADATA":null}`},
	{name: "admin-duplicate-merge", json: `{"admin":{"denom":"first"},"ADMIN":{}}`},
	{name: "admin-duplicate-null-reset", json: `{"admin":{"denom":"first"},"ADMIN":null}`},
	{name: "full-denom-plus-invalid-admin", json: `{"full_denom":{"creator_addr":"osmo1creator","subdenom":"unit"},"admin":false}`},
	{name: "full-denom-plus-invalid-params", json: `{"full_denom":{"creator_addr":"osmo1creator","subdenom":"unit"},"params":false}`},
	{name: "full-denom-plus-invalid-denoms-by-creator", json: `{"full_denom":{"creator_addr":"osmo1creator","subdenom":"unit"},"denoms_by_creator":{"creator":7}}`},
	{name: "admin-bad-denom-type", json: `{"admin":{"denom":7}}`},
	{name: "metadata-bad-denom-type", json: `{"metadata":{"denom":7}}`},
	{name: "denoms-by-creator-bad-creator-type", json: `{"denoms_by_creator":{"creator":7}}`},
	{name: "wrong-full-denom-object", json: `{"full_denom":false}`},
	{name: "wrong-params-object", json: `{"params":7}`},
	{name: "duplicate-admin-merge-and-refill", json: `{"admin":{"denom":"first"},"ADMIN":{"denom":"second"}}`},
	{name: "duplicate-full-denom-invalid-before-valid", json: `{"full_denom":{"creator_addr":7},"FULL_DENOM":{"creator_addr":"osmo1creator"}}`},
	{name: "denom-admin-bad-field", json: `{"denom_admin":{"subdenom":7}}`},
	{name: "denom-admin-wrong-key", json: `{"denom_admin":{"denom":"ignored"}}`},
	{name: "admin-wrong-key", json: `{"admin":{"subdenom":"ignored"}}`},
	{name: "denom-admin-duplicate-clear", json: `{"denom_admin":{"subdenom":"first"},"DENOM_ADMIN":null}`},
	{name: "denom-admin-loses-with-type-error", json: `{"full_denom":{},"denom_admin":false}`},
	{name: "admin-and-denom-admin", json: `{"denom_admin":{"subdenom":"osmosis"},"admin":{"denom":"standalone"}}`},
	{name: "admin-before-metadata", json: `{"metadata":{"denom":"x"},"admin":{"denom":"first"}}`},
	{name: "metadata-before-denoms", json: `{"denoms_by_creator":{"creator":"x"},"metadata":{"denom":"first"}}`},
	{name: "creator-before-params", json: `{"params":{},"denoms_by_creator":{"creator":"first"}}`},
	{name: "params-extra-members", json: `{"params":{"ignored":42}}`},
	{name: "ignored-features", json: `{"params":{},"metadata":null,"admin":null,"denoms_by_creator":null,"denom_admin":null}`},
	{name: "null-envelope", json: `null`},
	{name: "truncated", json: `{"full_denom":`},
}
