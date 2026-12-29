# Wasmd keeper event fixtures

Run `bash conformance/wasmd/events/generate.sh /path/to/osmosis /path/to/gaia`
from the Rust workspace. Use the Osmosis v33.0.0 and Gaia module graphs
selecting wasmd v0.54.12 and v0.60.11, respectively. The script verifies
the selected versions, copies each unmodified keeper event source into
the ignored target directory to exercise its private functions, and tests it
alongside the chain's own gas register. It compares both outputs to each
other and to the checked-in table.

The first 108 rows encode strings as an x followed by hex bytes. Each gives
the original type, key and value, followed by either the normalized SDK event
or the keeper's rejection reason. The 44 gas rows give the value size,
event count, response gas, discounted reply gas and regular reply gas.
The event names include padding and multibyte text. Attribute sizes cross
the shared 100-byte free tier.

The 24 rows in `responses.tsv` exercise the keeper's module and custom
event builders together. They record the input indexes, emitted event types
in order and the first rejection. Names and attributes are checked even
when a caller keeps the event manager private.
