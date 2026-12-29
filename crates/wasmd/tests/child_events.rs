//! Outcomes captured from the dispatchers in both supported Go keepers.
use cosmos_sdk_wasmd::submessage::{Action, ChildEvents, ReplyOn};

#[derive(Clone)]
struct Event {
    kind: &'static str,
    attrs: Vec<(&'static str, &'static str)>,
}

fn observed(events: &[Event]) -> String {
    let mut out = String::from("[");
    for event in events {
        out.push_str(event.kind);
        for (key, value) in &event.attrs {
            out.push(',');
            out.push_str(key);
            out.push('=');
            out.push_str(value);
        }
        out.push('|');
    }
    out.push(']');
    out
}

#[test]
fn manager_and_reply_match_go() -> Result<(), String> {
    let fixture = include_str!("fixtures/child_events.tsv");
    assert_eq!(fixture.lines().count(), 4);
    for line in fixture.lines() {
        let [kind, success, committed, reply]: [&str; 4] = line
            .split('\t')
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| line.to_owned())?;
        let action = ReplyOn::Always.after(
            success
                .parse::<bool>()
                .map_err(|e| e.to_string())?
                .then_some(())
                .ok_or(()),
        );
        let events = vec![
            Event {
                kind: "child",
                attrs: vec![("z", "3"), ("a", "2"), ("a", "1")],
            },
            Event {
                kind: "message",
                attrs: vec![("skip", "manager")],
            },
            Event {
                kind: "Message",
                attrs: vec![],
            },
            Event {
                kind: "message",
                attrs: vec![("skip", "returned")],
            },
            Event {
                kind: "returned",
                attrs: vec![("Ω", "4"), ("z", "5")],
            },
        ];
        if action.commits() {
            let events = ChildEvents::new(
                events,
                kind == "wasm",
                |e| (e.kind, e.attrs.as_mut_slice()),
                |a| a.0,
            );
            assert_eq!(observed(events.reply()), reply);
            assert_eq!(observed(&events.clone().into_reply()), reply);
            assert_eq!(observed(&events.into_committed()), committed);
        } else {
            assert_eq!(action, Action::Reply(Err(())));
            assert_eq!(committed, "[]");
            assert_eq!(reply, "[]");
        }
    }
    Ok(())
}
