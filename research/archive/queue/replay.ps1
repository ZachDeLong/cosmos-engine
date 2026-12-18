param([switch]$Smoke)
$ErrorActionPreference='Stop'
$dest=Join-Path $PSScriptRoot ('run-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $dest | Out-Null
Push-Location $dest
function Invoke-ExperimentCommand([string]$program,[string[]]$arguments) {
 & $program @arguments
 if($LASTEXITCODE -ne 0){throw "$program returned $LASTEXITCODE"}
}
try {
 foreach($unit in 'integrate','shifted','second','third','blind','policy','predict'){
  Invoke-ExperimentCommand rustc @('-O','--edition=2021',(Join-Path $PSScriptRoot "$unit.rs"),'-o',"$unit.exe")
 }
 foreach($case in 'light','heavy'){
  $mass=if($case -eq 'light'){'0.00001'}else{'0.0001'}
  $end=if($Smoke){1}elseif($case -eq 'light'){100}else{30}
  Invoke-ExperimentCommand ./integrate.exe @($mass,$end,384,"$case.bin")
  Invoke-ExperimentCommand ./shifted.exe @($mass,$end,384,"$case-shift.bin")
  Invoke-ExperimentCommand ./integrate.exe @($mass,$end,768,"$case-fine.bin",256)
  Invoke-ExperimentCommand ./second.exe @($mass,$end,384,"$case-repeat.bin",8704)
  Invoke-ExperimentCommand ./second.exe @($mass,$end,768,"$case-repeat-fine.bin",256)
  Invoke-ExperimentCommand ./policy.exe @($end,"$case.bin","$case-fine.bin","p-$case-new.csv","$case-shift.bin")
  Invoke-ExperimentCommand ./policy.exe @($end,"$case.bin","$case-repeat-fine.bin","p-$case-second.csv","$case-shift.bin","$case-repeat.bin")
  Invoke-ExperimentCommand ./third.exe @($mass,$end,384,"$case-third.bin",8704)
  Invoke-ExperimentCommand ./third.exe @($mass,$end,768,"$case-third-fine.bin",256)
  Invoke-ExperimentCommand ./policy.exe @($end,"$case.bin","$case-third-fine.bin","p-$case-third.csv","$case-shift.bin","$case-third.bin")
  foreach($run in 'new','second','third'){
   $name="p-$case-$run.csv"
   $expected=Import-Csv (Join-Path $PSScriptRoot $name) | Where-Object {[int]$_.period -le $end} | ConvertTo-Csv
   $actual=Import-Csv $name | ConvertTo-Csv
   if(Compare-Object $expected $actual){Write-Warning "$name differs from saved results. Inspect numeric differences."}else{Write-Output "$name matches."}
  }
 }
 $end=if($Smoke){1}else{50}
 Invoke-ExperimentCommand ./integrate.exe @('0.00003',$end,384,'mid.bin')
 Invoke-ExperimentCommand ./shifted.exe @('0.00003',$end,384,'mid2.bin')
 Invoke-ExperimentCommand ./blind.exe @('0.00003',$end,384,'blind.bin',8704)
 Invoke-ExperimentCommand ./blind.exe @('0.00003',$end,768,'blindfine.bin',256)
 foreach($pair in @('policy,p-mid-blind.csv','predict,control-mid.csv')){
   $program,$name=$pair.Split(',')
   Invoke-ExperimentCommand "./$program.exe" @($end,'mid.bin','blindfine.bin',$name,'mid2.bin','blind.bin')
   $expected=Import-Csv (Join-Path $PSScriptRoot $name) | Where-Object {[int]$_.period -le $end} | ConvertTo-Csv
   $actual=Import-Csv $name | ConvertTo-Csv
   if(Compare-Object $expected $actual){Write-Warning "$name differs."}else{Write-Output "$name matches."}
 }
 Write-Output "Results saved in $dest"
} finally {Pop-Location}
