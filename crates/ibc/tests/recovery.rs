//! Compare `MsgRecoverClient` and the keeper preconditions to all three pinned Go keepers.

use cosmos_sdk_ibc::{
    Height, IbcGo,
    client::{RecoveryError, RecoveryIdError},
};

const SUBJECT: &str = "07-tendermint-71";
const SUBSTITUTE: &str = "07-tendermint-72";

fn ids(release: IbcGo, subject: &str, substitute: &str) -> String {
    match release.validate_recovery_ids(subject.as_bytes(), substitute.as_bytes()) {
        Ok(()) => "ok".into(),
        Err(RecoveryIdError::Subject(e)) => format!("host/2\t{}: invalid identifier",e.log(subject)),
        Err(RecoveryIdError::Substitute(e)) => format!("host/2\t{}: invalid identifier",e.log(substitute)),
        Err(RecoveryIdError::Same) => "client/27\tsubject and substitute clients must be different: invalid client state substitute".into(),
    }
}

fn keeper(release: IbcGo, old: &str, next: &str, h: Height) -> String {
    let mut reads = Vec::new();
    let result = release.check_recovery_subject(SUBJECT, old).and_then(|()| {
        release.check_recovery_substitute(
            SUBSTITUTE,
            &mut reads,
            |reads| {
                reads.push("status");
                Ok(next)
            },
            |reads| {
                reads.push("heights");
                Ok((Height::new(1, 8), h))
            },
            |error| error,
        )
    });
    match result {
        Err(RecoveryError::ActiveSubject(msg)) => {
            assert_eq!(reads, <[&str; 0]>::default());
            format!("client/24\t{msg}: invalid recovery client")
        }
        Err(RecoveryError::NonIncreasingHeight(msg)) => {
            if release == IbcGo::V8 {
                assert_eq!(reads, ["heights"]);
            }
            format!("client/26\t{msg}: invalid height")
        }
        Err(RecoveryError::InactiveSubstitute(msg)) => {
            if release == IbcGo::V10 {
                assert_eq!(reads, ["status"]);
            }
            format!("client/29\t{msg}: client state is not active")
        }
        Ok(()) => {
            match release {
                IbcGo::V8 => assert_eq!(reads, ["heights", "status"]),
                IbcGo::V10 => assert_eq!(reads, ["status", "heights"]),
            }
            "ok".into()
        }
    }
}

#[test]
fn recovery_matches_go() -> Result<(), &'static str> {
    for (version, vectors) in [
        (IbcGo::V8, include_str!("recovery-v8.tsv")),
        (IbcGo::V10, include_str!("recovery-v10.tsv")),
    ] {
        assert_eq!(vectors.lines().count(), 47);
        for line in vectors.lines() {
            let columns: Vec<_> = line.split('\t').collect();
            let (result, expected) = match columns.as_slice() {
                ["ids", subject, substitute, expected @ ..] => {
                    (ids(version, subject, substitute), expected)
                }
                ["keeper", subject, substitute, height, expected @ ..] => (
                    keeper(
                        version,
                        subject,
                        substitute,
                        height.parse().map_err(|_| "bad height")?,
                    ),
                    expected,
                ),
                _ => return Err("unexpected fixture row"),
            };
            assert_eq!(result, expected.join("\t"), "{version:?} {line}");
        }
    }
    Ok(())
}

#[test]
fn failed_keeper_read_stops_before_next_access() {
    for version in [IbcGo::V8, IbcGo::V10] {
        let mut reads = 0;
        let result = version.check_recovery_substitute(
            SUBSTITUTE,
            &mut reads,
            |reads| {
                *reads += 1;
                Err::<&str, _>("status")
            },
            |reads| {
                *reads += 1;
                Err("heights")
            },
            |_| "precondition",
        );
        assert_eq!(reads, 1);
        match version {
            IbcGo::V8 => assert_eq!(result, Err("heights")),
            IbcGo::V10 => assert_eq!(result, Err("status")),
        }
    }
}
