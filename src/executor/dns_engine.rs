//! Changes DNS servers and their encryption with an undo entry written before the change. Every
//! change is read back; what Windows does not keep is put back.

use crate::backup::state_ledger::StateLedger;
use crate::core::backend::SystemBackend;
use crate::core::error::{Result, SettingError, WinBlastError};
use crate::executor::engine::{mutation_guard, rollback_entries_since, undo_tweak_with};
use crate::tools::dns_config::{DnsProblem, DnsSnapshot, DnsWanted, ACTION, LEDGER_ID};

/// What the user asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DnsRequest {
    /// These IPv4 servers; IPv6 and encryption stay as they are.
    Ipv4(Vec<String>),
    /// Servers from the network (DHCP) for both families.
    Automatic,
    Custom(DnsWanted),
}

#[derive(Debug)]
pub enum DnsError {
    Problem(DnsProblem),
    Failed(WinBlastError),
}

impl From<WinBlastError> for DnsError {
    fn from(e: WinBlastError) -> Self {
        Self::Failed(e)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DnsOutcome {
    /// False: it already was that way.
    pub changed: bool,
    /// Names can be resolved afterwards.
    pub lookup_ok: bool,
}

fn write(guid: &str, s: &DnsSnapshot, backend: &dyn SystemBackend) -> Result<()> {
    for (ip, doh) in &s.doh {
        backend.write_doh_server(ip, doh.as_ref())?;
    }
    backend.write_dns_servers(guid, &s.v4, &s.v6)
}

/// Apply a wish to the adapter with the default route.
pub fn apply(
    request: &DnsRequest,
    ledger: &StateLedger,
    backend: &dyn SystemBackend,
) -> std::result::Result<DnsOutcome, DnsError> {
    let _lock = mutation_guard();
    let now = backend.read_dns_state(None)?;
    let wanted = match request {
        DnsRequest::Custom(w) => w.clone(),
        DnsRequest::Ipv4(v4) => {
            DnsWanted { v4: v4.clone(), v6: now.v6.clone(), doh: None, fallback: false }
        }
        DnsRequest::Automatic => {
            DnsWanted { v4: Vec::new(), v6: Vec::new(), doh: None, fallback: false }
        }
    };
    let wanted = wanted.checked(&now).map_err(DnsError::Problem)?;
    let target = wanted.target(&now);
    let before = now.snapshot_like(&target);
    if target == before {
        return Ok(DnsOutcome { changed: false, lookup_ok: true });
    }
    let since = ledger.last_id()?;
    let json = |s: &DnsSnapshot| serde_json::to_string(s).map_err(WinBlastError::from);
    let id = ledger.begin_change(
        LEDGER_ID,
        &format!("{ACTION}:{}", now.guid),
        &json(&before)?,
        &json(&target)?,
    )?;
    let written = write(&now.guid, &target, backend);
    ledger.commit_change(id)?;
    let kept = written.and_then(|()| {
        let after = backend.read_dns_state(Some(&now.guid))?.snapshot_like(&target);
        if after == target {
            Ok(())
        } else {
            Err(SettingError::NotKept.into())
        }
    });
    if let Err(e) = kept {
        return Err(match rollback_entries_since(LEDGER_ID, since, ledger, backend) {
            0 => e,
            n => SettingError::NotKeptNotUndone(n).into(),
        }
        .into());
    }
    Ok(DnsOutcome { changed: true, lookup_ok: backend.test_dns_lookup() })
}

/// Put DNS back to what it was before WinBlast first changed it. `None` = never changed.
pub fn undo(ledger: &StateLedger, backend: &dyn SystemBackend) -> Result<Option<usize>> {
    let _lock = mutation_guard();
    undo_tweak_with(LEDGER_ID, ledger, backend)
}

/// Restore one undo entry (called by the engine's rollback).
pub(crate) fn restore(guid: &str, original: &str, backend: &dyn SystemBackend) -> Result<()> {
    let s: DnsSnapshot = serde_json::from_str(original)?;
    write(guid, &s, backend)
}
