[CmdletBinding()]
param([switch]$Offline, [switch]$Verify)
$ErrorActionPreference='Stop'
Push-Location $PSScriptRoot
try {
    # Optional path to a portable Rust environment, kept outside version control
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue) -and (Test-Path -LiteralPath '.local/rust-home.txt')) {
        $local = (Get-Content -LiteralPath '.local/rust-home.txt' -Raw).Trim()
        $env:CARGO_HOME = (Resolve-Path -LiteralPath "$local\cargo").Path
        $env:RUSTUP_HOME = (Resolve-Path -LiteralPath "$local\rustup").Path
        $env:RUSTUP_TOOLCHAIN = '1.100.1-x86_64-pc-windows-msvc'
        $env:Path = "$env:RUSTUP_HOME\toolchains\$env:RUSTUP_TOOLCHAIN\bin;$env:Path"
    }
    $options = @('--release', '--locked')
    if ($Offline) { $options += '--offline' }
    if ($Verify) {
        cargo fmt --all -- --check
        if ($LASTEXITCODE) { throw 'rustfmt failed' }
        cargo clippy @options --all-targets -- -D warnings
        if ($LASTEXITCODE) { throw 'clippy failed' }
        cargo test @options
        if ($LASTEXITCODE) { throw 'tests failed' }
    }
    cargo build @options
    if ($LASTEXITCODE) { throw 'build failed' }
    $root = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    $app = Get-Item "$root\release\xproxykit.exe"
    $version = $app.VersionInfo.ProductVersion
    if ($version -notmatch '^v\d{10}$') { throw 'Invalid product version' }
    $out = "dist\XProxyKit-$version-windows-x64"
    New-Item -ItemType Directory -Force -Path $out | Out-Null
    Copy-Item -LiteralPath $app.FullName -Destination "$out\XProxyKit.exe"
    Copy-Item -LiteralPath 'docs\usage.md' -Destination "$out\README.md"
    Copy-Item -LiteralPath 'examples\demo.yaml' -Destination $out
    $ico = Get-ChildItem "$root\release\build\xproxykit*\*\out\XProxyKit.ico","$root\release\build\xproxykit-*\out\XProxyKit.ico" -ErrorAction SilentlyContinue | Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if ($ico) { Copy-Item -LiteralPath $ico.FullName -Destination $out }
    Compress-Archive -LiteralPath $out -DestinationPath "$out.zip" -Force
    Get-FileHash -Algorithm SHA256 -LiteralPath "$out\XProxyKit.exe","$out.zip" | Format-List Path,Hash
} finally {
    Pop-Location
}
