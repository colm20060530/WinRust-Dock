$ErrorActionPreference='Stop'
Set-Location -LiteralPath $PSScriptRoot
$env:CARGO_HOME='D:\Program Files\Rust\cargo'
$env:RUSTUP_HOME='D:\Program Files\Rust\rustup'
$env:Path="$env:CARGO_HOME\bin;$env:Path"
$env:TEMP=$env:TMP=(Split-Path $PSScriptRoot)
$env:CARGO_HTTP_MULTIPLEXING='false'
& .\scripts\build-plugins.ps1
$files=@(Get-Content payload.txt | Where-Object {$_ -match '^[^#]+='} | ForEach-Object {Join-Path "$PSScriptRoot\payload" (($_ -split '=',2)[0].Trim())})
python .\scripts\dock_version.py @files
if($LASTEXITCODE){throw 'version'}
cargo build --locked --release --bin plugin-launcher
if($LASTEXITCODE){throw 'launcher'}
Copy-Item target\release\plugin-launcher.exe .\WinRust.exe -Force
python .\scripts\dock_version.py WinRust.exe
if($LASTEXITCODE){throw 'version'}
Get-Item .\WinRust.exe |ForEach-Object {$_.VersionInfo.ProductVersion}

