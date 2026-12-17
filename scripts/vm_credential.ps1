# VM test account credential for the VM test scripts, kept outside the repository.
#
# The first run asks for the password once. Only after the VM accepts it is it saved with
# Export-Clixml: Windows encrypts it with DPAPI, so only this Windows account on this PC can read
# it back. Later runs start without a prompt. A saved password the VM rejects is deleted.
$VmCredentialFile = 'D:\Hive\Keys\WinBlast0\vm-test-credential.xml'

function Get-VmCredential([string]$User = 'test') {
    if (Test-Path $VmCredentialFile) {
        $c = Import-Clixml $VmCredentialFile
        if ($c.UserName -eq $User) { return $c }
    }
    Get-Credential -UserName $User -Message "Password of '$User' inside the VM (saved encrypted once the VM accepts it)"
}

# Call after the VM accepted the credential.
function Save-VmCredential($Credential) {
    New-Item -ItemType Directory -Force (Split-Path $VmCredentialFile) | Out-Null
    $Credential | Export-Clixml $VmCredentialFile
}

# Call when the VM rejected the credential.
function Remove-VmCredential {
    Remove-Item $VmCredentialFile -ErrorAction SilentlyContinue
}
