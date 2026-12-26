# The words in a picture, one a line: number of its line, left, top, width, height, word.
# Windows' own reader, so nothing has to be installed.
param([string]$Picture)
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Media.Ocr.OcrEngine, Windows.Foundation, ContentType = WindowsRuntime]
$null = [Windows.Graphics.Imaging.BitmapDecoder, Windows.Foundation, ContentType = WindowsRuntime]
$null = [Windows.Storage.StorageFile, Windows.Foundation, ContentType = WindowsRuntime]
$asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and
    $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
} | Select-Object -First 1
function Wait-For($operation, $type) {
    $task = $asTask.MakeGenericMethod($type).Invoke($null, @($operation))
    $task.Wait()
    $task.Result
}
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
$file = Wait-For ([Windows.Storage.StorageFile]::GetFileFromPathAsync($Picture)) ([Windows.Storage.StorageFile])
$stream = Wait-For ($file.OpenAsync(0)) ([Windows.Storage.Streams.IRandomAccessStream])
$decoder = Wait-For ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
$bitmap = Wait-For ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
$result = Wait-For ($engine.RecognizeAsync($bitmap)) ([Windows.Media.Ocr.OcrResult])
# If it takes the picture for a tilted one, its places are those in the picture put upright.
$tilt = if ($null -eq $result.TextAngle) { 0 } else { $result.TextAngle * [Math]::PI / 180 }
$sin, $cos = [Math]::Sin($tilt), [Math]::Cos($tilt)
$middle = ($bitmap.PixelWidth / 2), ($bitmap.PixelHeight / 2)
$number = 0
foreach ($line in $result.Lines) {
    foreach ($word in $line.Words) {
        $r = $word.BoundingRect
        $x, $y = ($r.X + $r.Width / 2 - $middle[0]), ($r.Y + $r.Height / 2 - $middle[1])
        $left = $middle[0] + $x * $cos - $y * $sin - $r.Width / 2
        $top = $middle[1] + $x * $sin + $y * $cos - $r.Height / 2
        "{0} {1:0} {2:0} {3:0} {4:0} {5}" -f $number, $left, $top, $r.Width, $r.Height, $word.Text
    }
    $number++
}
$stream.Dispose()
