# Build and test the single-file Windows x64 release using prepared static vcpkg tools.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '..')
$repo = (Get-Location).Path
$metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
$version = ($metadata.packages | Where-Object name -eq 'pliego').version
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Versión no admitida' }
if (!$env:PLIEGO_VCPKG_STATIC -or !$env:PLIEGO_WINDOWS_TEST) {
    throw 'Se necesitan PLIEGO_VCPKG_STATIC y PLIEGO_WINDOWS_TEST (véase windows.yml).'
}
$work = Join-Path ([IO.Path]::GetTempPath()) ('pliego-win-' + [guid]::NewGuid().ToString('N'))
$payload = Join-Path $work 'payload'
$runtime = Join-Path $payload 'runtime'
$pdfium = Join-Path $work 'pdfium'
$empty = Join-Path $work 'empty'
function Fetch([string]$url, [string]$path, [string]$sha) {
    curl.exe --fail --silent --show-error --location --retry 2 --max-time 90 --output $path $url
    if ((Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ne $sha) {
        throw "La suma no coincide: $url"
    }
}
function Run-Wait([string]$exe, [string[]]$arguments, [int]$timeout) {
    $proc = Start-Process -FilePath $exe -ArgumentList $arguments -WorkingDirectory $empty -PassThru
    if (!$proc.WaitForExit($timeout * 1000)) {
        $proc.Kill($true)
        throw "Tiempo de espera agotado: $exe"
    }
    if ($proc.ExitCode -ne 0) { throw "$exe devolvió $($proc.ExitCode)" }
}
function Verify-Imports([string]$path) {
    # Read only import descriptors: the export table also has a DLL Name field.
    $imports = @(llvm-readobj --coff-imports $path | ForEach-Object {
        if ($_ -match '^\s+Name:\s+(\S+\.dll)\s*$') { $Matches[1] }
    })
    if ($imports.Count -eq 0) { throw "Sin tabla de importaciones: $path" }
    foreach ($dll in $imports) {
        if ($dll -match '^(vcruntime|msvcp\d|concrt|vcomp|libomp|libgcc|libstdc|libwinpthread)' -or
            ($dll -notmatch '^(api|ext)-ms-win-' -and !(Test-Path -LiteralPath "$env:SystemRoot\System32\$dll"))) {
            throw "Dependencia no incluida con Windows: $dll en $path"
        }
    }
    Write-Host "Importaciones de $([IO.Path]::GetFileName($path)): $($imports -join ', ')"
}
try {
    New-Item -ItemType Directory -Force $pdfium, $empty, "$runtime\tessdata", "$runtime\licenses\pdfium", "$runtime\licenses\ocr", 'dist' | Out-Null
    $url = 'https://github.com/bblanchon/pdfium-binaries/releases/download/chromium/8125/pdfium-win-x64.tgz'
    Fetch $url "$work\pdfium.tgz" '9a964261760cff52570aabf038ab346d3a5034dd8b30d0d5fe8861235d356b8b'
    tar.exe -xzf "$work\pdfium.tgz" -C $pdfium bin/pdfium.dll LICENSE licenses
    Copy-Item "$pdfium\bin\pdfium.dll" $runtime
    Copy-Item -Recurse "$pdfium\LICENSE", "$pdfium\licenses" "$runtime\licenses\pdfium"
    $data = 'https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/4.1.0'
    Fetch "$data/eng.traineddata" "$runtime\tessdata\eng.traineddata" '7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2'
    Fetch "$data/spa.traineddata" "$runtime\tessdata\spa.traineddata" '6f2e04d02774a18f01bed44b1111f2cd7f3ba7ac9dc4373cd3f898a40ea6b464'
    Fetch "$data/LICENSE" "$runtime\licenses\tessdata-LICENSE" 'cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30'
    Fetch 'https://raw.githubusercontent.com/tesseract-ocr/tesseract/5.5.5/tessdata/pdf.ttf' "$runtime\tessdata\pdf.ttf" 'c7845420925a23d88ed830a63957b8af85a66a8daf8d9fc90e843673b2ef1a59'
    Copy-Item "$env:PLIEGO_VCPKG_STATIC\tools\tesseract\tesseract.exe" $runtime
    foreach ($port in Get-ChildItem "$env:PLIEGO_VCPKG_STATIC\share" -Directory) {
        $copyright = Join-Path $port.FullName 'copyright'
        if (Test-Path -LiteralPath $copyright) {
            Copy-Item -LiteralPath $copyright -Destination "$runtime\licenses\ocr\$($port.Name).txt"
        }
    }
    Copy-Item 'target/x86_64-pc-windows-msvc/release/pliego.exe' "$payload\PliegoApp.exe"
    Verify-Imports "$payload\PliegoApp.exe"
    Verify-Imports "$runtime\pdfium.dll"
    Verify-Imports "$runtime\tesseract.exe"

    Copy-Item -LiteralPath $env:PLIEGO_WINDOWS_TEST -Destination "$payload\PliegoPruebas.exe"
    $oldPath = $env:PATH
    $env:PATH = "$env:SystemRoot\System32;$env:SystemRoot"
    foreach ($key in 'PLIEGO_PDFIUM', 'PLIEGO_TESSERACT', 'PLIEGO_TESSDATA', 'TESSDATA_PREFIX') {
        Remove-Item "Env:$key" -ErrorAction SilentlyContinue
    }
    try {
        Push-Location $empty
        try { & "$payload\PliegoPruebas.exe" --include-ignored --test-threads=1 }
        finally { Pop-Location }
    } finally { $env:PATH = $oldPath }
    Remove-Item -LiteralPath "$payload\PliegoPruebas.exe"

    $output = Join-Path $repo "dist\Pliego-$version-Windows-x64.exe"
    magick -background none -density 192 'assets/pliego.svg' -resize 256x256 -define icon:auto-resize=256,128,64,48,32,16 "$work\pliego.ico"
    $nsis = Join-Path ${env:ProgramFiles(x86)} 'NSIS\makensis.exe'
    & $nsis /WX "/DOUTPUT=$output" "/DPAYLOAD=$payload" "/DAPP_ICON=$work\pliego.ico" "/DVERSION=$version" 'scripts/pliego-portable.nsi'

    # Launch only the finished executable from an otherwise empty folder.
    Copy-Item -LiteralPath $output -Destination "$empty\Pliego.exe"
    $env:PATH = "$env:SystemRoot\System32;$env:SystemRoot"
    try {
        Run-Wait "$empty\Pliego.exe" @('--verificar-motores') 25
        $launcher = Start-Process -FilePath "$empty\Pliego.exe" -WorkingDirectory $empty -PassThru
        $app = $null
        try {
            $until = [DateTime]::UtcNow.AddSeconds(25)
            do {
                if ($launcher.HasExited) { throw "El portable terminó antes de abrir la ventana: $($launcher.ExitCode)" }
                $child = Get-CimInstance Win32_Process -Filter "ParentProcessId=$($launcher.Id) AND Name='PliegoApp.exe'"
                if ($child) {
                    $app = Get-Process -Id $child.ProcessId -ErrorAction SilentlyContinue
                    if ($app -and $app.MainWindowHandle -ne 0 -and $app.MainWindowTitle -eq 'Pliego') { break }
                }
                Start-Sleep -Milliseconds 300
            } while ([DateTime]::UtcNow -lt $until)
            if (!$app -or $app.MainWindowHandle -eq 0 -or $app.MainWindowTitle -ne 'Pliego') { throw 'No apareció la ventana de Pliego' }
            Write-Host 'Ventana nativa de Pliego confirmada.'
            if (!$app.CloseMainWindow() -or !$launcher.WaitForExit(12000)) { throw 'No se cerró Pliego' }
            if ($launcher.ExitCode -ne 0) { throw "El portable devolvió $($launcher.ExitCode)" }
            if (Test-Path -LiteralPath (Split-Path $child.ExecutablePath)) { throw 'El portable dejó la carpeta temporal abierta o sin limpiar' }
            if (@(Get-ChildItem -Force $empty).Count -ne 1) { throw 'El portable escribió junto al ejecutable' }
        } finally {
            if (!$launcher.HasExited) { $launcher.Kill($true) }
        }
    } finally { $env:PATH = $oldPath }
    $sha = (Get-FileHash -LiteralPath $output -Algorithm SHA256).Hash.ToLowerInvariant()
    "$sha  $([IO.Path]::GetFileName($output))" | Set-Content -Encoding ascii "$output.sha256"
    Write-Host "Paquete: $output"
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force
}
