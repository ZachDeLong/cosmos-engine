param([switch]$Smoke)
$ErrorActionPreference='Stop'
$dest=Join-Path $PSScriptRoot ('run-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $dest | Out-Null
Push-Location $dest
function Invoke-Study([string]$program,[string[]]$arguments) {
 & $program @arguments
 if($LASTEXITCODE -ne 0){throw "$program returned $LASTEXITCODE"}
}
function Compare-Study([string]$name){
 $expected=Import-Csv (Join-Path $PSScriptRoot $name)
 if($Smoke){$expected=$expected | Select-Object -First 4}
 $actual=Import-Csv $name
 if(Compare-Object ($expected|ConvertTo-Csv) ($actual|ConvertTo-Csv)){Write-Warning "$name differs. Inspect floating-point differences."}else{Write-Output "$name matches."}
}
try{
 foreach($unit in 'truth','birth'){
 Invoke-Study rustc @('-O','--edition=2021','-C','target-cpu=native',(Join-Path $PSScriptRoot "$unit.rs"),'-o',"$unit.exe")
 }
 foreach($id in 'l1','h1','l2','h2','l3','h3','m'){
 $mass=if($id -eq 'm'){'0.00003'}elseif($id -like 'l*'){'0.00001'}else{'0.0001'}
 $end=if($Smoke){4}elseif($id -eq 'm'){50}elseif($id -like 'l*'){100}else{30}
 $seed=switch($id.Substring($id.Length-1)){'1'{9190409} '2'{34823149} '3'{83001737} 'm'{18743215}}
 Invoke-Study ./truth.exe @($mass,$end,384,"$id.bin",$seed)
 $modes=@('match','widejac','capwidejac','splitwidejac','higher','ahead')
 if($id -like '*1'){$modes+=@('plain','jac','loose','prep')}
 foreach($m in $modes){
 $method=switch($m){'match'{'widejac'} 'higher'{'splitwidejacread'} 'ahead'{'splitwidejacread_ahead'} 'loose'{'wideloosejac'} 'prep'{'wideprepjac'} default{$m}}
 $args1=@($mass,$end,384,$method,"$id.bin","$m-$id.csv")
 if($m -eq 'match'){$args1+=(Join-Path $PSScriptRoot "control-$id.csv")}
 Invoke-Study ./birth.exe $args1
 Compare-Study "$m-$id.csv"
 }
 }
 $end=if($Smoke){4}else{40}
 Invoke-Study ./truth.exe @('0.00005',$end,768,'extra.bin',358106)
 Invoke-Study ./birth.exe @('0.00005',$end,384,'splitwidejac','extra.bin','extra.csv')
 Compare-Study 'extra.csv'
 Invoke-Study ./birth.exe @('0.00005',$end,384,'splitwidejacread_ahead','extra.bin','ahead-extra.csv')
 Compare-Study 'ahead-extra.csv'
 Invoke-Study ./birth.exe @('0.00005',$end,384,'splitwidejacread','extra.bin','higher-extra.csv')
 Compare-Study 'higher-extra.csv'
 $end=if($Smoke){4}else{125}
 Invoke-Study ./truth.exe @('0.00001',$end,768,'long.bin',9190409)
 foreach($case in 'ahead,splitwidejacread_ahead','longer,splitwidejac','dense,splitdense','full,dense','fine,splitwidejac','higher,splitwidejacread','dense-read,splitdenseread'){
 $name,$mode=$case.Split(',')
 $steps=if($name -eq 'fine'){768}else{384}
 $horizon=if($name -eq 'fine' -and !$Smoke){100}else{$end}
 Invoke-Study ./birth.exe @('0.00001',$horizon,$steps,$mode,'long.bin',"$name.csv")
 Compare-Study "$name.csv"
 }
 Invoke-Study ./truth.exe @('0.00001',$end,768,'check.bin',39182051)
 Invoke-Study ./birth.exe @('0.00001',$end,384,'splitwidejacread_ahead','check.bin','checkseed.csv')
 Compare-Study 'checkseed.csv'
 Write-Output "Results saved in $dest"
}finally{Pop-Location}
