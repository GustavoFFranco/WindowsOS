$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$dest = Join-Path $here '..\target\studio'
$sdk = Join-Path $dest 'sdk'
New-Item -ItemType Directory -Force $dest | Out-Null
$zip = Join-Path $dest 'webview.zip'
if (!(Test-Path -LiteralPath $zip)) {
    Invoke-WebRequest -Uri 'https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/1.0.2903.40/microsoft.web.webview2.1.0.2903.40.nupkg' -OutFile $zip
}
if ((Get-FileHash $zip).Hash -ne 'EF128016DD1E51C59178C827ED5B8AA3322C57AFA8675D930F8109505542AD74') {throw 'SDK inválido'}
Expand-Archive -LiteralPath $zip -DestinationPath $sdk -Force
Copy-Item "$sdk\lib\net462\Microsoft.Web.WebView2.Core.dll","$sdk\lib\net462\Microsoft.Web.WebView2.WinForms.dll","$sdk\runtimes\win-x64\native\WebView2Loader.dll","$sdk\LICENSE.txt","$sdk\NOTICE.txt" $dest
Push-Location $dest
try {
    $page = [IO.File]::ReadAllText("$here\index.html")
    foreach ($asset in 'focus.css','focus.js','library.css','library.js','gallery.css','gallery.js') {
        $page = $page.Replace("/* $asset */",[IO.File]::ReadAllText("$here\$asset"))
    }
    [IO.File]::WriteAllText("$dest\index.html",$page)
    & "$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /target:winexe /platform:x64 /optimize+ /out:Studio.exe /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:System.Net.Http.dll /r:System.Web.Extensions.dll /r:Microsoft.Web.WebView2.Core.dll /r:Microsoft.Web.WebView2.WinForms.dll "/resource:$dest\index.html,index.html" "/win32icon:$here\..\assets\arcdockwin.ico" "$here\Studio.cs" "$here\Library.cs" "$here\Desktop.cs"
    if ($LASTEXITCODE -ne 0) {throw 'Falha na compilação do Studio'}
} finally {Pop-Location}
