$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$managerType=[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager,Windows.Media.Control,ContentType=WindowsRuntime]
$op=$managerType::RequestAsync()
$asTask=[System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.IsGenericMethod -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
$task=$asTask.MakeGenericMethod($managerType).Invoke($null,@($op)); if(-not $task.Wait(10000)){throw 'WinRT timeout'}
if ($null -eq $task.Result) { throw "WinRT media manager was not created" }
$manager=$task.Result
$current=$manager.GetCurrentSession()
"manager_ready=True current_session_present=$($null -ne $current)"
if ($null -ne $current) { $operation=$current.TryGetMediaPropertiesAsync(); $pt=[Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties,Windows.Media.Control,ContentType=WindowsRuntime]; $t=$asTask.MakeGenericMethod($pt).Invoke($null,@($operation)); if(-not $t.Wait(5000)){throw "Media property timeout"}; $v=$t.Result; "title_present=$([bool]$v.Title) artist_present=$([bool]$v.Artist) album_present=$([bool]$v.AlbumTitle)" }
