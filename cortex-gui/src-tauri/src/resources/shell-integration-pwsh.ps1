# Fabric Desktop shell integration for PowerShell - Silent injection
# Emits OSC 633 sequences for terminal-shell communication
# Uses $([char]27) for ESC to support both Windows PowerShell 5.x and PowerShell Core 6+
if ($env:__FABRIC_SHELL_INTEGRATION -ne "1") {
$env:__FABRIC_SHELL_INTEGRATION = "1"
$__fabricEsc = [char]27
$__fabricBel = [char]7
$__fabricOriginalPrompt = $function:prompt
function global:prompt {
$exitCode = $LASTEXITCODE; if ($null -eq $exitCode) { $exitCode = 0 }
[Console]::Write("$__fabricEsc]633;D;$exitCode$__fabricBel")
[Console]::Write("$__fabricEsc]633;A$__fabricBel")
[Console]::Write("$__fabricEsc]633;P;Cwd=$PWD$__fabricBel")
if ($__fabricOriginalPrompt) { & $__fabricOriginalPrompt } else { "PS $PWD> " }
[Console]::Write("$__fabricEsc]633;B$__fabricBel")
}
if (Get-Module -ListAvailable -Name PSReadLine) {
$__fabricOriginalPreCommandHandler = (Get-PSReadLineOption).AddToHistoryHandler
Set-PSReadLineOption -AddToHistoryHandler {
param($command)
[Console]::Write("$__fabricEsc]633;C$__fabricBel")
$escapedCommand = $command -replace '\\', '\\\\'
[Console]::Write("$__fabricEsc]633;E;$escapedCommand$__fabricBel")
if ($__fabricOriginalPreCommandHandler) { return & $__fabricOriginalPreCommandHandler $command }
return $true
}
}
[Console]::Write("$__fabricEsc]633;P;Cwd=$PWD$__fabricBel")
}
