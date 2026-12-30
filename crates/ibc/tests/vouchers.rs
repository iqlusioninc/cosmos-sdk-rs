//! Trace keys and encoded records from IBC v8 and v10 `OnRecvPacket`.
use cosmos_sdk_ibc::{
    IbcGo,
    transfer::voucher::{Entry, Keeper, Voucher},
};

struct Cache<'a> {
    key: &'a [u8],
    denom: &'a str,
    trace: Option<Vec<u8>>,
    existing: bool,
    metadata: Option<Vec<u8>>,
    calls: Vec<&'static str>,
}

impl Keeper for Cache<'_> {
    type Error = &'static str;

    fn has(&mut self, entry: Entry<'_>) -> Result<bool, Self::Error> {
        match entry {
            Entry::Trace(key) => {
                assert_eq!(key, self.key);
                assert_eq!(self.calls, [] as [&str; 0]);
                Ok(self.trace.is_some())
            }
            Entry::Metadata(denom) => {
                assert_eq!(denom, self.denom);
                assert!(self.trace.is_some());
                self.calls.push("has");
                Ok(self.existing)
            }
        }
    }

    fn set(&mut self, entry: Entry<'_>, value: Vec<u8>) -> Result<(), Self::Error> {
        match entry {
            Entry::Trace(key) => {
                assert_eq!(key, self.key);
                assert!(self.trace.replace(value).is_none());
            }
            Entry::Metadata(denom) => {
                assert_eq!(denom, self.denom);
                assert!(!self.existing);
                self.calls.push("set");
                assert!(self.metadata.replace(value).is_none());
            }
        }
        Ok(())
    }
}

fn compare(version: IbcGo, rows: &str) -> Result<(), Box<dyn std::error::Error>> {
    assert_eq!(rows.lines().count(), 24);
    for row in rows.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        let [
            path,
            base,
            trace,
            exists,
            denom,
            key,
            expected,
            calls,
            encoded,
        ] = fields.as_slice()
        else {
            return Err("bad voucher fixture".into());
        };
        let unit = hex::decode(base).map_err(|_| "invalid fixture base")?;
        let key = hex::decode(key).map_err(|_| "invalid fixture key")?;
        let mut cache = Cache {
            key: &key,
            denom,
            trace: trace.parse::<bool>()?.then(|| b"saved".to_vec()),
            existing: exists.parse()?,
            metadata: None,
            calls: Vec::new(),
        };
        let voucher = Voucher::new(version, path, &unit).ok_or("bad path")?;
        assert_eq!(voucher.denom(), *denom);
        assert_eq!(voucher.hash(), &key[1..]);
        voucher.register(&mut cache)?;
        assert_eq!(hex::encode(cache.trace.ok_or("missing trace")?), *expected);
        assert_eq!(
            cache.calls.join(","),
            calls.strip_suffix(",mint,send").ok_or("missing payment")?
        );
        let actual = cache.metadata.map_or_else(|| "-".to_owned(), hex::encode);
        assert_eq!(actual, *encoded, "{version:?} {base}");
    }
    Ok(())
}

#[test]
fn v8_voucher_records_match_go() -> Result<(), Box<dyn std::error::Error>> {
    compare(IbcGo::V8, include_str!("vouchers-v8.tsv"))
}

#[test]
fn v10_voucher_records_match_go() -> Result<(), Box<dyn std::error::Error>> {
    compare(IbcGo::V10, include_str!("vouchers-v10.tsv"))
}

#[test]
fn registration_requires_a_complete_transfer_path() {
    for path in [
        "",
        "transfer",
        "/channel-4",
        "transfer/",
        "transfer/channel-4/port",
    ] {
        assert!(Voucher::new(IbcGo::V10, path, b"uatom").is_none());
    }
}

#[test]
fn missing_proof_or_failed_write_stops_registration() -> Result<(), &'static str> {
    struct Failing {
        calls: usize,
        stop: usize,
    }
    impl Failing {
        fn step(&mut self) -> Result<(), usize> {
            self.calls += 1;
            if self.calls == self.stop {
                Err(self.calls)
            } else {
                Ok(())
            }
        }
    }
    impl Keeper for Failing {
        type Error = usize;
        fn has(&mut self, _: Entry<'_>) -> Result<bool, usize> {
            self.step().map(|()| false)
        }
        fn set(&mut self, _: Entry<'_>, _: Vec<u8>) -> Result<(), usize> {
            self.step()
        }
    }
    for host in [IbcGo::V8, IbcGo::V10] {
        let voucher = Voucher::new(host, "transfer/channel-4", b"uatom").ok_or("bad trace")?;
        for stop in 1..=4 {
            let mut cache = Failing { calls: 0, stop };
            assert_eq!(voucher.register(&mut cache), Err(stop));
            assert_eq!(cache.calls, stop);
        }
    }
    Ok(())
}
