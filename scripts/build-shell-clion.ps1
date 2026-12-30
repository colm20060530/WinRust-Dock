# Run as a CLion External Tool with PowerShell 7. All changes to PATH are process-local.
param([Parameter(Mandatory)][string]$CLionHome, [switch]$Test)
$ErrorActionPreference = 'Stop'
$rust = 'D:\Program Files\Rust'
if (Test-Path -LiteralPath "$rust\cargo\bin\cargo.exe") {
    $env:CARGO_HOME = "$rust\cargo"
    $env:RUSTUP_HOME = "$rust\rustup"
    $env:Path = "$env:CARGO_HOME\bin;$env:Path"
}
Remove-Item Env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER -ErrorAction Ignore
$bin = Join-Path $CLionHome 'bin\mingw\bin'
$env:CC = Join-Path $bin 'gcc.exe'
$env:RC = Join-Path $bin 'windres.exe'
foreach ($tool in @($env:CC,$env:RC)) { if (!(Test-Path -LiteralPath $tool)) { throw "Missing $tool" } }
$env:Path = "$bin;$env:Path"
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
# Use a matching CRT and linker for the Rust host build scripts.
$env:RUSTFLAGS = '-C link-self-contained=yes -C linker=rust-lld'
$env:CARGO_PROFILE_RELEASE_LTO = 'off'
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '16'
$root = Split-Path $PSScriptRoot
$parent = Split-Path $root
# MinGW binutils cannot reliably handle non-ASCII output paths.
$drive = 87..68 | ForEach-Object { "$([char]$_):" } | Where-Object { !(Test-Path "$_\") } | Select-Object -First 1
if (!$drive) { throw 'No free drive letter' }
subst.exe $drive $parent
if ($LASTEXITCODE) { throw 'Could not map build directory' }
Push-Location $root
try {
    $env:TEMP = $env:TMP = "$drive\"
    $env:CARGO_TARGET_DIR = "$drive\gnu-target"
    $targets = @('--locked','--release','-p','topbar','-p','rust-explorer','--bin','topbar','--bin','rust-explorer')
    if ($Test) {
        cargo test @targets win_x_letters_sit_on_their_items
        if ($LASTEXITCODE) { throw 'Menu test failed' }
    }
    cargo build @targets
    if ($LASTEXITCODE) { throw 'Build failed' }
    $out = Join-Path $parent 'gnu-target\release'
    python scripts/dock_version.py "$out\topbar.exe" "$out\rust-explorer.exe"
    if ($LASTEXITCODE) { throw 'Resource update failed' }
    Write-Output $out
} finally {
    Pop-Location
    subst.exe $drive /D
}
