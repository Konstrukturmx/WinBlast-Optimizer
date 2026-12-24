# Runs the VM tests (every program in target\vm: Windows settings, fan modes, undo, sensors) in a Hyper-V VM and brings the log back.
#
# Start it in an ELEVATED PowerShell 7 window. It asks for the VM account's password; the password
# stays in memory and is never written anywhere. The VM gets a checkpoint first and is put back to
# it at the end, so its current state is not lost.
param(
    [string]$VMName = 'Windows 10 MSIX packaging environment',
    [string]$User = 'test',
    # Only tests whose name contains this.
    [string]$Filter = "",
    # Of the main part only the programs whose name contains this; the desktop part always runs.
    [string]$Program = "",
    [switch]$KeepChanges
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$exes = Get-ChildItem (Join-Path $root 'target\vm') -Filter *.exe | Sort-Object Name
$log = Join-Path $root 'target\vm\vm_wintune.log'
# Keeps errors too (for example a refused sign-in). A typed password is never in a transcript.
Start-Transcript -Path ($log -replace 'log$',"$PID.transcript.txt") -Force | Out-Null
$names = @($exes.Name)
if (-not $exes) { throw 'No test programs in target\vm' }
# winblast0.exe must be the RELEASE build: a debug build has a console window and never takes over
# a start-up task. Taking the task over also needs the release signature (the program refuses to
# install an unsigned copy), so that one test runs only with a signed file.
$app = Join-Path $root 'target\vm\winblast0.exe'
$signed = (Test-Path $app) -and [bool](Get-AuthenticodeSignature $app).SignerCertificate
$vm = Get-VM -Name $VMName
# The VM's memory is dynamic: when this PC is short of memory it gets less than it needs, and tests
# become very slow or hang. What it has now counts as available.
$forVm = (Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory * 1KB + $vm.MemoryAssigned
if ($forVm -lt 4GB) {
    Stop-Transcript | Out-Null
    throw ('Only {0:N1} GB of memory is free for the VM; the tests need 4 GB. Close large programs and run this again. Nothing was changed.' -f ($forVm / 1GB))
}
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
# Proves the password before anything is changed. A checkpoint (and a restore) cuts an open
# session, so this one is closed again.
try { Remove-PSSession (Connect-TestVm) } catch { if ($_.Exception.Message -match 'credential') { Remove-VmCredential; Write-Host 'The VM rejected the password; run again and type it.' }; throw }
Save-VmCredential $cred
$snap = "before-wintune-$(Get-Date -Format yyyyMMdd-HHmmss)"
Checkpoint-VM -Name $VMName -SnapshotName $snap
Write-Host "Checkpoint '$snap' made."
$session = $null
try {
    if ((Get-VM -Name $VMName).State -ne 'Running') { Start-VM -Name $VMName }
    $session = Connect-TestVm -PasswordProven
    Invoke-Command -Session $session { New-Item -ItemType Directory -Force C:\wbtune | Out-Null }
    foreach ($exe in $exes) { Copy-Item -ToSession $session -Path $exe.FullName -Destination "C:\wbtune\$($exe.Name)" -Force }
    Write-Host "Running $($exes.Count) test programs (about 10 minutes)..."
    Invoke-Command -Session $session {
        $env:WINBLAST_VM_AGGRESSIVE = '1'
        $filter = $using:Filter
        Set-Location C:\wbtune
        foreach ($name in $using:names) {
            # The program itself is only started by the desktop test below.
            if ($name -like 'winblast0*') { continue }
            # Needs the signed-in user's normal (not elevated) token: runs in the desktop part.
            if ($name -eq 'vm_agent.exe') { continue }
            if ($using:Program -and $name -notlike "*$using:Program*") { continue }
            "===== $name"
            # Only the VM programs run their system tests; the others run as on any PC. The
            # desktop start-up test needs the signed-in user and runs below.
            $extra = if ($name -like 'vm_*') { @('--include-ignored', '--test-threads=1', '--skip', 'vm_autostart_desktop') } else { @() }
            # The other unit tests read the source folder, which is not in the VM.
            # [string[]]: a one-item list would otherwise become a string, and splatting a string passes nothing.
            [string[]]$only = if ($filter) { @($filter) } elseif ($name -eq 'lib_unit.exe') { @('hardware::') } elseif ($name -eq 'core_unit.exe') { @('trust::', 'background::', 'process::', 'logging::') } else { @() }
            # A program that hangs must not stop the run: it is ended after 20 minutes.
            $watch = Start-Job -ArgumentList ($name -replace '\.exe$') {
                param($program)
                Start-Sleep 1200
                Stop-Process -Name $program -Force
            }
            $started = Get-Date
            & ".\$name" @only @extra --nocapture 2>&1 | ForEach-Object { "$_" }
            if (((Get-Date) - $started).TotalSeconds -ge 1200) { "ENDED after 20 minutes: $name did not finish" }
            Remove-Job $watch -Force
            "===== $name exit code $LASTEXITCODE"
        }
    } | Tee-Object -FilePath $log
    # Pointer, menu and animation values belong to the desktop, which a remote session does not
    # have: this test runs again as a task of the user who is signed in inside the VM window.
    Write-Host 'Running the desktop test...'
    Invoke-Command -Session $session {
        '===== desktop'
        $skip = ''
        if (-not $using:signed) {
            'vm_autostart_desktop_newer_copy_takes_the_task: NOT run, winblast0.exe is not signed.'
            $skip = '--skip vm_autostart_desktop_newer'
        }
        $who = (Get-CimInstance Win32_ComputerSystem).UserName
        # A sign-in through the enhanced session (Remote Desktop) has no console user: take the
        # owner of a process every signed-in desktop has. Explorer may just be restarting after the
        # Instant Mode tests, so the shell host processes count too.
        if (-not $who) {
            $owner = Get-CimInstance Win32_Process -Filter "Name='sihost.exe' OR Name='taskhostw.exe' OR Name='ctfmon.exe' OR Name='explorer.exe'" |
                Where-Object { $_.SessionId -ne 0 } | Select-Object -First 1 | Invoke-CimMethod -MethodName GetOwner
            if ($owner.User) { $who = "$($owner.Domain)\$($owner.User)" }
        }
        "Signed in: $(if ($who) { $who } else { 'nobody' })"
        if (-not $who) { 'Nobody is signed in inside the VM window: desktop test NOT run.'; return }
        '@echo off', 'set WINBLAST_VM_AGGRESSIVE=1', 'cd /d C:\wbtune',
            'vm_wintune.exe vm_instant --include-ignored --nocapture > desktop.log 2>&1',
            '>> desktop.log echo exit code %ERRORLEVEL%',
            'if exist vm_agent.exe vm_agent.exe --include-ignored --test-threads=1 --nocapture >> desktop.log 2>&1',
            'if exist vm_agent.exe >> desktop.log echo agent exit code %ERRORLEVEL%',
            "if exist winblast0.exe if exist vm_aggressive.exe vm_aggressive.exe vm_autostart_desktop $skip --include-ignored --test-threads=1 --nocapture >> desktop.log 2>&1",
            'if exist winblast0.exe >> desktop.log echo autostart exit code %ERRORLEVEL%',
            # Hidden window, tray icon and Automatic with the real event loop (sandboxed settings).
            'if exist tray_background.exe tray_background.exe --startup >> desktop.log 2>&1',
            'if exist tray_background.exe >> desktop.log echo tray exit code %ERRORLEVEL%',
            'echo done> desktop.done' | Set-Content C:\wbtune\desktop.cmd -Encoding ascii
        $a = New-ScheduledTaskAction -Execute 'cmd.exe' -Argument '/c C:\wbtune\desktop.cmd'
        $p = New-ScheduledTaskPrincipal -UserId $who -LogonType Interactive -RunLevel Highest
        Register-ScheduledTask -TaskName WbDesktopTest -Action $a -Principal $p -Force | Out-Null
        Start-ScheduledTask -TaskName WbDesktopTest
        for ($i = 0; $i -lt 600 -and -not (Test-Path C:\wbtune\desktop.done); $i++) { Start-Sleep 2 }
        if (Test-Path C:\wbtune\desktop.log) { Get-Content C:\wbtune\desktop.log } else { 'Desktop test did not start.' }
    } | Tee-Object -FilePath $log -Append
}
finally {
    if ($session) { Remove-PSSession $session }
    if ($KeepChanges) { Write-Host "Left as it is; checkpoint '$snap' is there to go back to." }
    else {
        Restore-VMSnapshot -VMName $VMName -Name $snap -Confirm:$false
        Remove-VMSnapshot -VMName $VMName -Name $snap
        if ((Get-VM -Name $VMName).State -ne 'Running') { Start-VM -Name $VMName }
        Write-Host 'VM put back to its state before the tests.'
    }
}
Write-Host "Log: $log"
Stop-Transcript | Out-Null
