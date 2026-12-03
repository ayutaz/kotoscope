#Requires -Version 5.1
<#
.SYNOPSIS
    KotoScope の Windows IME（kotoscope_tip.dll と kotoscope-server.exe）をビルドし、dist\<arch>\ に集める。

.DESCRIPTION
    platforms\windows の独立ワークスペースを cargo build --release --target <triple> でビルドする。

      x64   -> x86_64-pc-windows-msvc   : kotoscope_tip.dll と kotoscope-server.exe
      arm64 -> aarch64-pc-windows-msvc  : kotoscope_tip.dll と kotoscope-server.exe
      x86   -> i686-pc-windows-msvc     : kotoscope_tip.dll のみ
               （32bit アプリに読み込ませる DLL。サーバは 64bit 版を 1 つだけ動かし、32bit 版 DLL もそこへ接続する）

    ARM64X（1 つの DLL で x64 アプリと ARM64 アプリの両方に読み込ませる形式）は作らない。
    Rust だけで ARM64X DLL を作る手順は調査で未確認のため（docs/research/native-ime-platforms.md 1.4）。
    mozc・Weasel のように MSVC の link /machine:arm64x で forwarder DLL を作る方式が候補。

    Windows 上で実行する（MSVC のリンカと Windows SDK が要る）。
    x64 の Windows で arm64 を作るには Visual Studio の「MSVC ARM64 ビルドツール」も要る。
    状態: 作成済み・実機確認待ち（Windows 上で実行していない）。

.PARAMETER Arch
    ビルドするアーキテクチャ（x64, arm64, x86 の組み合わせ）。既定は x64 と arm64。

.PARAMETER OutDir
    成果物を集めるディレクトリ。既定は platforms\windows\dist。<OutDir>\<arch>\ に置く。

.PARAMETER NoRustupTargetAdd
    足りない rustup のターゲットを自動で追加せず、案内だけして止める。

.PARAMETER Locked
    cargo に --locked を渡す（Cargo.lock を更新させない。リリース用）。

.EXAMPLE
    .\platforms\windows\scripts\build.ps1

.EXAMPLE
    .\platforms\windows\scripts\build.ps1 -Arch x64,arm64,x86 -Locked
#>
[CmdletBinding()]
param(
    [ValidateSet('x64', 'arm64', 'x86')]
    [string[]]$Arch = @('x64', 'arm64'),

    [string]$OutDir = (Join-Path (Split-Path -Parent $PSScriptRoot) 'dist'),

    [switch]$NoRustupTargetAdd,

    [switch]$Locked
)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

$WorkspaceDir = Split-Path -Parent $PSScriptRoot           # platforms\windows
$Manifest     = Join-Path $WorkspaceDir 'Cargo.toml'

$Targets = @{
    'x64'   = @{ Triple = 'x86_64-pc-windows-msvc';  Packages = @('kotoscope-tip', 'kotoscope-server') }
    'arm64' = @{ Triple = 'aarch64-pc-windows-msvc'; Packages = @('kotoscope-tip', 'kotoscope-server') }
    'x86'   = @{ Triple = 'i686-pc-windows-msvc';    Packages = @('kotoscope-tip') }
}

# 成果物（ファイル名, 生成するパッケージ）。pdb はあれば一緒に集める（デバッグ用。配布物には含めない想定）。
$Artifacts = @(
    @{ File = 'kotoscope_tip.dll';    Package = 'kotoscope-tip' },
    @{ File = 'kotoscope_tip.pdb';    Package = 'kotoscope-tip';    Optional = $true },
    @{ File = 'kotoscope-server.exe'; Package = 'kotoscope-server' },
    @{ File = 'kotoscope_server.pdb'; Package = 'kotoscope-server'; Optional = $true }
)

function Invoke-Native {
    # 外部コマンドを実行し、終了コードが 0 以外なら止める（set -e 相当）。
    param([Parameter(Mandatory)][string]$FilePath, [string[]]$Arguments = @())
    Write-Host "> $FilePath $($Arguments -join ' ')" -ForegroundColor DarkGray
    & $FilePath @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$FilePath $($Arguments -join ' ') が終了コード $LASTEXITCODE で失敗しました。"
    }
}

