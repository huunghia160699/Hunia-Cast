$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
Add-Type -AssemblyName System.Runtime.WindowsRuntime
[Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime] | Out-Null
[Windows.Data.Pdf.PdfDocument,Windows.Data.Pdf,ContentType=WindowsRuntime] | Out-Null
[Windows.Storage.Streams.InMemoryRandomAccessStream,Windows.Storage.Streams,ContentType=WindowsRuntime] | Out-Null
[Windows.Storage.Streams.DataReader,Windows.Storage.Streams,ContentType=WindowsRuntime] | Out-Null
[Windows.Data.Pdf.PdfPageRenderOptions,Windows.Data.Pdf,ContentType=WindowsRuntime] | Out-Null
$asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.IsGenericMethod -and $_.GetGenericArguments().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
$asAction = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and -not $_.IsGenericMethod -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncAction' } | Select-Object -First 1
function AwaitResult($operation,$type){ $task=$asTask.MakeGenericMethod($type).Invoke($null,@($operation)); $task.GetAwaiter().GetResult() }
$file=AwaitResult ([Windows.Storage.StorageFile]::GetFileFromPathAsync($env:HUNIA_PDF)) ([Windows.Storage.StorageFile])
$pdf=AwaitResult ([Windows.Data.Pdf.PdfDocument]::LoadFromFileAsync($file)) ([Windows.Data.Pdf.PdfDocument])
$n=[uint32]$env:HUNIA_PAGE
if($n -eq 0){ @{count=$pdf.PageCount;url=$null}|ConvertTo-Json -Compress;exit }
if($n -gt $pdf.PageCount){throw 'PDF page out of range'}
$page=$pdf.GetPage($n-1)
$stream=New-Object Windows.Storage.Streams.InMemoryRandomAccessStream
try{
  $options=New-Object Windows.Data.Pdf.PdfPageRenderOptions
  $scale=[Math]::Min(1920/$page.Size.Width,1080/$page.Size.Height)
  $options.DestinationWidth=[uint32][Math]::Max(1,[Math]::Round($page.Size.Width*$scale))
  $options.DestinationHeight=[uint32][Math]::Max(1,[Math]::Round($page.Size.Height*$scale))
  # Windows PDF render defaults to BGRA/BMP; explicitly select PNG.
  [Windows.Graphics.Imaging.BitmapEncoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime]|Out-Null
  $options.BitmapEncoderId=[Windows.Graphics.Imaging.BitmapEncoder]::PngEncoderId
  $action=$page.RenderToStreamAsync($stream,$options)
  $asAction.Invoke($null,@($action)).GetAwaiter().GetResult()
  if($stream.Size -gt 16777216){throw 'PDF page too large'}
  $reader=New-Object Windows.Storage.Streams.DataReader($stream.GetInputStreamAt(0))
  try{
    $size=[uint32]$stream.Size
    $null=AwaitResult ($reader.LoadAsync($size)) ([uint32])
    $bytes=New-Object byte[] $size
    $reader.ReadBytes($bytes)
    @{count=$pdf.PageCount;url=('data:image/png;base64,'+[Convert]::ToBase64String($bytes))}|ConvertTo-Json -Compress
  }finally{$reader.Dispose()}
}finally{$page.Dispose();$stream.Dispose()}
