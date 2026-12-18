//! DNS servers and DNS over HTTPS of the adapter that carries the default route.
//!
//! Servers are set with `Set-DnsClientServerAddress`, encryption with the documented
//! `*-DnsClientDohServerAddress` commands (per server, Windows 11). Text that reaches PowerShell is
//! limited to parsed IP addresses, adapter GUIDs and checked `https://` templates.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};

use crate::core::error::{Result, WinBlastError};
use crate::core::process::SilentCommand;

/// Ledger owner of DNS changes.
pub const LEDGER_ID: &str = crate::core::model::DNS_LEDGER_ID;
/// Ledger action kind (`DnsConfig:<adapter GUID>`).
pub const ACTION: &str = "DnsConfig";

/// Encryption settings of one server address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DohServer {
    pub template: String,
    /// Unencrypted DNS is used when encryption fails.
    pub fallback: bool,
    /// Encryption is used whenever this server is configured.
    pub auto: bool,
}

/// What Windows uses now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsState {
    pub guid: String,
    pub alias: String,
    /// Servers set by hand; empty = automatic.
    pub v4: Vec<String>,
    pub v6: Vec<String>,
    pub doh_supported: bool,
    pub doh: BTreeMap<String, DohServer>,
    /// Servers with their own encryption choice in Windows Settings; that choice wins.
    #[serde(default)]
    pub own_choice: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DohMode {
    Off,
    /// With the template Windows knows for the server.
    Automatic,
    Template(String),
}

/// What the user wants. Empty lists = automatic (DHCP).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsWanted {
    pub v4: Vec<String>,
    pub v6: Vec<String>,
    /// `None` leaves encryption as it is.
    pub doh: Option<DohMode>,
    pub fallback: bool,
}

/// Everything a DNS change touches, for undo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DnsSnapshot {
    pub v4: Vec<String>,
    pub v6: Vec<String>,
    /// Server -> its encryption settings; `None` = it had none.
    pub doh: BTreeMap<String, Option<DohServer>>,
}

/// Why a wish cannot be carried out; texts are localized by the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DnsProblem {
    NotIpv4(String),
    NotIpv6(String),
    BadTemplate,
    /// Windows knows no template for this server.
    NoTemplate(String),
    NotSupported,
}

/// A URL that is safe to pass on: `https://`, plain characters only.
pub fn template_ok(t: &str) -> bool {
    t.len() <= 255
        && t.strip_prefix("https://").is_some_and(|r| r.contains('.') && !r.starts_with('/'))
        && t.chars().all(|c| c.is_ascii_alphanumeric() || "-._~:/?#[]@!&()*+,;=%{}".contains(c))
}

impl DnsWanted {
    /// Addresses in Windows' own spelling, or what is wrong with them.
    pub fn checked(&self, now: &DnsState) -> std::result::Result<Self, DnsProblem> {
        let v4 = self
            .v4
            .iter()
            .map(|s| s.trim().parse::<Ipv4Addr>().map(|i| i.to_string()).map_err(|_| DnsProblem::NotIpv4(s.clone())))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let v6 = self
            .v6
            .iter()
            .map(|s| s.trim().parse::<Ipv6Addr>().map(|i| i.to_string()).map_err(|_| DnsProblem::NotIpv6(s.clone())))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        match &self.doh {
            Some(DohMode::Template(_) | DohMode::Automatic) if !now.doh_supported => {
                return Err(DnsProblem::NotSupported);
            }
            Some(DohMode::Template(t)) if !template_ok(t) => return Err(DnsProblem::BadTemplate),
            Some(DohMode::Automatic) => {
                let known = |ip: &&String| now.doh.get(*ip).is_some_and(|d| template_ok(&d.template));
                if let Some(ip) = v4.iter().chain(&v6).find(|ip| !known(ip)) {
                    return Err(DnsProblem::NoTemplate(ip.clone()));
                }
            }
            _ => {}
        }
        Ok(Self { v4, v6, doh: self.doh.clone(), fallback: self.fallback })
    }

    /// The state after this change (only what it touches).
    pub fn target(&self, now: &DnsState) -> DnsSnapshot {
        let mut doh = BTreeMap::new();
        for ip in self.v4.iter().chain(&self.v6) {
            let before = now.doh.get(ip).cloned();
            let after = match (&self.doh, &before) {
                (None, _) => continue,
                (Some(DohMode::Off), Some(d)) => Some(DohServer { auto: false, ..d.clone() }),
                (Some(DohMode::Off), None) => None,
                (Some(DohMode::Automatic), d) => Some(DohServer {
                    template: d.as_ref().map(|d| d.template.clone()).unwrap_or_default(),
                    fallback: self.fallback,
                    auto: true,
                }),
                (Some(DohMode::Template(t)), _) => {
                    Some(DohServer { template: t.clone(), fallback: self.fallback, auto: true })
                }
            };
            if after != before {
                doh.insert(ip.clone(), after);
            }
        }
        DnsSnapshot { v4: self.v4.clone(), v6: self.v6.clone(), doh }
    }
}

