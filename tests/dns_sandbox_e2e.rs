//! DNS engine in the sandbox: exact undo, read-back, failures, foreign changes.

use winblast0::backup::state_ledger::StateLedger;
use winblast0::core::backend::{SandboxEnv, SystemBackend};
use winblast0::executor::dns_engine::{apply, undo, DnsError, DnsOutcome, DnsRequest};
use winblast0::tools::dns_config::{DnsProblem, DnsState, DnsWanted, DohMode, LEDGER_ID};

fn ledger() -> StateLedger {
    StateLedger::in_memory().expect("ledger")
}

fn now(s: &SandboxEnv) -> DnsState {
    s.read_dns_state(None).unwrap()
}

fn wish(v4: &[&str], v6: &[&str], doh: Option<DohMode>) -> DnsRequest {
    let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
    DnsRequest::Custom(DnsWanted { v4: list(v4), v6: list(v6), doh, fallback: true })
}

fn open_rows(l: &StateLedger) -> usize {
    l.get_history().unwrap().iter().filter(|e| e.tweak_id == LEDGER_ID && !e.rolled_back).count()
}

#[test]
fn several_changes_undo_to_the_start() {
    let (s, l) = (SandboxEnv::new(), ledger());
    let start = now(&s);
    let own = DohMode::Template("https://dns.quad9.net/dns-query".into());
    for r in [
        wish(&["1.1.1.1", "1.0.0.1"], &[], Some(DohMode::Automatic)),
        wish(&["9.9.9.9"], &["2620:fe::fe"], Some(own)),
        wish(&["9.9.9.9"], &[], Some(DohMode::Off)),
        DnsRequest::Ipv4(vec!["8.8.8.8".into()]),
        DnsRequest::Automatic,
    ] {
        assert_eq!(apply(&r, &l, &s).unwrap(), DnsOutcome { changed: true, lookup_ok: true }, "{r:?}");
    }
    assert!(now(&s).v4.is_empty());
    assert!(undo(&l, &s).unwrap().is_some());
    assert_eq!(now(&s), start);
    assert_eq!(open_rows(&l), 0);
    assert_eq!(undo(&l, &s).unwrap(), None);
}

#[test]
fn presets_leave_ipv6_and_encryption_alone() {
    let (s, l) = (SandboxEnv::new(), ledger());
    apply(&wish(&["1.1.1.1"], &["2620:fe::fe"], None), &l, &s).unwrap();
    let before = now(&s);
    apply(&DnsRequest::Ipv4(vec!["8.8.8.8".into(), "8.8.4.4".into()]), &l, &s).unwrap();
    let after = now(&s);
    assert_eq!((after.v6, after.doh), (before.v6, before.doh));
    assert_eq!(after.v4, ["8.8.8.8", "8.8.4.4"]);
}

#[test]
fn the_same_again_changes_and_records_nothing() {
    let (s, l) = (SandboxEnv::new(), ledger());
    let r = wish(&["1.1.1.1"], &[], Some(DohMode::Automatic));
    assert!(apply(&r, &l, &s).unwrap().changed);
    let rows = open_rows(&l);
    assert!(!apply(&r, &l, &s).unwrap().changed);
    assert!(!apply(&wish(&[" 1.1.1.1 "], &[], None), &l, &s).unwrap().changed);
    assert_eq!(open_rows(&l), rows);
}

#[test]
fn mistakes_are_named_and_nothing_is_written() {
    let (s, l) = (SandboxEnv::new(), ledger());
    let start = now(&s);
    let problem = |r: DnsRequest| match apply(&r, &l, &s) {
        Err(DnsError::Problem(p)) => p,
        other => panic!("{other:?}"),
    };
    assert_eq!(problem(wish(&["1.1.1"], &[], None)), DnsProblem::NotIpv4("1.1.1".into()));
    assert_eq!(problem(wish(&["2620:fe::fe"], &[], None)), DnsProblem::NotIpv4("2620:fe::fe".into()));
    assert_eq!(problem(wish(&[], &["1.1.1.1"], None)), DnsProblem::NotIpv6("1.1.1.1".into()));
    let bad = DohMode::Template("http://x.y/q".into());
    assert_eq!(problem(wish(&["1.1.1.1"], &[], Some(bad))), DnsProblem::BadTemplate);
    let p = problem(wish(&["9.9.9.9"], &[], Some(DohMode::Automatic)));
    assert_eq!(p, DnsProblem::NoTemplate("9.9.9.9".into()));
    s.state_write().dns.as_mut().unwrap().doh_supported = false;
    let p = problem(wish(&["1.1.1.1"], &[], Some(DohMode::Automatic)));
    assert_eq!(p, DnsProblem::NotSupported);
    s.state_write().dns.as_mut().unwrap().doh_supported = true;
    assert_eq!(now(&s), start);
    assert_eq!(open_rows(&l), 0);
}

#[test]
fn what_windows_does_not_keep_is_put_back() {
    let (s, l) = (SandboxEnv::new(), ledger());
    let start = now(&s);
    s.state_write().dns_ignores_writes = true;
    let r = wish(&["1.1.1.1"], &[], Some(DohMode::Automatic));
    assert!(matches!(apply(&r, &l, &s), Err(DnsError::Failed(_))));
    assert_eq!(now(&s), start);
    assert_eq!(open_rows(&l), 0);
}

#[test]
fn a_failed_lookup_is_reported_and_stays_undoable() {
    let (s, l) = (SandboxEnv::new(), ledger());
    let start = now(&s);
    s.state_write().dns_lookup_fails = true;
    let o = apply(&DnsRequest::Ipv4(vec!["192.0.2.1".into()]), &l, &s).unwrap();
    assert_eq!(o, DnsOutcome { changed: true, lookup_ok: false });
    assert_eq!(open_rows(&l), 1);
    undo(&l, &s).unwrap();
    assert_eq!(now(&s), start);
}

#[test]
fn undo_belongs_to_the_adapter_that_was_changed() {
    let (s, l) = (SandboxEnv::new(), ledger());
    apply(&DnsRequest::Ipv4(vec!["1.1.1.1".into()]), &l, &s).unwrap();
    s.state_write().dns.as_mut().unwrap().guid = "{00000000-0000-0000-0000-000000000002}".into();
    let other = now(&s);
    assert!(undo(&l, &s).is_err());
    assert_eq!(now(&s), other, "the other adapter is not touched");
    assert_eq!(open_rows(&l), 1);
}
