set -o pipefail
cd /c/Users/zachd/cosmos-engine
export COSMOS_REQUIRE_GPU=1
"/c/Users/zachd/AppData/Local/Microsoft/WindowsApps/pwsh.exe" -NoProfile -ExecutionPolicy Bypass -File scripts/qualify.ps1 -OutDir "C:\Users\zachd\cosmos-engine\target\exp-047\adr033-smoke\default" -Workloads seek,stress300 -Trials 1 -SkipAccuracy -RecordDir 'research\archive\EXP-045\inputs' -LoadGate -NoBuild > target/exp-047/adr033-smoke/default.out 2>&1; echo "default exit $?"
"/c/Users/zachd/AppData/Local/Microsoft/WindowsApps/pwsh.exe" -NoProfile -ExecutionPolicy Bypass -File scripts/qualify.ps1 -OutDir "C:\Users\zachd\cosmos-engine\target\exp-047\adr033-smoke\incumbent" -Workloads seek -Scales 10000,1000000 -Trials 1 -SkipAccuracy -RecordDir 'research\archive\EXP-045\inputs' -SeekCandidates incumbent -LoadGate -NoBuild > target/exp-047/adr033-smoke/incumbent.out 2>&1; echo "incumbent exit $?"
echo "done $(date -Is)"
