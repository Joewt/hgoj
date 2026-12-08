param(
  [Parameter(Mandatory=$true)][string]$StageDir,
  [Parameter(Mandatory=$true)][string]$Thumbprint,
  [string]$TimestampUrl = "http://timestamp.digicert.com"
)

$ErrorActionPreference = "Stop"

Write-Host "==> Signing all .exe and .dll binaries under $StageDir..."
Get-ChildItem -Path $StageDir -Recurse -Include *.exe,*.dll | ForEach-Object {
  & signtool.exe sign /sha1 $Thumbprint /fd SHA256 /tr $TimestampUrl /td SHA256 $_.FullName
  if ($LASTEXITCODE -ne 0) {
    throw "signtool failed on $($_.FullName)"
  }
}

Write-Host "==> Windows per-file signing completed."
