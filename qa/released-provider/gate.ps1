#Requires -Version 7.3
$ErrorActionPreference='Stop'
if(!$IsWindows -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or ![Environment]::UserInteractive){throw 'Disposable hosted desktop required'}
if(@(Get-Process Peek,Hub,native-host,notepad -ErrorAction SilentlyContinue).Count){throw 'Not a clean provider desktop'}
$evidence=(New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP 'bridge-view-evidence')).FullName
$dir=Join-Path $env:LOCALAPPDATA 'Programs/native/apps/peek'; $pe=Join-Path $dir 'peek.exe'
if(Test-Path $dir){throw 'Refuse pre-existing installation'}
$broker=(Resolve-Path 'target/release/native-host.exe').Path; $probe=(Resolve-Path 'target/release/examples/provider_probe.exe').Path
# Both fixtures are immutable published x64 installers, not a local mock.
$version = $env:PEEK_TEST_VERSION
if (!$version) { $version = '0.1.2' }
switch ($version) {
 '0.1.1' { $tag='light-v0.3.6'; $size=7900475; $sha='d35b6a3d3c2e26ce9936fdea87e94523013382f8639ede0bf2bcf4f78682156a' }
 '0.1.2' { $tag='light-v0.3.7'; $size=7900739; $sha='b54fca5b5ba1bf9a2646c91d7d4a56906e37a1d6669280a485377708c2d1b316' }
 default { throw "Unsupported protocol fixture: $version" }
}
$a="Peek-Preview-Setup-$version-x64.exe"; $installer=Join-Path $env:RUNNER_TEMP $a
Invoke-WebRequest "https://github.com/native-rs/path/releases/download/$tag/$a" -OutFile $installer
if((Get-FileHash $installer).Hash -ine $sha -or (Get-Item $installer).Length -ne $size){throw 'Published installer mismatch'}
function Setup([string]$file){$p=Start-Process $file -ArgumentList '/silent' -PassThru; try{if(!$p.WaitForExit(60000) -or $p.ExitCode -ne 0){throw "Installer failed $file"}}finally{$p.Dispose()}}
Setup $installer
if(!(Test-Path $pe)){throw 'Installer did not provide Peek'}
$f=Join-Path $env:RUNNER_TEMP 'bridge-proof-plain.txt'
$want="ALPINE RECEIPT 4189; FOLDER 653; MEETING 582"
[IO.File]::WriteAllText($f,$want,[Text.UTF8Encoding]::new($false))
function Req([string[]]$argv){
 $seq=[Guid]::NewGuid().ToString('N'); $out=Join-Path $env:RUNNER_TEMP "$seq.json";$err=Join-Path $env:RUNNER_TEMP "$seq.err"
 Write-Host "request: $($argv[0])"
 $quoted=@($argv|ForEach-Object {'"'+$_+'"'})
 $p=Start-Process $probe -ArgumentList $quoted -PassThru -RedirectStandardOutput $out -RedirectStandardError $err
 try{
  if(!$p.WaitForExit(18000)){ $p.Kill(); throw "Probe did not complete $($argv[0]) (probe PID $($p.Id))" }
  if($p.ExitCode -ne 0){throw "Probe $($argv[0]) exit $($p.ExitCode): $(Get-Content -Raw -LiteralPath $err)"}
  return (Get-Content -LiteralPath $out -Raw | ConvertFrom-Json)
 }finally{$p.Dispose()}
}
function AssertStatus($resp,[string]$s){if($resp.status -ne $s){throw "Unexpected status $($resp|ConvertTo-Json -Compress) vs $s"}}
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class PeekEncodingQA {
 [StructLayout(LayoutKind.Sequential)] public struct Point { public int X,Y; }
 [StructLayout(LayoutKind.Sequential)] public struct Rect { public int L,T,R,B; }
 [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
 [DllImport("user32.dll")] public static extern UInt32 GetDpiForWindow(IntPtr hwnd);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
 [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr hwnd, out Rect rect);
 [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr hwnd, ref Point point);
 [DllImport("user32.dll")] public static extern UInt32 GetWindowThreadProcessId(IntPtr hwnd, out UInt32 pid);
 [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr hwnd, UInt32 flags);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern void mouse_event(uint flags,uint x,uint y,uint data,IntPtr extra);
}
'@
[void][PeekEncodingQA]::SetProcessDPIAware()
$records = [Collections.Generic.List[object]]::new()
function Foreground($P,[switch]$Child) {
    $P.Refresh()
    if ($P.HasExited -or !$P.MainWindowHandle) { throw 'Expected application window not present.' }
    $h = $P.MainWindowHandle
    $active = [PeekEncodingQA]::GetForegroundWindow()
    if ($Child) {
        $id = [uint32]0
        [void][PeekEncodingQA]::GetWindowThreadProcessId($active,[ref]$id)
        if ($id -ne $P.Id) { throw 'Focused dialog is not owned by the test app. Input refused.' }
    } elseif ($active -ne $h) {
        [void][PeekEncodingQA]::SetForegroundWindow($h)
        Start-Sleep -Milliseconds 250
        if ([PeekEncodingQA]::GetForegroundWindow() -ne $h) { throw 'Test window is not foreground. Input refused.' }
    }
    return $h
}
function Geometry($P) {
    $h = Foreground $P
    $r = [PeekEncodingQA+Rect]::new()
    $origin = [PeekEncodingQA+Point]::new()
    if (![PeekEncodingQA]::GetClientRect($h,[ref]$r) -or ![PeekEncodingQA]::ClientToScreen($h,[ref]$origin)) { throw 'Cannot measure window.' }
    $dpi = [PeekEncodingQA]::GetDpiForWindow($h)
    if (!$dpi) { throw 'Unknown window DPI.' }
    $fit = [System.Windows.Forms.Screen]::FromHandle($h).Bounds
    if ($r.R -le 0 -or $r.B -le 0 -or !$fit.Contains($origin.X,$origin.Y) -or
        !$fit.Contains($origin.X+$r.R-1,$origin.Y+$r.B-1)) { throw 'Window screenshot does not fit on screen.' }
    [pscustomobject]@{ x=$origin.X; y=$origin.Y; w=$r.R; h=$r.B; dpi=$dpi; scale=($dpi/96.0) }
}
function Capture($P,[string]$Label) {
    $g = Geometry $P
    $bmp = [Drawing.Bitmap]::new($g.w,$g.h)
    $ctx = [Drawing.Graphics]::FromImage($bmp)
    $file = Join-Path $evidence "$Label.png"
    try {
        $ctx.CopyFromScreen($g.x,$g.y,0,0,$bmp.Size)
        $bmp.Save($file,[Drawing.Imaging.ImageFormat]::Png)
        $records.Add([ordered]@{ phase=$Label; pid=$P.Id; w=$g.w; h=$g.h; dpi=$g.dpi; png=(Get-Item -LiteralPath $file).Name })
    } finally { $ctx.Dispose(); $bmp.Dispose() }
    return $file
}
function Await-Window($P) {
    for ($i=0; $i -lt 100; $i++) {
        $P.Refresh()
        if ($P.HasExited) { throw "Window process exited $($P.ExitCode)." }
        if ($P.MainWindowHandle -ne [IntPtr]::Zero -and $P.Responding) { return }
        Start-Sleep -Milliseconds 140
    }
    throw 'Timed out before responding HWND.'
}
function Finish($P) {
    if (!$P.HasExited) {
        [void]$P.CloseMainWindow()
        if (!$P.WaitForExit(6000)) { $P.Kill(); [void]$P.WaitForExit(3000) }
    }
    $P.Dispose()
}

function Fingerprint-View($p,[string]$phase) {
 try{
  Await-Window $p
  if($p.Path -ine $pe -or $p.MainWindowTitle -notlike '*Peek*'){throw 'Not installed Peek window'}
  Start-Sleep -Milliseconds 1400
  $full=Capture $p $phase; $g=Geometry $p; $bmp=[Drawing.Bitmap]::new($full)
  try {
   $rect=[Drawing.Rectangle]::new([int](24*$g.scale),[int](112*$g.scale),$g.w-[int](48*$g.scale),[int](172*$g.scale))
   $crop=$bmp.Clone($rect,$bmp.PixelFormat)
   try { $fn=Join-Path $evidence "$phase-content.png"; $crop.Save($fn,[Drawing.Imaging.ImageFormat]::Png); return (Get-FileHash $fn).Hash } finally{$crop.Dispose()}
  } finally{$bmp.Dispose()}
 } finally{Finish $p}
}
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class ReadFixtureText {
  private delegate bool EnumCb(IntPtr h, IntPtr u);
  [DllImport("user32.dll")] private static extern bool EnumChildWindows(IntPtr p,EnumCb cb,IntPtr u);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] private static extern int GetClassName(IntPtr h,StringBuilder name,int n);
  [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr h,out uint id);
  [DllImport("user32.dll",CharSet=CharSet.Unicode)] private static extern IntPtr SendMessageTimeout(IntPtr h,uint msg,UIntPtr cap,StringBuilder b,uint flags,uint timeout,out UIntPtr count);
  public static string FromNotepad(IntPtr h,uint pid) {
    string actual=""; EnumChildWindows(h,(child,ignored)=>{
      uint id; GetWindowThreadProcessId(child,out id);if(id!=pid)return true;
      var name=new StringBuilder(128);GetClassName(child,name,128);
      if(name.ToString()!="Edit" && !name.ToString().StartsWith("RichEdit",StringComparison.OrdinalIgnoreCase))return true;
      var text=new StringBuilder(512);UIntPtr count;
      if(SendMessageTimeout(child,13,(UIntPtr)512,text,2,1000,out count)!=IntPtr.Zero && count.ToUInt64()>0)
        {actual=text.ToString();return false;}return true;
    },IntPtr.Zero); return actual;
  }
}
'@
function Stock([string]$why) {
 Write-Host "actual stock UI: $why"
 # Reference client policy explicitly used in this test, NOT claimed to be a shipped Shell feature.
 $n=Join-Path $env:WINDIR 'System32/notepad.exe'
 if(@(Get-Process Peek -ErrorAction SilentlyContinue).Count){throw 'A refused operation still opened Peek'}
 $p=Start-Process $n -PassThru -ArgumentList ('"'+$f+'"')
 try{
  Await-Window $p
  if($p.Path -ine $n -or $p.MainWindowTitle -notlike '*bridge-proof-plain*'){throw "Stock action did not open fixture: $($p.MainWindowTitle)"}
  # Server editions expose classic Notepad text as UIA "Document" rather than "Edit".
  # Read the tested program's own descendant editor through a timeout-bounded WM_GETTEXT.
  $actual=[ReadFixtureText]::FromNotepad($p.MainWindowHandle,[uint32]$p.Id)
  if($actual.Trim() -cne $want){throw 'Stock fallback rendered wrong file'}
  $records.Add([ordered]@{phase=$why;stock=$p.ProcessName;pid=$p.Id;fixture_content_verified=$true;source='reference-consumer-policy'})
 }finally{Finish $p}
}
$service=$null
try{
 Write-Host "direct positive and negative UI references"
 $reference=Fingerprint-View (Start-Process $pe -PassThru -ArgumentList ('"'+$f+'"')) 'published-standalone'
 $bad=Join-Path $env:RUNNER_TEMP 'bridge-proof-control.txt';[IO.File]::WriteAllBytes($bad,[byte[]]@(1,0,2,0,3))
 $negative=Fingerprint-View (Start-Process $pe -PassThru -ArgumentList ('"'+$bad+'"')) 'binary-control'
 if($reference -ceq $negative){throw 'No visible text signal from actual app'}
 $service=Start-Process $broker -ArgumentList '--serve' -PassThru
 $online=$false;for($i=0;$i -lt 20;$i++){$check=Start-Process $broker -ArgumentList '--probe' -PassThru -Wait;try{if($check.ExitCode -eq 0){$online=$true;break}}finally{$check.Dispose()};Start-Sleep -Milliseconds 170}
 if(!$online){throw 'real native-host never accepted catalog requests'}
 $hello=Req @('hello');AssertStatus $hello 'ok';if($hello.result.service -ne 'native.host'){throw 'Wrong broker'}
 $found=Req @('providers');AssertStatus $found 'ok';$hit=@($found.result|Where-Object {$_.id -eq 'native.peek'})
 $localItem=(Get-Item -LiteralPath $dir);$localExe=(Get-Item -LiteralPath $pe)
 [ordered]@{broker=$service.Path;profile=$env:LOCALAPPDATA;appdir=$dir;expected=$pe;attrs_dir=[string]$localItem.Attributes;attrs_pe=[string]$localExe.Attributes;manifest=(Get-Content -Raw (Join-Path $dir 'native.json'));response=$found;matched=$hit}|ConvertTo-Json -Depth 8|Tee-Object -FilePath (Join-Path $evidence 'discovery.json')|Write-Host
 if($hit.Count -ne 1 -or [IO.Path]::GetFullPath($hit[0].executable) -ine [IO.Path]::GetFullPath($pe) -or $hit[0].actions -notcontains 'file.preview'){throw 'Genuine provider not found'}
 $remote=Req @('open',$f);AssertStatus $remote 'accepted'
 $screen=Fingerprint-View (Get-Process -Id $remote.result.pid) 'broker-ipc'
 if($screen -cne $reference){throw 'Broker opened a different preview'}
 $disable=Req @('disable');if($disable.enabled){throw 'Could not disable provider'}
 $found=Req @('providers');AssertStatus $found 'ok'; if(@($found.result|Where-Object id -eq 'native.peek').Count){throw 'Disabled provider still advertised'}
 AssertStatus (Req @('open',$f)) 'denied'; Stock 'explicit-off'
 $enabled=Req @('enable');if(!$enabled.enabled){throw 'Could not enable'}
 # A discovered and enabled real executable can fail BEFORE Windows creates a process.
 # Hold the exact PE with FileShare.None, neither modifying it nor substituting a fixture.
 $before=(Get-FileHash $pe).Hash
 $lock=[IO.File]::Open($pe,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::None)
 try{
   $lost=Req @('open',$f)
   if($lost.status -notin @('unavailable','denied') -or $lost.result){throw 'Busy PE unexpectedly accepted'}
   if(@(Get-Process Peek -ErrorAction SilentlyContinue).Count){throw 'Unexpected provider after prelaunch rejection'}
   $records.Add([ordered]@{phase='pre-launch-sharing-refusal';status=$lost.status;no_provider_process=$true})
   Stock 'known-pre-launch-refusal'
 }finally{$lock.Dispose()}
 if((Get-FileHash $pe).Hash -cne $before){throw 'Provider was modified'}
 $service.Kill();$service.WaitForExit(5000)|Out-Null;$service.Dispose();$service=$null
 $direct=Req @('dispatch',$f);AssertStatus $direct 'accepted'
 $screen2=Fingerprint-View (Get-Process -Id $direct.result.pid) 'no-host-local-dispatch'
 if($screen2 -cne $reference){throw 'Local broker fallback opened wrong preview'}
 Setup (Join-Path $dir 'Uninstall.exe')
 if(Test-Path $pe){throw 'Actual component uninstaller did not remove the provider PE'}
 $none=Req @('dispatch',$f);AssertStatus $none 'unavailable';Stock 'provider-uninstalled'
 $records.Add([ordered]@{phase='end-to-end';result='PASS';file_preview_verified=$true;normal=$reference;named_pipe=$screen;without_broker=$screen2;unsupported_control=$negative})
}finally{
 if($service -and !$service.HasExited){$service.Kill();$service.WaitForExit(5000)|Out-Null;$service.Dispose()}
 [ordered]@{source=$env:GITHUB_SHA;run=$env:GITHUB_RUN_ID;release=$tag;installer=$sha;checks=$records}|ConvertTo-Json -Depth 7|Set-Content (Join-Path $evidence 'result.json')
}
