# Builds the Windows release and packs it as
#   build\packages\Resume-Generator-<version>-windows-setup.exe  (per-user installer, Inno Setup)
#   build\packages\Resume-Generator-<version>-windows-portable.zip
#
# The stdio bridge (`resume-generator.exe`, crate rg_mcp) is copied next to `resume_generator.exe`.
# Needs Flutter, a Rust toolchain and Inno Setup 6 (ISCC on PATH, in its default folder, or named
# by $env:ISCC).
#
# Environment:
#   WINDOWS_CERTIFICATE           base64 of a code-signing .pfx: signs the executables and the
#   WINDOWS_CERTIFICATE_PASSWORD  installer with signtool (the Windows SDK) when both are set.
#   UPDATE_FEED                   owner/repository: turns update checks on in this build.
#   PACKAGE_OUTPUT                where the packages go (default build\packages).
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$desktop = Join-Path $root 'apps\desktop'
$output = if ($env:PACKAGE_OUTPUT) { $env:PACKAGE_OUTPUT } else { Join-Path $root 'build\packages' }
$version = (Select-String -Path (Join-Path $desktop 'pubspec.yaml') -Pattern '^version:\s*([^\s+]+)').Matches[0].Groups[1].Value
$bundle = Join-Path $desktop 'build\windows\x64\runner\Release'
New-Item -ItemType Directory -Force -Path $output | Out-Null

function Invoke-Checked([scriptblock]$command) {
  & $command
  if ($LASTEXITCODE -ne 0) { throw "Failed: $command" }
}

Write-Host '==> Bridge'
Push-Location (Join-Path $root 'core')
Invoke-Checked { cargo build --release --locked -p rg_mcp --bin resume-generator }
Pop-Location

Write-Host '==> Application'
$arguments = @('build', 'windows', '--release')
if ($env:UPDATE_FEED) { $arguments += "--dart-define=UPDATE_FEED=$($env:UPDATE_FEED)" }
Push-Location $desktop
Invoke-Checked { flutter @arguments }
Pop-Location
Copy-Item (Join-Path $root 'core\target\release\resume-generator.exe') $bundle -Force

# The bridge must fail with one clear line when the application is not running.
$empty = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
New-Item -ItemType Directory -Path $empty | Out-Null
$errorFile = Join-Path $empty 'stderr.txt'
$process = Start-Process -FilePath (Join-Path $bundle 'resume-generator.exe') `
  -ArgumentList 'mcp', '--folder', "`"$empty`"" -NoNewWindow -Wait -PassThru `
  -RedirectStandardError $errorFile -RedirectStandardOutput (Join-Path $empty 'stdout.txt')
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
  Sign-Files @((Join-Path $bundle 'resume_generator.exe'), (Join-Path $bundle 'resume-generator.exe'))
}

Write-Host '==> Installer'
$iscc = if ($env:ISCC) { $env:ISCC }
  elseif (Get-Command iscc -ErrorAction SilentlyContinue) { 'iscc' }
  else { "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" }
Invoke-Checked {
  & $iscc "/DVersion=$version" "/DBundleDir=$bundle" "/DOutputDir=$output" `
    "/DIconFile=$(Join-Path $desktop 'windows\runner\resources\app_icon.ico')" `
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
