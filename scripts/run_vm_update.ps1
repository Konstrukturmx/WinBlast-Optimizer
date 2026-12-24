# In-app update test in the Windows 10 VM: an older signed release updates itself to the signed new
# one through its own Download / Install & Restart buttons.
#
# Nothing is published. Inside the VM only, api.github.com and github.com point to a local HTTPS
# server (test certificate trusted in the VM) that serves a "latest release" with the new exe and
# its signed manifest. A UI Automation script clicks the buttons like a user. The VM is put back to
# its checkpoint afterwards. Run it before every release, with the exact files to be published.
#
# Someone must be signed in inside the VM window. Not together with run_vm_wintune.ps1.
param(
    [string]$VMName = 'Windows 10 MSIX packaging environment',
    [string]$User = 'test',
    [int]$Minutes = 10,
    # Folders with winblast0.exe: the release to start from, and the new one with its manifest.
    [string]$Old = 'target\signed-1.9.4',
    [string]$New = 'target\signed-2.0.0',
    [switch]$KeepChanges
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$oldExe = Join-Path $root "$Old\winblast0.exe"
$newExe = Join-Path $root "$New\winblast0.exe"
$newMan = Join-Path $root "$New\winblast0-update.json"
foreach ($f in $oldExe, $newExe, $newMan) { if (-not (Test-Path $f)) { throw "missing $f" } }
# The version comes from the signed manifest, and the manifest must name exactly this file.
$m = (Get-Content $newMan -Raw | ConvertFrom-Json).manifest | ConvertFrom-Json
$ver = [string]$m.version
if ($ver -notmatch '^\d+\.\d+\.\d+$') { throw "unexpected version '$ver' in the manifest" }
$newHash = (Get-FileHash $newExe -Algorithm SHA256).Hash
if ($newHash -ne $m.sha256) { throw 'The manifest does not belong to this winblast0.exe: sign the manifest again.' }
$oldVer = (Get-Item $oldExe).VersionInfo.FileVersion
if (Get-VMSnapshot -VMName $VMName | Where-Object Name -match '^before-(wintune|update)-') {
    throw 'Another VM test is running, or one was cut off and left its checkpoint. Wait for it, or restore the checkpoint first. Nothing was changed.'
}
$vm = Get-VM -Name $VMName
$forVm = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory * 1KB + $vm.MemoryAssigned
if ($forVm -lt 4GB) { throw ('Only {0:N1} GB of memory is free for the VM; the test needs 4 GB. Nothing was changed.' -f ($forVm / 1GB)) }
$out = Join-Path $root "target\vm\update-$(Get-Date -Format yyyyMMdd-HHmmss)"
New-Item -ItemType Directory -Force $out | Out-Null
$log = Join-Path $out 'update.log'
Start-Transcript -Path (Join-Path $out 'transcript.txt') -Force | Out-Null
if ($vm.State -ne 'Running') { Start-VM -Name $VMName; Write-Host 'Starting the VM...' }
. (Join-Path $root 'scripts\vm_credential.ps1')
$cred = Get-VmCredential $User
function Connect-TestVm([switch]$PasswordProven) {
    for ($i = 0; $i -lt 60; $i++) {
        try { return New-PSSession -VMName $VMName -Credential $cred }
        catch {
            if (-not $PasswordProven -and $_.Exception.Message -match 'credential') { throw }
            Start-Sleep -Seconds 5
        }
    }
    throw 'The VM did not answer.'
}
try { Remove-PSSession (Connect-TestVm) } catch { if ($_.Exception.Message -match 'credential') { Remove-VmCredential; Write-Host 'The VM rejected the password; run again and type it.' }; throw }
Save-VmCredential $cred
$snap = "before-update-$(Get-Date -Format yyyyMMdd-HHmmss)"
Checkpoint-VM -Name $VMName -SnapshotName $snap
Write-Host "Checkpoint '$snap' made."
$session = $null
try {
    if ((Get-VM -Name $VMName).State -ne 'Running') { Start-VM -Name $VMName }
    $session = Connect-TestVm -PasswordProven
    Invoke-Command -Session $session { New-Item -ItemType Directory -Force C:\wbupd\app, C:\wbupd\www | Out-Null }
    Copy-Item -ToSession $session -Path $oldExe -Destination 'C:\wbupd\app\winblast0.exe' -Force
    Copy-Item -ToSession $session -Path $newExe -Destination 'C:\wbupd\www\winblast0.exe' -Force
    Copy-Item -ToSession $session -Path $newMan -Destination 'C:\wbupd\www\winblast0-update.json' -Force

    Write-Host 'Setting up the local release server in the VM...'
    Invoke-Command -Session $session {
        $ErrorActionPreference = 'Stop'
        '===== setup'
        $os = Get-CimInstance Win32_OperatingSystem
        "$($os.Caption) $($os.Version)"
        "before: app file version $((Get-Item C:\wbupd\app\winblast0.exe).VersionInfo.FileVersion), served file version $((Get-Item C:\wbupd\www\winblast0.exe).VersionInfo.FileVersion)"
        $c = New-SelfSignedCertificate -DnsName 'api.github.com', 'github.com' -CertStoreLocation Cert:\LocalMachine\My -NotAfter (Get-Date).AddDays(2)
        Export-Certificate -Cert $c -FilePath C:\wbupd\test-ca.cer | Out-Null
        Import-Certificate -FilePath C:\wbupd\test-ca.cer -CertStoreLocation Cert:\LocalMachine\Root | Out-Null
        netsh http delete sslcert ipport=0.0.0.0:443 2>&1 | Out-Null
        netsh http add sslcert ipport=0.0.0.0:443 certhash=$($c.Thumbprint) 'appid={4dc3e181-e14b-4a21-b022-59fc669b0914}' | Out-Null
        Add-Content C:\Windows\System32\drivers\etc\hosts "`r`n127.0.0.1 api.github.com`r`n127.0.0.1 github.com`r`n"
        ipconfig /flushdns | Out-Null

        @'
$exe = 'C:\wbupd\www\winblast0.exe'; $man = 'C:\wbupd\www\winblast0-update.json'
$base = 'https://github.com/Konstrukturmx/WinBlast-Optimizer/releases/download/vVERSION/'
$rel = [ordered]@{
  tag_name = 'vVERSION'; name = 'WinBlast Optimizer VERSION (VM test)'; body = 'VM update test'
  html_url = 'https://github.com/Konstrukturmx/WinBlast-Optimizer/releases/tag/vVERSION'; published_at = '2026-12-24T00:00:00Z'
  assets = @(
    [ordered]@{ name = 'winblast0.exe'; size = (Get-Item $exe).Length; browser_download_url = $base + 'winblast0.exe' },
    [ordered]@{ name = 'winblast0-update.json'; size = (Get-Item $man).Length; browser_download_url = $base + 'winblast0-update.json' }
  )
} | ConvertTo-Json -Depth 5
$l = New-Object System.Net.HttpListener
$l.Prefixes.Add('https://+:443/')
$l.Start()
Add-Content C:\wbupd\server.log "$(Get-Date -Format HH:mm:ss) listening"
while ($l.IsListening) {
  $ctx = $l.GetContext(); $p = $ctx.Request.Url.AbsolutePath; $h = $ctx.Request.Url.Host; $r = $ctx.Response
  try {
    if ($p -eq '/repos/Konstrukturmx/WinBlast-Optimizer/releases/latest') { $b = [Text.Encoding]::UTF8.GetBytes($rel); $r.ContentType = 'application/json' }
    elseif ($p -eq '/Konstrukturmx/WinBlast-Optimizer/releases/download/vVERSION/winblast0.exe') { $b = [IO.File]::ReadAllBytes($exe) }
    elseif ($p -eq '/Konstrukturmx/WinBlast-Optimizer/releases/download/vVERSION/winblast0-update.json') { $b = [IO.File]::ReadAllBytes($man) }
    else { $r.StatusCode = 404; $b = [byte[]]@() }
    Add-Content C:\wbupd\server.log "$(Get-Date -Format HH:mm:ss) $($ctx.Request.HttpMethod) $h$p -> $($r.StatusCode) $($b.Length) bytes"
    $r.ContentLength64 = $b.Length; $r.OutputStream.Write($b, 0, $b.Length)
  } catch { Add-Content C:\wbupd\server.log "error: $_" }
  $r.Close()
}
'@.Replace('VERSION', $using:ver) | Set-Content C:\wbupd\server.ps1
        $sa = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument '-NoProfile -ExecutionPolicy Bypass -File C:\wbupd\server.ps1'
        $sp = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest
        Register-ScheduledTask -TaskName WbUpdServer -Action $sa -Principal $sp -Force | Out-Null
        Start-ScheduledTask -TaskName WbUpdServer
        for ($i = 0; $i -lt 30 -and -not (Test-Path C:\wbupd\server.log); $i++) { Start-Sleep 1 }
        Start-Sleep 2
        '----- the server as curl sees it'
        $j = & curl.exe -s -f --max-time 20 https://api.github.com/repos/Konstrukturmx/WinBlast-Optimizer/releases/latest
        if ($LASTEXITCODE -ne 0) { "release query FAILED, curl exit $LASTEXITCODE"; & curl.exe -sS -v --max-time 20 https://api.github.com/repos/Konstrukturmx/WinBlast-Optimizer/releases/latest 2>&1 | Select-Object -Last 15 }
        else { "release query ok: tag $(($j | ConvertFrom-Json).tag_name)" }
        "download: $(& curl.exe -s -o NUL -w '%{http_code} %{size_download}' --max-time 60 https://github.com/Konstrukturmx/WinBlast-Optimizer/releases/download/v$($using:ver)/winblast0-update.json)"

        @'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class M {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
[void][M]::SetProcessDPIAware()
Add-Type -AssemblyName System.Drawing
$shot = 0
function Shot($tag) {
  try {
    $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
  } catch { Add-Type -AssemblyName System.Windows.Forms; $b = [System.Windows.Forms.SystemInformation]::VirtualScreen }
  try {
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.X, $b.Y, 0, 0, $bmp.Size)
    $script:shot++; $f = "C:\wbupd\shot-$($script:shot)-$tag.png"; $bmp.Save($f); $g.Dispose(); $bmp.Dispose(); L "  screenshot $f"
  } catch { L "  screenshot failed: $($_.Exception.Message)" }
}
$log = 'C:\wbupd\drive.log'
function L($m) { Add-Content $log "$(Get-Date -Format HH:mm:ss) $m" }
$A = [System.Windows.Automation.AutomationElement]
$isButton = New-Object System.Windows.Automation.PropertyCondition($A::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
function Press($el, $hwnd) {
  try { $el.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke(); L "  invoked '$($el.Current.Name)'"; return }
  catch { L "  no invoke ($($_.Exception.Message)); clicking" }
  [void][M]::SetForegroundWindow($hwnd)
  $r = $el.Current.BoundingRectangle
  [void][M]::SetCursorPos([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2))
  [M]::mouse_event(2, 0, 0, 0, [IntPtr]::Zero); [M]::mouse_event(4, 0, 0, 0, [IntPtr]::Zero)
  L "  clicked '$($el.Current.Name)'"
}
$deadline = (Get-Date).AddMinutes(MINUTES)
$downloaded = $false; $restartAt = $null; $lastPress = [datetime]::MinValue; $presses = 0; $seen = ''; $seenText = ''
$isText = New-Object System.Windows.Automation.PropertyCondition($A::ControlTypeProperty, [System.Windows.Automation.ControlType]::Text)
L 'driver started'
while ((Get-Date) -lt $deadline) {
  if ($restartAt) {
    $news = @(Get-Process winblast0 -ErrorAction SilentlyContinue | Where-Object { $_.StartTime -gt $restartAt })
    foreach ($p in $news) {
      $v = try { $p.MainModule.FileVersionInfo.FileVersion } catch { "unreadable: $($_.Exception.Message)" }
      L "new process $($p.Id) path $(try { $p.MainModule.FileName } catch { '?' }) version $v window '$($p.MainWindowTitle)'"
      if ($p.MainWindowTitle -and $v -eq 'VERSION.0') {
        # It must also stay open, not only show a window once.
        Start-Sleep 20; Shot 'new'
        if (Get-Process -Id $p.Id -ErrorAction SilentlyContinue) { L 'RESULT: the new program is running with a window' } else { L 'RESULT: the new program closed again' }
        Set-Content C:\wbupd\drive.done 'done'; exit
      }
    }
  }
  foreach ($p in @(Get-Process winblast0 -ErrorAction SilentlyContinue)) {
    if ($p.MainWindowHandle -eq [IntPtr]::Zero) { continue }
    try {
      $w = $A::FromHandle($p.MainWindowHandle)
      $names = @($w.FindAll([System.Windows.Automation.TreeScope]::Descendants, $isButton) | ForEach-Object { $_.Current.Name })
      $now = "window '$($p.MainWindowTitle)': " + (($names | Where-Object { $_ -match '(?i)updat|restart|install' }) -join ' | ')
      if ($now -ne $seen) { L $now; $seen = $now }
      $texts = (@($w.FindAll([System.Windows.Automation.TreeScope]::Descendants, $isText) | ForEach-Object { $_.Current.Name }) | Where-Object { $_ -match '(?i)updat|download|restart|install|fail|verif|check|ready|\d+\.\d+\.\d+' }) -join ' | '
      if ($texts -ne $seenText) { L "  text: $texts"; $seenText = $texts }
      foreach ($b in $w.FindAll([System.Windows.Automation.TreeScope]::Descendants, $isButton)) {
        $n = $b.Current.Name
        if ($b.Current.IsOffscreen) { continue }
        if (-not $downloaded -and $n -eq 'Download & Install Update') { L 'pressing Download & Install Update'; Press $b $p.MainWindowHandle; $downloaded = $true; break }
        if ($n -eq 'Install & Restart Now' -and $presses -lt 10 -and ((Get-Date) - $lastPress).TotalSeconds -ge 20) {
          $presses++; L "pressing Install & Restart Now (try $presses) at $($b.Current.BoundingRectangle) enabled=$($b.Current.IsEnabled)"
          if ($presses -le 3) { Shot "before$presses" }
          if (-not $restartAt) { $restartAt = Get-Date }
          $lastPress = Get-Date; Press $b $p.MainWindowHandle
          Start-Sleep 3; if ($presses -le 3) { Shot "after$presses" }
          break
        }
      }
    } catch { L "uia error: $($_.Exception.Message)" }
  }
  Start-Sleep 2
}
L 'RESULT: timed out'
Set-Content C:\wbupd\drive.done 'timeout'
'@.Replace('MINUTES', "$using:Minutes").Replace('VERSION', $using:ver) | Set-Content C:\wbupd\drive.ps1
    } 2>&1 | Tee-Object -FilePath $log -Append

    Write-Host "Starting WinBlast $oldVer on the VM desktop and pressing its update buttons (up to $Minutes minutes)..."
    Invoke-Command -Session $session -ArgumentList $Minutes {
        param($minutes)
        '===== update run'
        $who = (Get-CimInstance Win32_ComputerSystem).UserName
        # A sign-in through the enhanced session (Remote Desktop) has no console user.
        if (-not $who) {
            $owner = Get-CimInstance Win32_Process -Filter "Name='sihost.exe' OR Name='explorer.exe'" |
                Where-Object { $_.SessionId -ne 0 } | Select-Object -First 1 | Invoke-CimMethod -MethodName GetOwner
            if ($owner.User) { $who = "$($owner.Domain)\$($owner.User)" }
        }
        if (-not $who) { 'Nobody is signed in inside the VM window: NOT run.'; return }
        "signed in: $who"
        $p = New-ScheduledTaskPrincipal -UserId $who -LogonType Interactive -RunLevel Highest
        Register-ScheduledTask -TaskName WbUpdApp -Action (New-ScheduledTaskAction -Execute 'C:\wbupd\app\winblast0.exe') -Principal $p -Force | Out-Null
        Register-ScheduledTask -TaskName WbUpdDrive -Action (New-ScheduledTaskAction -Execute 'powershell.exe' -Argument '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File C:\wbupd\drive.ps1') -Principal $p -Force | Out-Null
        Start-ScheduledTask -TaskName WbUpdApp
        Start-Sleep 5
        Start-ScheduledTask -TaskName WbUpdDrive
        $end = (Get-Date).AddMinutes($minutes + 1)
        while ((Get-Date) -lt $end -and -not (Test-Path C:\wbupd\drive.done)) { Start-Sleep 5 }
        Start-Sleep 10
        '----- driver'
        if (Test-Path C:\wbupd\drive.log) { Get-Content C:\wbupd\drive.log } else { 'no driver log' }
        '----- server'
        Get-Content C:\wbupd\server.log -ErrorAction SilentlyContinue
        '----- files'
        foreach ($f in 'C:\wbupd\app\winblast0.exe', 'C:\wbupd\app\winblast0.exe.old', 'C:\wbupd\www\winblast0.exe') {
            if (Test-Path $f) { $i = Get-Item $f; "$f  version $($i.VersionInfo.FileVersion)  sha256 $((Get-FileHash $f -Algorithm SHA256).Hash)" } else { "$f  missing" }
        }
        '----- running'
        Get-Process winblast0 -ErrorAction SilentlyContinue | ForEach-Object { "pid $($_.Id) started $($_.StartTime) window '$($_.MainWindowTitle)' $(try { $_.MainModule.FileName } catch { '' })" }
        '----- program log'
        $d = 'C:\ProgramData\WinBlast0\logs'
        if (Test-Path $d) { Get-ChildItem $d -File | ForEach-Object { "--- $($_.FullName)"; Get-Content $_.FullName | Select-String -Pattern 'starting up|update|Update|restart|launch|ERROR|WARN winblast0::core::updater' | ForEach-Object Line | Select-Object -Last 60 } }
        Get-Process winblast0 -ErrorAction SilentlyContinue | Stop-Process -Force
        Unregister-ScheduledTask -TaskName WbUpdApp, WbUpdDrive, WbUpdServer -Confirm:$false -ErrorAction SilentlyContinue
        '----- staged update folder'
        Get-ChildItem C:\ProgramData\WinBlast0\update -ErrorAction SilentlyContinue | ForEach-Object { "$($_.Name) $($_.Length)" }
    } 2>&1 | Tee-Object -FilePath $log -Append
    foreach ($f in @(Invoke-Command -Session $session { Get-ChildItem C:\wbupd\shot-*.png -ErrorAction SilentlyContinue | ForEach-Object FullName })) {
        Copy-Item -FromSession $session -Path $f -Destination $out -Force
    }
    Write-Host "Screenshots: $out"
    # The verdict: the new program stayed open, and the installed file is exactly the signed one.
    $text = Get-Content $log -Raw
    $ran = $text -match 'RESULT: the new program is running with a window'
    $same = $text -match ('(?m)^C:\\wbupd\\app\\winblast0\.exe  version ' + [regex]::Escape("$ver.0") + "  sha256 $newHash")
    $verdict = if ($ran -and $same) { "PASSED: $oldVer updated itself to $ver" } else { "FAILED: new program running: $ran, installed file is the signed one: $same" }
    "===== $verdict" | Tee-Object -FilePath $log -Append
}
finally {
    if ($session) { Remove-PSSession $session }
    if ($KeepChanges) { Write-Host "Left as it is; checkpoint '$snap' is there to go back to." }
    else {
        Restore-VMSnapshot -VMName $VMName -Name $snap -Confirm:$false
        Remove-VMSnapshot -VMName $VMName -Name $snap
        if ((Get-VM -Name $VMName).State -ne 'Running') { Start-VM -Name $VMName }
        Write-Host 'VM put back to its state before the test.'
    }
}
Write-Host "Log: $log"
Stop-Transcript | Out-Null
