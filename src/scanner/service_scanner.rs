//! Service Control Manager state auditor.
//!
//! State-of-the-art registry inspection of Windows services start types and states.

use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

use crate::scanner::registry_scanner::open_subkey_read_64;

fn start_type_name(st: u32) -> &'static str {
    match st {
        0 => "Boot",
        1 => "System",
        2 => "Automatic",
        3 => "Manual",
        4 => "Disabled",
        _ => "Unknown",
    }
}

/// Outcome of probing a service's `Start` registry value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceStart {
    /// The service key does not exist.
    NotInstalled,
    /// The key exists (or could not be ruled out) but `Start` could not be read.
    Unreadable(String),
    /// The configured start type.
    Start(u32),
}

/// Pure evaluation of a probed service start state. `Unreadable` is never reported as optimized.
pub fn evaluate_service_start_with_kind(
    state: &ServiceStart,
    target_start: u32,
) -> (bool, String, crate::scanner::ScanDetailKind) {
    match state {
        ServiceStart::NotInstalled => evaluate_service_value_with_kind(None, target_start),
        ServiceStart::Start(v) => evaluate_service_value_with_kind(Some(*v), target_start),
        ServiceStart::Unreadable(err) => (
            false,
            format!("Service start type unreadable: {}", err),
            crate::scanner::ScanDetailKind::ServiceUnreadable,
        ),
    }
}

/// Pure evaluation helper for a service start type value with structured detail kind.
pub fn evaluate_service_value_with_kind(
    current: Option<u32>,
    target_start: u32,
) -> (bool, String, crate::scanner::ScanDetailKind) {
    use crate::scanner::ScanDetailKind;

    match current {
        Some(val) if val == target_start => (
            true,
            format!("Optimized ({})", start_type_name(val)),
            ScanDetailKind::ServiceOptimized { mode: val },
        ),
        Some(val) => (
            false,
            format!(
                "Current: {} (Target: {})",
                start_type_name(val),
                start_type_name(target_start)
            ),
            ScanDetailKind::ServiceCurrent {
                current: val,
                target: target_start,
            },
        ),
        None => {
            if target_start == 3 || target_start == 4 {
                (
                    true,
                    "Service not installed".to_string(),
                    ScanDetailKind::ServiceNotInstalled,
                )
            } else {
                (
                    false,
                    "Service absent from system".to_string(),
                    ScanDetailKind::ServiceAbsent,
                )
            }
        }
    }
}

/// Pure evaluation helper for a service start type value.
pub fn evaluate_service_value(current: Option<u32>, target_start: u32) -> (bool, String) {
    let (is_opt, msg, _) = evaluate_service_value_with_kind(current, target_start);
    (is_opt, msg)
}

/// State-of-the-art service evaluation against live Windows Registry.
pub fn evaluate_service(
    service_name: &str,
    target_start: u32,
    _default_start: u32,
) -> (bool, String) {
    let (opt, msg, _) =
        evaluate_service_start_with_kind(&probe_service_start_type(service_name), target_start);
    (opt, msg)
}

/// Check if a service's start type matches the expected value.
#[allow(dead_code)]
pub fn check_service_start_type(service_name: &str, expected_start_type: u32) -> bool {
    evaluate_service(service_name, expected_start_type, 2).0
}

/// Probe a service's start type, distinguishing a missing service from an unreadable one.
pub fn probe_service_start_type(service_name: &str) -> ServiceStart {
    let clean = service_name.trim();
    if clean.is_empty() || clean.contains(['\\', '/', '\0']) {
        return ServiceStart::NotInstalled;
    }
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let path = format!("SYSTEM\\CurrentControlSet\\Services\\{}", clean);
    let key = match open_subkey_read_64(&hklm, &path) {
        Ok(k) => k,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return ServiceStart::NotInstalled,
        Err(e) => return ServiceStart::Unreadable(e.to_string()),
    };
    match key.get_value::<u32, _>("Start") {
        Ok(v) => ServiceStart::Start(v),
        Err(e) => ServiceStart::Unreadable(e.to_string()),
    }
}

/// Read the current start type of a service from the registry (`None` if absent OR unreadable;
/// use `probe_service_start_type` to tell them apart).
pub fn get_service_start_type(service_name: &str) -> Option<u32> {
    match probe_service_start_type(service_name) {
        ServiceStart::Start(v) => Some(v),
        _ => None,
    }
}

/// Installed, not disabled services that declare a dependency on each of `services`
/// (lower-case name -> service names). One pass over the service list.
pub fn dependents(services: &[&str]) -> std::collections::HashMap<String, Vec<String>> {
    let wanted: Vec<String> = services.iter().map(|s| s.trim().to_lowercase()).collect();
    let mut out: std::collections::HashMap<String, Vec<String>> = Default::default();
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(root) = open_subkey_read_64(&hklm, "SYSTEM\\CurrentControlSet\\Services") else {
        return out;
    };
    for name in root.enum_keys().flatten() {
        let Ok(key) = open_subkey_read_64(&root, &name) else { continue };
        let Ok(needs) = key.get_value::<Vec<String>, _>("DependOnService") else { continue };
        if key.get_value::<u32, _>("Start").unwrap_or(4) >= 4 {
            continue;
        }
        for n in needs.iter().map(|n| n.trim().to_lowercase()).filter(|n| wanted.contains(n)) {
            out.entry(n).or_default().push(name.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_evaluate_service_start_enum() {
        let (o, m, _) = evaluate_service_start_with_kind(&ServiceStart::NotInstalled, 4);
        assert!(o && m == "Service not installed");
        let (o, _, _) = evaluate_service_start_with_kind(&ServiceStart::Start(4), 4);
        assert!(o);
        let (o, m, _) =
            evaluate_service_start_with_kind(&ServiceStart::Unreadable("denied".into()), 4);
        assert!(!o && m.contains("unreadable") && m.contains("denied"));
        let (o, _, _) =
            evaluate_service_start_with_kind(&ServiceStart::Unreadable("x".into()), 3);
        assert!(!o);
    }

    #[test]
    fn test_evaluate_absent_optional_service() {
        assert_eq!(
            evaluate_service_value(None, 3),
            (true, "Service not installed".to_string())
        );
        assert_eq!(
            evaluate_service_value(None, 4),
            (true, "Service not installed".to_string())
        );
        assert!(!evaluate_service_value(None, 2).0);
    }

    #[test]
    fn test_evaluate_service_value_with_kind_all_branches() {
        use crate::scanner::ScanDetailKind;

        assert_eq!(
            evaluate_service_value_with_kind(Some(4), 4),
            (
                true,
                "Optimized (Disabled)".to_string(),
                ScanDetailKind::ServiceOptimized { mode: 4 },
            )
        );
        assert_eq!(
            evaluate_service_value_with_kind(Some(2), 4),
            (
                false,
                "Current: Automatic (Target: Disabled)".to_string(),
                ScanDetailKind::ServiceCurrent {
                    current: 2,
                    target: 4,
                },
            )
        );
        assert_eq!(
            evaluate_service_value_with_kind(None, 4),
            (
                true,
                "Service not installed".to_string(),
                ScanDetailKind::ServiceNotInstalled,
            )
        );
        assert_eq!(
            evaluate_service_value_with_kind(None, 2),
            (
                false,
                "Service absent from system".to_string(),
                ScanDetailKind::ServiceAbsent,
            )
        );
    }
}
