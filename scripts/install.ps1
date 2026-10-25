# nvidia-nim-mcp installer (Windows): downloads the binary from GitHub Releases and registers it with Claude Code.
#   irm https://raw.githubusercontent.com/muhammedkalender/nvidia-nim-mcp/main/scripts/install.ps1 | iex
$ErrorActionPreference = 'Stop'

$Repo = if ($env:NIM_MCP_REPO) { $env:NIM_MCP_REPO } else { 'muhammedkalender/nvidia-nim-mcp' }
$Version = if ($env:NIM_MCP_VERSION) { $env:NIM_MCP_VERSION } else { 'latest' }
$BinDir = if ($env:NIM_MCP_BIN_DIR) { $env:NIM_MCP_BIN_DIR } else { Join-Path $env:LOCALAPPDATA 'nvidia-nim-mcp' }

$asset = 'nvidia-nim-mcp-x86_64-pc-windows-msvc.zip'
$base = if ($Version -eq 'latest') { "https://github.com/$Repo/releases/latest/download" } else { "https://github.com/$Repo/releases/download/$Version" }

$tmp = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid())
New-Item -ItemType Directory $tmp | Out-Null
try {
    Write-Host "Downloading $base/$asset"
    Invoke-WebRequest "$base/$asset" -OutFile "$tmp\$asset" -UseBasicParsing
    try {
        Invoke-WebRequest "$base/SHA256SUMS" -OutFile "$tmp\SHA256SUMS" -UseBasicParsing
        $line = Get-Content "$tmp\SHA256SUMS" | Where-Object { $_ -match " $([regex]::Escape($asset))$" }
        $expected = ($line -split ' ')[0]
        $actual = (Get-FileHash "$tmp\$asset" -Algorithm SHA256).Hash.ToLower()
        if ($expected -and $expected -ne $actual) { throw 'SHA256 mismatch!' }
    } catch [System.Net.WebException] { }

    Expand-Archive "$tmp\$asset" -DestinationPath $tmp -Force
    New-Item -ItemType Directory -Force $BinDir | Out-Null
    Copy-Item "$tmp\nvidia-nim-mcp.exe" (Join-Path $BinDir 'nvidia-nim-mcp.exe') -Force
    Write-Host "Installed: $BinDir\nvidia-nim-mcp.exe"

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if ($userPath -notlike "*$BinDir*") {
        [Environment]::SetEnvironmentVariable('Path', "$userPath;$BinDir", 'User')
        Write-Host "Added to PATH (takes effect in new terminals)."
    }

    & (Join-Path $BinDir 'nvidia-nim-mcp.exe') install
} finally {
    Remove-Item -Recurse -Force $tmp
}