impl DnsState {
    /// This state, restricted to the servers `other` touches.
    pub fn snapshot_like(&self, other: &DnsSnapshot) -> DnsSnapshot {
        DnsSnapshot {
            v4: self.v4.clone(),
            v6: self.v6.clone(),
            doh: other.doh.keys().map(|ip| (ip.clone(), self.doh.get(ip).cloned())).collect(),
        }
    }
}

fn guid_ok(g: &str) -> bool {
    g.len() == 38
        && g.starts_with('{')
        && g.ends_with('}')
        && g[1..37].chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

const FIND_DEFAULT: &str = r#"$routes = @(Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue) + @(Get-NetRoute -DestinationPrefix '::/0' -ErrorAction SilentlyContinue) | Where-Object { $_ }
if (-not $routes) { throw 'no adapter has a default route' }
$best = $routes | Sort-Object { $_.RouteMetric + (Get-NetIPInterface -InterfaceIndex $_.ifIndex -AddressFamily $_.AddressFamily).InterfaceMetric } | Select-Object -First 1
$a = Get-NetAdapter -InterfaceIndex $best.ifIndex"#;

const READ: &str = r#"$g = $a.InterfaceGuid.ToLower()
function S($p, $n) { $v = (Get-ItemProperty -LiteralPath $p -ErrorAction SilentlyContinue).$n; if ($v) { @("$v" -split '[,\s]+' | Where-Object { $_ }) } else { @() } }
$t = 'HKLM:\SYSTEM\CurrentControlSet\Services'
$can = [bool](Get-Command Get-DnsClientDohServerAddress -ErrorAction SilentlyContinue)
$doh = @(); if ($can) { $doh = @(Get-DnsClientDohServerAddress -ErrorAction SilentlyContinue | ForEach-Object { @{ ip = "$($_.ServerAddress)"; template = "$($_.DohTemplate)"; fallback = [bool]$_.AllowFallbackToUdp; auto = [bool]$_.AutoUpgrade } }) }
$own = @('Doh', 'Doh6' | ForEach-Object { Get-ChildItem -LiteralPath "$t\Dnscache\InterfaceSpecificParameters\$g\DohInterfaceSettings\$_" -ErrorAction SilentlyContinue | ForEach-Object { $_.PSChildName } })
$o = @{ guid = $g; alias = $a.Name; v4 = @(S "$t\Tcpip\Parameters\Interfaces\$g" NameServer); v6 = @(S "$t\Tcpip6\Parameters\Interfaces\$g" NameServer); doh_supported = $can; doh = $doh; own_choice = $own }
'JSON|' + ($o | ConvertTo-Json -Compress -Depth 4)"#;

fn run(script: &str) -> Result<String> {
    let wrapped = format!("$ErrorActionPreference = 'Stop'\n[Console]::OutputEncoding = [Text.Encoding]::UTF8\ntry {{\n{script}\n}} catch {{ Write-Output ('ERR|' + $_.Exception.Message); exit 1 }}");
    let out = SilentCommand::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &wrapped])
        .output()
        .map_err(|e| WinBlastError::TweakFailed(format!("PowerShell could not be started: {e}")))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if let Some(e) = text.lines().find_map(|l| l.trim().strip_prefix("ERR|")) {
        return Err(WinBlastError::TweakFailed(e.to_string()));
    }
    if !out.status.success() {
        return Err(WinBlastError::TweakFailed(format!("DNS command failed (exit {:?})", out.status.code())));
    }
    Ok(text)
}

fn find_adapter(guid: &str) -> Result<String> {
    if !guid_ok(guid) {
        return Err(WinBlastError::invalid_input("invalid adapter id".to_string()));
    }
    Ok(format!("$a = Get-NetAdapter -IncludeHidden | Where-Object {{ $_.InterfaceGuid -eq '{guid}' }} | Select-Object -First 1\nif (-not $a) {{ throw 'the network adapter is not there' }}"))
}

/// Read the DNS settings of an adapter (`None` = the one with the default route).
pub fn read(guid: Option<&str>) -> Result<DnsState> {
    let find = match guid {
        Some(g) => find_adapter(g)?,
        None => FIND_DEFAULT.to_string(),
    };
    let text = run(&format!("{find}\n{READ}"))?;
    let json = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("JSON|"))
        .ok_or_else(|| WinBlastError::TweakFailed("DNS settings could not be read".into()))?;
    parse(json)
}

fn parse(json: &str) -> Result<DnsState> {
    #[derive(Deserialize)]
    struct Doh {
        ip: String,
        template: String,
        fallback: bool,
        auto: bool,
    }
    #[derive(Deserialize)]
    struct Raw {
        guid: String,
        alias: String,
        v4: Vec<String>,
        v6: Vec<String>,
        doh_supported: bool,
        doh: Vec<Doh>,
        own_choice: Vec<String>,
    }
    let r: Raw = serde_json::from_str(json)?;
    let norm = |s: String| s.trim().parse::<IpAddr>().map(|i| i.to_string()).unwrap_or(s);
    Ok(DnsState {
        guid: r.guid,
        alias: r.alias,
        v4: r.v4.into_iter().map(norm).collect(),
        v6: r.v6.into_iter().map(norm).collect(),
        doh_supported: r.doh_supported,
        doh: r
            .doh
            .into_iter()
            .map(|d| (norm(d.ip), DohServer { template: d.template, fallback: d.fallback, auto: d.auto }))
            .collect(),
        own_choice: r.own_choice.into_iter().map(norm).collect(),
    })
}

