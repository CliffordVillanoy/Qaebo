<#
Smoke test for a bundled llama-server (SPEC-007). No model is needed.
Copies the folder to a clean temp folder, starts llama-server.exe on a free loopback port with a token, then checks:
  1. /health answers 200 with the token
  2. /v1/models answers 401 without the token
  3. every listening socket of the process is on 127.0.0.1
  4. after stop, no llama-server process from that folder is left
Usage: powershell -NoProfile -File smoke-llama.ps1 -Dir <folder with llama-server.exe> [-Work <parent for the temp copy>]
Exit code 0 = pass, 1 = fail.
#>
param(
  [Parameter(Mandatory = $true)][string]$Dir,
  [string]$Work = [IO.Path]::GetTempPath()
)
$ErrorActionPreference = 'Stop'
$failed = $false
function Check($ok, $name) { if ($ok) { Write-Output "PASS  $name" } else { Write-Output "FAIL  $name"; $script:failed = $true } }

$source = (Resolve-Path -LiteralPath $Dir).Path
if (-not (Test-Path -LiteralPath (Join-Path $source 'llama-server.exe'))) { Write-Output "FAIL  llama-server.exe not found in $source"; exit 1 }
$temp = Join-Path (Resolve-Path -LiteralPath $Work).Path ("qaebo-smoke-" + [guid]::NewGuid().ToString('N'))
Copy-Item -LiteralPath $source -Destination $temp -Recurse
$exe = Join-Path $temp 'llama-server.exe'

$listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
$listener.Start(); $port = $listener.LocalEndpoint.Port; $listener.Stop()
$token = -join ((1..32) | ForEach-Object { '{0:x2}' -f (Get-Random -Maximum 256) })
$env:LLAMA_API_KEY = $token
$proc = Start-Process -FilePath $exe -ArgumentList @('--host', '127.0.0.1', '--port', $port) -WorkingDirectory $temp -PassThru -WindowStyle Hidden

function Status($path, $withToken) {
  try {
    $headers = @{}; if ($withToken) { $headers['Authorization'] = "Bearer $token" }
    (Invoke-WebRequest -Uri "http://127.0.0.1:$port$path" -Headers $headers -UseBasicParsing -TimeoutSec 3).StatusCode
  } catch { if ($_.Exception.Response) { [int]$_.Exception.Response.StatusCode } else { 0 } }
}

try {
  $up = $false
  for ($i = 0; $i -lt 60 -and -not $up; $i++) { if ($proc.HasExited) { break }; $up = (Status '/health' $true) -eq 200; if (-not $up) { Start-Sleep -Milliseconds 500 } }
  Check $up 'health answers 200 with the token'
  if ($up) {
    Check ((Status '/v1/models' $false) -eq 401) '/v1/models answers 401 without the token'
    $addresses = @(Get-NetTCPConnection -OwningProcess $proc.Id -State Listen -ErrorAction SilentlyContinue | ForEach-Object { $_.LocalAddress })
    Check ($addresses.Count -gt 0 -and -not ($addresses | Where-Object { $_ -ne '127.0.0.1' })) "listens on 127.0.0.1 only ($($addresses -join ', '))"
  }
} finally {
  if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
  $proc.WaitForExit(10000) | Out-Null
  Start-Sleep -Milliseconds 500
  $left = @(Get-Process -Name 'llama-server' -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($temp, [StringComparison]::OrdinalIgnoreCase) })
  Check ($left.Count -eq 0) 'no llama-server process left after stop'
  Remove-Item Env:LLAMA_API_KEY -ErrorAction SilentlyContinue
  if ($temp.StartsWith((Resolve-Path -LiteralPath $Work).Path, [StringComparison]::OrdinalIgnoreCase)) { Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue }
}
if ($failed) { Write-Output 'SMOKE FAILED'; exit 1 }
Write-Output 'SMOKE PASSED'
