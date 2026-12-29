# Transaction body fields

Run `bash conformance/signing/body/compare.sh ../celestia-rs/conformance ../osmosis ../gaia`
from the shared workspace. The script calls the ten pinned SDKs'
`unknownproto.RejectUnknownFields` in strict and permissive mode.

Each TSV row records the hex body, whether noncritical fields are
allowed, whether the decoder saw any, whether Celestia and Osmosis
accepted it and whether Gaia accepted it. The script compares the
first nine implementations before adding Gaia's result. The samples
cover top-level fields only. They include both extension tags with an
invalid wire type, so the test exercises descriptor precedence without
needing a chain-specific extension registry.
