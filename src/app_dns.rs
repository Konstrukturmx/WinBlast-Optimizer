//! DNS part of the network page: form, state and background work.

use std::sync::Arc;

use crate::backup::state_ledger::StateLedger;
use crate::core::extra_i18n::trf;
use crate::core::i18n::Language;
use crate::core::wintune_i18n::error_text;
use crate::executor::dns_engine::{self, DnsError, DnsRequest};
use crate::tools::dns_config::{DnsProblem, DnsState, DnsWanted, DohMode, LEDGER_ID};

use super::{spawn_guarded_worker, AppState, WorkerEvent};

/// What the user typed. `mode`: 0 leave encryption, 1 off, 2 Windows' address, 3 own address.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DnsForm {
    pub v4: [String; 2],
    pub v6: [String; 2],
    pub mode: i32,
    pub template: String,
    pub fallback: bool,
}

#[derive(Debug, Default)]
pub struct DnsPage {
    pub now: Option<DnsState>,
    pub read_error: Option<String>,
    pub form: DnsForm,
    /// An open undo entry exists.
    pub undoable: bool,
    /// Result of the last change, and whether it is bad news.
    pub message: Option<(String, bool)>,
}

/// Result of a DNS worker.
#[derive(Debug)]
pub struct DnsReport {
    pub now: Result<DnsState, String>,
    pub undoable: bool,
    pub message: Option<(String, bool)>,
}

/// A problem in the user's language.
pub fn problem_text(p: &DnsProblem, lang: Language) -> String {
    match p {
        DnsProblem::NotIpv4(s) => trf(lang, "DnsNot4", &[s]),
        DnsProblem::NotIpv6(s) => trf(lang, "DnsNot6", &[s]),
        DnsProblem::BadTemplate => trf(lang, "DnsBadTemplate", &[]),
        DnsProblem::NoTemplate(ip) => trf(lang, "DnsNoTemplate", &[ip]),
        DnsProblem::NotSupported => trf(lang, "DnsNotSupported", &[]),
    }
}

impl DnsForm {
    pub fn from_state(s: &DnsState) -> Self {
        let pair = |v: &[String]| {
            [v.first().cloned().unwrap_or_default(), v.get(1).cloned().unwrap_or_default()]
        };
        Self { v4: pair(&s.v4), v6: pair(&s.v6), ..Self::default() }
    }

    pub fn wanted(&self) -> DnsWanted {
        let list = |v: &[String; 2]| -> Vec<String> {
            v.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
        };
        DnsWanted {
            v4: list(&self.v4),
            v6: list(&self.v6),
            doh: match self.mode {
                1 => Some(DohMode::Off),
                2 => Some(DohMode::Automatic),
                3 => Some(DohMode::Template(self.template.trim().to_string())),
                _ => None,
            },
            fallback: self.fallback,
        }
    }
}

enum Work {
    Read,
    Apply(DnsRequest),
    Undo,
}

impl AppState {
    /// Read the DNS settings in the background.
    pub fn load_dns_async(&mut self) {
        self.dns_work(Work::Read);
    }

    pub fn apply_dns_form(&mut self) {
        let request = DnsRequest::Custom(self.dns.form.wanted());
        self.apply_dns(request);
    }

    pub fn apply_dns(&mut self, request: DnsRequest) {
        self.dns_work(Work::Apply(request));
    }

    pub fn undo_dns(&mut self) {
        self.dns_work(Work::Undo);
    }

    fn dns_work(&mut self, work: Work) {
        // Reading may run next to other changes.
        let changing = !matches!(work, Work::Read);
        if self.network_action_inflight || (changing && (self.is_rolling_back || self.is_applying)) {
            return;
        }
        self.network_action_inflight = true;
        let backend = Arc::clone(&self.backend);
        let path = self.ledger_path.clone();
        let lang = self.language;
        spawn_guarded_worker(
            self.tx_events.clone(),
            self.waker.clone(),
            |msg| {
                WorkerEvent::Dns(Box::new(DnsReport {
                    now: Err(msg.clone()),
                    undoable: false,
                    message: Some((msg, true)),
                }))
            },
            move |tx| {
                let failed = |e: &str| Some((trf(lang, "DnsFailed", &[e]), true));
                let ledger = StateLedger::new(&path);
                let message = match (&ledger, work) {
                    (_, Work::Read) => None,
                    (Err(e), _) => failed(&e.to_string()),
                    (Ok(l), Work::Apply(r)) => match dns_engine::apply(&r, l, &*backend) {
                        Ok(o) if !o.changed => Some((trf(lang, "DnsUnchanged", &[]), false)),
                        Ok(o) if o.lookup_ok => Some((trf(lang, "DnsApplied", &[]), false)),
                        Ok(_) => Some((trf(lang, "DnsLookupFailed", &[]), true)),
                        Err(DnsError::Problem(p)) => failed(&problem_text(&p, lang)),
                        Err(DnsError::Failed(e)) => failed(&error_text(&e, lang)),
                    },
                    (Ok(l), Work::Undo) => match dns_engine::undo(l, &*backend) {
                        Ok(Some(_)) => Some((trf(lang, "DnsUndone", &[]), false)),
                        Ok(None) => None,
                        Err(e) => failed(&error_text(&e, lang)),
                    },
                };
                let undoable = ledger
                    .ok()
                    .and_then(|l| l.get_history().ok())
                    .is_some_and(|h| h.iter().any(|e| e.tweak_id == LEDGER_ID && !e.rolled_back));
                let now = backend.read_dns_state(None).map_err(|e| e.to_string());
                let _ = tx.send(WorkerEvent::Dns(Box::new(DnsReport { now, undoable, message })));
            },
        );
    }

    pub(super) fn on_dns_event(&mut self, r: DnsReport) {
        self.network_action_inflight = false;
        self.dns.undoable = r.undoable;
        match r.now {
            Ok(now) => {
                // Fill the form once, and again after a change that worked.
                let good = r.message.as_ref().is_some_and(|(_, bad)| !bad);
                if self.dns.now.is_none() || good {
                    let f = &self.dns.form;
                    self.dns.form = DnsForm {
                        mode: f.mode,
                        template: f.template.clone(),
                        fallback: f.fallback,
                        ..DnsForm::from_state(&now)
                    };
                }
                self.dns.now = Some(now);
                self.dns.read_error = None;
            }
            Err(e) => self.dns.read_error = Some(e),
        }
        if let Some((m, bad)) = r.message {
            self.set_status(m.clone());
            self.dns.message = Some((m, bad));
            self.refresh_ledger();
        }
    }
}