/// Set the servers of an adapter; an empty list makes that family automatic.
pub fn write_servers(guid: &str, v4: &[String], v6: &[String]) -> Result<()> {
    let mut script = find_adapter(guid)?;
    script += "\n$i = $a.ifIndex\nSet-DnsClientServerAddress -InterfaceIndex $i -ResetServerAddresses\n";
    for list in [v4, v6] {
        let ips = list
            .iter()
            .map(|s| s.parse::<IpAddr>().map(|i| format!("'{i}'")))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| WinBlastError::invalid_input(e.to_string()))?;
        if !ips.is_empty() {
            script += &format!("Set-DnsClientServerAddress -InterfaceIndex $i -ServerAddresses @({})\n", ips.join(", "));
        }
    }
    script += "Clear-DnsClientCache -ErrorAction SilentlyContinue";
    run(&script).map(|_| ())
}

/// Set (or with `None` remove) the encryption settings of a server.
pub fn write_doh(ip: &str, doh: Option<&DohServer>) -> Result<()> {
    let ip: IpAddr = ip.parse().map_err(|_| WinBlastError::invalid_input("invalid server address".to_string()))?;
    let exists = format!("$e = Get-DnsClientDohServerAddress -ServerAddress '{ip}' -ErrorAction SilentlyContinue\n");
    let script = match doh {
        None => format!("{exists}if ($e) {{ Remove-DnsClientDohServerAddress -ServerAddress '{ip}' }}"),
        Some(d) => {
            if !d.template.is_empty() && !template_ok(&d.template) {
                return Err(WinBlastError::invalid_input("invalid DNS over HTTPS address".to_string()));
            }
            let b = |v: bool| if v { "$true" } else { "$false" };
            format!(
                "{exists}$p = @{{ ServerAddress = '{ip}'; AllowFallbackToUdp = {}; AutoUpgrade = {} }}\nif ('{t}') {{ $p.DohTemplate = '{t}' }} elseif ($e) {{ Remove-DnsClientDohServerAddress -ServerAddress '{ip}'; $e = $null }}\nif ($e) {{ Set-DnsClientDohServerAddress @p }} else {{ Add-DnsClientDohServerAddress @p }}",
                b(d.fallback),
                b(d.auto),
                t = d.template
            )
        }
    };
    run(&script).map(|_| ())
}

/// Whether a name can be resolved right now (waits up to 8 seconds).
pub fn lookup_works() -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        use std::net::ToSocketAddrs;
        let ok = ["www.msftconnecttest.com:80", "www.microsoft.com:443"]
            .iter()
            .any(|h| h.to_socket_addrs().is_ok_and(|mut a| a.next().is_some()));
        let _ = tx.send(ok);
    });
    rx.recv_timeout(std::time::Duration::from_secs(8)).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_https_templates_and_real_adapter_ids_pass() {
        assert!(template_ok("https://dns.quad9.net/dns-query"));
        assert!(template_ok("https://dns.example/dns-query{?dns}"));
        for bad in ["http://dns.example/q", "https://", "https:///x.y", "https://a.b/'; rm", "https://a.b/$x", "https://a.b/`n", "https://a.b/ x", "https://nodot"] {
            assert!(!template_ok(bad), "{bad}");
        }
        assert!(guid_ok("{8bfc595b-5ace-4f69-b217-293b07499842}"));
        for bad in ["", "{x}", "8bfc595b-5ace-4f69-b217-293b07499842", "{8bfc595b-5ace-4f69-b217-293b0749984'}"] {
            assert!(!guid_ok(bad), "{bad}");
            assert!(find_adapter(bad).is_err());
        }
        assert!(write_servers("{8bfc595b-5ace-4f69-b217-293b07499842}", &["1.1.1.1'; x".into()], &[]).is_err());
        assert!(write_doh("1.1.1.1'", None).is_err());
        let d = DohServer { template: "https://a.b/'".into(), fallback: false, auto: true };
        assert!(write_doh("1.1.1.1", Some(&d)).is_err());
    }

    #[test]
    fn powershell_output_is_understood() {
        let s = parse(r#"{"guid":"{a}","alias":"Ethernet","v4":["1.1.1.1"],"v6":["2606:4700:4700:0::1111"],"doh_supported":true,"doh":[{"ip":"2620:fe::fe","template":"https://dns.quad9.net/dns-query","fallback":false,"auto":false}],"own_choice":["1.1.1.1"]}"#).unwrap();
        assert_eq!(s.v6, ["2606:4700:4700::1111"]);
        assert!(s.doh["2620:fe::fe"].template.contains("quad9"));
        assert_eq!(s.own_choice, ["1.1.1.1"]);
    }
}
