# Exercise the installed MSI payload in a fresh PowerShell process.
param(
    [Parameter(Mandatory)][string]$Guide,
    [Parameter(Mandatory)][string]$Version
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$programFiles = if ($env:ProgramW6432) { $env:ProgramW6432 } else { $env:ProgramFiles }
$installed = Join-Path $programFiles 'netsuke'
$required = @(
    'netsuke.exe',
    'Netsuke/Netsuke.psd1',
    'Netsuke/Netsuke.psm1',
    'Netsuke/en-US/Netsuke-help.xml',
    'Netsuke/en-US/about_Netsuke.help.txt',
    'Netsuke/_netsuke.ps1'
)
foreach ($relative in $required) {
    if (-not (Test-Path -LiteralPath (Join-Path $installed $relative) -PathType Leaf)) {
        throw "MSI missing required affordance: $relative"
    }
}
$actual = & (Join-Path $installed 'netsuke.exe') --version
if ($LASTEXITCODE -ne 0 -or $actual -ne "netsuke $Version") {
    throw "Installed MSI binary returned '$actual', expected netsuke $Version"
}

# Execute the published import verbatim so changes to the guide affect the test.
$text = Get-Content -LiteralPath $Guide -Raw
$pattern = '(?ms)<!-- tested-example: guide-windows-help-install -->\s*```powershell\r?\n(.*?)\r?\n```'
$fences = [regex]::Matches($text, $pattern)
if ($fences.Count -ne 1) { throw 'Expected one documented Windows help import' }
. ([scriptblock]::Create($fences[0].Groups[1].Value))

$help = Get-Help Netsuke -Full
# Orthohelp emits the synopsis in command:details and the options in syntax.
# A wrapper stub cannot supply Netsuke's manifest controls.
if ($help.Synopsis -notmatch 'Ninja' -or
    '--manifest-evaluation-fuel' -notin $help.syntax.syntaxItem[0].parameter.name) {
    throw 'MSI missing generated Get-Help Netsuke -Full content'
}
if ((Get-Help about_Netsuke | Out-String) -notmatch 'Ninja') {
    throw 'MSI missing about_Netsuke help'
}
if ('build' -notin (TabExpansion2 'netsuke bu' 10).CompletionMatches.CompletionText) {
    throw 'MSI missing native completion for netsuke bu'
}
Write-Output 'PASS: installed MSI binary, generated help, about topic and tab completion'
