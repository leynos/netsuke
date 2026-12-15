# Install the producer MSI on its native architecture and verify its affordances.
param(
    [Parameter(Mandatory)][string]$Msi,
    [Parameter(Mandatory)][ValidateSet('x64', 'arm64')][string]$Architecture,
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$Candidate,
    [Parameter(Mandatory)][string]$ProducerRecord,
    [Parameter(Mandatory)][string]$ReceiptDirectory
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$native = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
if ($native -ine $Architecture) {
    throw "MSI $Architecture needs a native $Architecture runner, got $native"
}
New-Item -ItemType Directory -Force -Path $ReceiptDirectory | Out-Null
$Msi = (Resolve-Path -LiteralPath $Msi).Path
$ReceiptDirectory = (Resolve-Path -LiteralPath $ReceiptDirectory).Path
$digest = (Get-FileHash -LiteralPath $Msi -Algorithm SHA256).Hash.ToLowerInvariant()
$producer = Get-Content -LiteralPath $ProducerRecord -Raw | ConvertFrom-Json
$assetName = [IO.Path]::GetFileName($Msi)
$expectedTarget = if ($Architecture -eq 'arm64') { 'windows-aarch64' } else { 'windows-x86_64' }
if ($producer.commit -ne $Candidate -or $producer.platform -ne 'windows' -or
    $producer.target -ne $expectedTarget -or $producer.assets.$assetName -ne $digest) {
    throw 'Downloaded MSI does not match the candidate producer record'
}
$probe = Join-Path $PSScriptRoot 'windows-installed-package-probe.ps1'
$guide = Join-Path $PSScriptRoot '../docs/users-guide.md'
$programFiles = if ($env:ProgramW6432) { $env:ProgramW6432 } else { $env:ProgramFiles }
$installed = Join-Path $programFiles 'netsuke'
$engine = (Get-Process -Id $PID).Path
$mutations = @(
    'netsuke.exe',
    'Netsuke/Netsuke.psd1',
    'Netsuke/Netsuke.psm1',
    'Netsuke/en-US/Netsuke-help.xml',
    'Netsuke/en-US/about_Netsuke.help.txt',
    'Netsuke/_netsuke.ps1'
)

try {
    $log = Join-Path $ReceiptDirectory 'install.log'
    $process = Start-Process msiexec.exe -Wait -PassThru -ArgumentList @(
        '/i', ('"{0}"' -f $Msi), '/qn', '/norestart', '/l*v', ('"{0}"' -f $log)
    )
    if ($process.ExitCode -notin @(0, 3010)) { throw "MSI installation failed: $($process.ExitCode)" }
    & $engine -NoLogo -NoProfile -NonInteractive -File $probe -Guide $guide -Version $Version
    if ($LASTEXITCODE -ne 0) { throw 'Installed MSI affordance verification failed' }

    foreach ($relative in $mutations) {
        $path = Join-Path $installed $relative
        $backup = "$path.validation-backup"
        Move-Item -LiteralPath $path -Destination $backup
        try {
            $output = & $engine -NoLogo -NoProfile -NonInteractive -File $probe `
                -Guide $guide -Version $Version 2>&1 | Out-String
            if ($LASTEXITCODE -eq 0 -or -not $output.Contains($relative)) {
                throw "MSI mutation was not rejected with its affordance name: $relative"
            }
            Write-Output "PASS: MSI rejects missing $relative"
        } finally {
            Move-Item -LiteralPath $backup -Destination $path
        }
    }
    & $engine -NoLogo -NoProfile -NonInteractive -File $probe -Guide $guide -Version $Version
    if ($LASTEXITCODE -ne 0) { throw 'Restored MSI payload failed verification' }
} finally {
    $log = Join-Path $ReceiptDirectory 'uninstall.log'
    $process = Start-Process msiexec.exe -Wait -PassThru -ArgumentList @(
        '/x', ('"{0}"' -f $Msi), '/qn', '/norestart', '/l*v', ('"{0}"' -f $log)
    )
    if ($process.ExitCode -notin @(0, 1605, 3010)) {
        throw "MSI cleanup failed: $($process.ExitCode)"
    }
}

# Issue a success receipt only after cleanup has also succeeded.
@{
    candidate = $Candidate
    package = [IO.Path]::GetFileName($Msi)
    sha256 = $digest
    architecture = $native
    version = $Version
    outcome = 'success'
    checks = @('binary', 'generated-help', 'about-topic', 'tab-completion')
    rejected_missing_payloads = $mutations
} | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $ReceiptDirectory 'install-result.json')
