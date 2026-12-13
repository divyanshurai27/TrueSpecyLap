# TrueSpecyLap raw fact collector.
# Read-only: queries WMI, the registry, powercfg and nvidia-smi, then prints one JSON object.
# Every section is wrapped in try/catch so one missing source never breaks the whole scan;
# a failed section comes back as null and the Rust side reports it as "Not supported".
# -Only os,cpu runs just those sections: the app runs several copies side by side to scan faster.
param([string]$Only = '')
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
# Windows PowerShell 5.1 writes stdout in the OEM code page; force UTF-8 so names like "(TM)" survive.
[Console]::OutputEncoding = [Text.Encoding]::UTF8

$facts = [ordered]@{}
$want = if ($Only) { $Only -split ',' } else { $null }

function Add-Section([string]$Name, [scriptblock]$Block) {
    if ($want -and $want -notcontains $Name) { return }
    $facts[$Name] = try { & $Block } catch { $null }
}

Add-Section os {
    $o = Get-CimInstance Win32_OperatingSystem
    [ordered]@{
        caption     = $o.Caption
        build       = [string]$o.BuildNumber
        installDate = $o.InstallDate.ToString('yyyy-MM-dd')
    }
}

Add-Section system {
    $cs = Get-CimInstance Win32_ComputerSystem
    $bios = Get-CimInstance Win32_BIOS
    $board = Get-CimInstance Win32_BaseBoard
    [ordered]@{
        manufacturer = $cs.Manufacturer
        model        = $cs.Model
        serial       = $bios.SerialNumber
        board        = $board.Product
    }
}

Add-Section cpu {
    $c = Get-CimInstance Win32_Processor | Select-Object -First 1
    [ordered]@{
        name         = $c.Name.Trim()
        cores        = [int]$c.NumberOfCores
        threads      = [int]$c.NumberOfLogicalProcessors
        maxClockMHz  = [int]$c.MaxClockSpeed
    }
}

Add-Section ram {
    @(Get-CimInstance Win32_PhysicalMemory | ForEach-Object {
        [ordered]@{
            manufacturer  = ([string]$_.Manufacturer).Trim()
            partNumber    = ([string]$_.PartNumber).Trim()
            capacityBytes = [int64]$_.Capacity
            ratedMTs      = [int]$_.Speed
            runningMTs    = [int]$_.ConfiguredClockSpeed
            slot          = $_.DeviceLocator
        }
    })
}

# Win32_VideoController.AdapterRAM is a 32-bit field and caps at 4 GB,
# so the real VRAM is read from the display driver's registry key as well.
Add-Section gpus {
    $regVram = @{}
    $classKey = 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
    Get-ChildItem $classKey -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '^\d{4}$' } | ForEach-Object {
        $p = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
        $size = $p.'HardwareInformation.qwMemorySize'
        if ($p.DriverDesc -and $size) { $regVram[$p.DriverDesc] = [int64]$size }
    }
    @(Get-CimInstance Win32_VideoController | ForEach-Object {
        [ordered]@{
            name             = $_.Name
            driverVersion    = $_.DriverVersion
            wmiVramBytes     = [int64]$_.AdapterRAM
            registryVramBytes = $regVram[$_.Name]
            horizontalRes    = $_.CurrentHorizontalResolution
            verticalRes      = $_.CurrentVerticalResolution
            refreshHz        = $_.CurrentRefreshRate
        }
    })
}

Add-Section nvidia {
    $smi = Get-Command nvidia-smi -ErrorAction Stop
    $fields = 'name,memory.total,temperature.gpu,driver_version,power.limit,power.default_limit,power.max_limit'
    @(& $smi.Source "--query-gpu=$fields" '--format=csv,noheader,nounits' | ForEach-Object {
        $v = $_ -split ',\s*'
        $num = { param($s) if ($s -match '^[\d.]+$') { [double]$s } else { $null } }
        [ordered]@{
            name            = $v[0]
            memoryMiB       = & $num $v[1]
            temperatureC    = & $num $v[2]
            driverVersion   = $v[3]
            powerLimitW     = & $num $v[4]
            defaultPowerW   = & $num $v[5]
            maxPowerW       = & $num $v[6]
        }
    })
}

Add-Section disks {
    # Which physical disk holds Windows (C:), so the SSD speed test knows what it measures.
    $sysDisk = try { [string](Get-Partition -DriveLetter $env:SystemDrive.TrimEnd(':') -ErrorAction Stop).DiskNumber } catch { '' }
    @(Get-PhysicalDisk | ForEach-Object {
        [ordered]@{
            name      = $_.FriendlyName
            mediaType = [string]$_.MediaType
            busType   = [string]$_.BusType
            health    = [string]$_.HealthStatus
            sizeBytes = [int64]$_.Size
            isSystem  = ($sysDisk -ne '' -and [string]$_.DeviceId -eq $sysDisk)
        }
    })
}

# powercfg works without admin on most laptops, unlike the root/wmi battery classes.
Add-Section battery {
    $tmp = Join-Path $env:TEMP ("truespecylap-battery-" + [guid]::NewGuid() + '.xml')
    try {
        powercfg /batteryreport /xml /output $tmp | Out-Null
        [xml]$x = Get-Content $tmp -Raw
        $b = @($x.BatteryReport.Batteries.Battery) | Select-Object -First 1
        if (-not $b) { return $null }
        [ordered]@{
            designMWh = [int64]$b.DesignCapacity
            fullMWh   = [int64]$b.FullChargeCapacity
            cycles    = if ($b.CycleCount -match '^\d+$') { [int]$b.CycleCount } else { $null }
            chemistry = $b.Chemistry
        }
    } finally {
        Remove-Item $tmp -ErrorAction SilentlyContinue
    }
}

Add-Section power {
    $ps = Get-CimInstance -Namespace root/wmi BatteryStatus -ErrorAction Stop | Select-Object -First 1
    [ordered]@{ onAc = [bool]$ps.PowerOnline }
}

$facts | ConvertTo-Json -Depth 6 -Compress
