# Which processes use a graphics card, about once a second until the program `Of` ends: Unix time,
# process, card, percent of its busiest engine.
param([int]$Of)
[Console]::OutputEncoding = [Text.Encoding]::UTF8
[Threading.Thread]::CurrentThread.CurrentCulture = 'en-US'
while (Get-Process -Id $Of -ErrorAction SilentlyContinue) {
    $busy = @{}
    foreach ($s in (Get-Counter '\GPU Engine(*)\Utilization Percentage' -ErrorAction SilentlyContinue).CounterSamples) {
        if ($s.CookedValue -gt 0.5 -and $s.InstanceName -match '^pid_(\d+)_luid_(\w+)_phys') {
            $key = "$($Matches[1]) $($Matches[2])"
            $busy[$key] = [Math]::Max([double]$busy[$key], $s.CookedValue)
        }
    }
    $now = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() / 1000
    "$now tick 0 0"
    foreach ($key in $busy.Keys) { "$now $key $([Math]::Round($busy[$key], 1))" }
}