function Get-PeMachine {
    param([Parameter(Mandatory)][string]$Path)
    # PE ヘッダの Machine を読む: x64=0x8664, ARM64（ARM64X を含む）=0xAA64, x86=0x014C
    $bytes = [System.IO.File]::ReadAllBytes($Path)
    if ($bytes.Length -lt 0x40 -or $bytes[0] -ne 0x4D -or $bytes[1] -ne 0x5A) {
        throw "PE ファイルではありません: $Path"
    }
    $peOffset = [BitConverter]::ToInt32($bytes, 0x3C)
    if ($peOffset -lt 0 -or $peOffset + 6 -gt $bytes.Length -or
        [BitConverter]::ToUInt32($bytes, $peOffset) -ne 0x00004550) {
        throw "PE ヘッダが読めません: $Path"
    }
    switch ([BitConverter]::ToUInt16($bytes, $peOffset + 4)) {
        0x8664 { return 'x64' }
        0xAA64 { return 'arm64' }
        0x014C { return 'x86' }
        default { return ('unknown(0x{0:X4})' -f $_) }
    }
}

try {
    if ($env:OS -ne 'Windows_NT') {
        throw ('build.ps1 は Windows 専用です（MSVC のリンカが要る）。macOS / Linux からは型検査だけできます: ' +
               'cargo check --manifest-path platforms/windows/Cargo.toml --target x86_64-pc-windows-msvc')
    }
    foreach ($tool in @('cargo', 'rustup')) {
        if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) {
            throw "$tool が見つかりません。https://rustup.rs/ から Rust をインストールしてください。"
        }
    }

    $Arch = @($Arch | Select-Object -Unique)

    # rustup のターゲットを確認する（足りなければ追加するか、案内して止める）
    $installed = @(& rustup target list --installed)
    if ($LASTEXITCODE -ne 0) { throw 'rustup target list --installed が失敗しました。' }
    foreach ($a in $Arch) {
        $triple = $Targets[$a].Triple
        if ($installed -notcontains $triple) {
            if ($NoRustupTargetAdd) {
                throw "rustup のターゲット $triple が入っていません。次を実行してください: rustup target add $triple"
            }
            Write-Host "rustup のターゲット $triple を追加します。"
            Invoke-Native -FilePath 'rustup' -Arguments @('target', 'add', $triple)
        }
    }

    # CARGO_TARGET_DIR などの設定を反映した target ディレクトリを cargo から得る
    $metaJson = & cargo metadata --format-version 1 --no-deps --manifest-path $Manifest
    if ($LASTEXITCODE -ne 0) { throw 'cargo metadata が失敗しました。' }
    $targetDir = ($metaJson | Out-String | ConvertFrom-Json).target_directory

    New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
    $OutDir = (Resolve-Path -LiteralPath $OutDir).ProviderPath

    foreach ($a in $Arch) {
        $t = $Targets[$a]
        Write-Host ''
        Write-Host "=== $a ($($t.Triple)) ===" -ForegroundColor Cyan
        $cargoArgs = @('build', '--release', '--manifest-path', $Manifest, '--target', $t.Triple)
        if ($Locked) { $cargoArgs += '--locked' }
        foreach ($p in $t.Packages) { $cargoArgs += @('-p', $p) }
        Invoke-Native -FilePath 'cargo' -Arguments $cargoArgs

        $buildDir = Join-Path (Join-Path $targetDir $t.Triple) 'release'
        $dest = Join-Path $OutDir $a
        if (Test-Path -LiteralPath $dest) { Remove-Item -LiteralPath $dest -Recurse -Force }
        New-Item -ItemType Directory -Path $dest -Force | Out-Null

        foreach ($art in $Artifacts) {
            if ($t.Packages -notcontains $art.Package) { continue }
            $src = Join-Path $buildDir $art.File
            if (-not (Test-Path -LiteralPath $src -PathType Leaf)) {
                if ($art.ContainsKey('Optional') -and $art.Optional) { continue }
                throw "成果物が見つかりません: $src"
            }
            Copy-Item -LiteralPath $src -Destination $dest -Force
            if ($art.File -match '\.(dll|exe)$') {
                $machine = Get-PeMachine -Path $src
                if ($machine -ne $a) {
                    throw "$src は $machine 向けです（期待: $a）。"
                }
                $hash = (Get-FileHash -LiteralPath $src -Algorithm SHA256).Hash.ToLowerInvariant()
                Write-Host ("  {0,-22} {1}  sha256:{2}" -f $art.File, $machine, $hash)
            }
        }
        Write-Host "  -> $dest"
    }

    Write-Host ''
    Write-Host "ビルドが完了しました: $OutDir" -ForegroundColor Green
    Write-Host 'インストール（管理者の PowerShell）: .\platforms\windows\scripts\install.ps1'
    Write-Host '注意: 成果物は未署名です。配布物には署名が必要です（README「署名」）。'
} catch {
    Write-Host ''
    Write-Host "ビルドに失敗しました: $($_.Exception.Message)" -ForegroundColor Red
    exit 1
}
