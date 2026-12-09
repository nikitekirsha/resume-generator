# Builds the Windows release and packs it as
#   target\package\Resume-Generator-<version>-windows-setup.exe  (per-user installer, Inno Setup)
#   target\package\Resume-Generator-<version>-windows-portable.zip
#
# The one binary, `resume-generator.exe`, is the application and, as `resume-generator.exe mcp`,
# the stdio bridge agents start. It carries its icon as a resource (crates\rg_app\build.rs), so
# the shortcuts and the uninstall entry take the icon from it.
# Needs a Rust toolchain with the Visual Studio C++ tools and the Windows SDK (whose resource
# compiler embeds the icon), and Inno Setup 6 (ISCC on PATH, in its default folder, or named by
# $env:ISCC).
#
# Environment:
#   WINDOWS_CERTIFICATE           base64 of a code-signing .pfx: signs the executable and the
#   WINDOWS_CERTIFICATE_PASSWORD  installer with signtool (the Windows SDK) when both are set.
#   UPDATE_FEED                   owner/repository whose releases are the updates (default: this
#                               repository).
#   PACKAGE_OUTPUT                where the packages go (default target\package).
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$output = if ($env:PACKAGE_OUTPUT) { $env:PACKAGE_OUTPUT } else { Join-Path $root 'target\package' }
$version = (Select-String -Path (Join-Path $root 'crates\rg_app\Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
$icon = Join-Path $root 'crates\rg_app\icons\windows\app_icon.ico'
$bundle = Join-Path $root 'target\package-windows\bundle'
New-Item -ItemType Directory -Force -Path $output | Out-Null

function Invoke-Checked([scriptblock]$command) {
  & $command
  if ($LASTEXITCODE -ne 0) { throw "Failed: $command" }
}

Write-Host '==> Application'
# UPDATE_FEED, when set, is read by the compiler.
Push-Location $root
Invoke-Checked { cargo build --release --locked -p rg_app }
Pop-Location
if (Test-Path $bundle) { Remove-Item -Recurse -Force $bundle }
New-Item -ItemType Directory -Force -Path $bundle | Out-Null
Copy-Item (Join-Path $root 'target\release\resume-generator.exe') $bundle

# The bridge must fail with one clear line when the application is not running. An empty
# APPDATA keeps it away from the person's own application folder.
$empty = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
New-Item -ItemType Directory -Path $empty | Out-Null
$errorFile = Join-Path $empty 'stderr.txt'
$appData = $env:APPDATA
$env:APPDATA = $empty
$process = Start-Process -FilePath (Join-Path $bundle 'resume-generator.exe') `
  -ArgumentList 'mcp' -NoNewWindow -Wait -PassThru `
  -RedirectStandardError $errorFile -RedirectStandardOutput (Join-Path $empty 'stdout.txt')
$env:APPDATA = $appData
$message = @(Get-Content $errorFile)
if ($process.ExitCode -ne 1 -or $message.Count -ne 1 -or $message[0] -notmatch 'not running') {
  throw "The bridge did not fail the way it should without a running app: $message"
}
Write-Host "Bridge without a running app: $($message[0])"
Remove-Item -Recurse -Force $empty

$signing = $env:WINDOWS_CERTIFICATE -and $env:WINDOWS_CERTIFICATE_PASSWORD
$certificate = $null
function Sign-Files([string[]]$files) {
  if (-not $signing) { return }
  $signtool = (Get-Command signtool -ErrorAction SilentlyContinue).Source
  if (-not $signtool) {
    $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\signtool.exe" |
      Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
  }
  Invoke-Checked {
    & $signtool sign /f $certificate /p $env:WINDOWS_CERTIFICATE_PASSWORD /fd sha256 `
      /tr http://timestamp.digicert.com /td sha256 @files
  }
}
if ($signing) {
  Write-Host '==> Signing'
  $certificate = Join-Path ([IO.Path]::GetTempPath()) 'resume-generator-signing.pfx'
  [IO.File]::WriteAllBytes($certificate, [Convert]::FromBase64String($env:WINDOWS_CERTIFICATE))
  Sign-Files @((Join-Path $bundle 'resume-generator.exe'))
}

Write-Host '==> Installer'
$iscc = if ($env:ISCC) { $env:ISCC }
  elseif (Get-Command iscc -ErrorAction SilentlyContinue) { 'iscc' }
  else { "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" }
Invoke-Checked {
  & $iscc "/DVersion=$version" "/DBundleDir=$bundle" "/DOutputDir=$output" `
    "/DIconFile=$icon" `
    (Join-Path $PSScriptRoot 'windows\installer.iss')
}
$installer = Join-Path $output "Resume-Generator-$version-windows-setup.exe"
Sign-Files @($installer)

Write-Host '==> Portable ZIP'
$zip = Join-Path $output "Resume-Generator-$version-windows-portable.zip"
if (Test-Path $zip) { Remove-Item $zip }
Compress-Archive -Path (Join-Path $bundle '*') -DestinationPath $zip
if ($certificate) { Remove-Item -Force $certificate }
Write-Host "Wrote $installer and $zip"
