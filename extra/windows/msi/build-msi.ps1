# Writes an .msi with what comes with Windows: makecab.exe packs the files,
# and Windows Installer's own automation API (msi.dll) creates the database.
# It installs for all users, with the same files and registry entries as extra/windows/dist/install.bat.
#
# Table reference: https://learn.microsoft.com/en-us/windows/win32/msi/database-tables

param(
  [Parameter(Mandatory)] [ValidateSet('x64', 'arm64')] [string] $Arch,
  [Parameter(Mandatory)] [string] $Version,
  [Parameter(Mandatory)] [string] $Exe,
  [Parameter(Mandatory)] [string] $Out
)

$ErrorActionPreference = 'Stop'

$root = (Resolve-Path "$PSScriptRoot\..\..\..").Path
$Exe = (Resolve-Path $Exe).Path
$Out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)

# UpgradeCode and the component GUIDs identify the product across versions, never change them
$upgradeCode = '{87B3A7F1-C690-4734-8EE3-0F1AA0D93636}'

function New-Guid-Braced { '{' + [guid]::NewGuid().ToString().ToUpper() + '}' }

# In the order they are stored in the cabinet
$files = @(
  @{ Key = 'BrowsersExe'; Component = 'Exe'; Name = 'browsers.exe'; Path = $Exe }
  @{ Key = 'AppIcon'; Component = 'Icon'; Name = 'SOFTWA~1.PNG|software.Browsers.png'
     Path = "$root\resources\icons\512x512\software.Browsers.png" }
  @{ Key = 'Repository'; Component = 'Repository'; Name = 'APPLIC~1.TOM|application-repository.toml'
     Path = "$root\resources\repository\application-repository.toml" }
)

$work = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory $work | Out-Null

# says which version this is, like the release.json of the archives (UTF-8 without a byte order mark)
[IO.File]::WriteAllText("$work\release.json", "{`"version`":`"$Version`"}`n")
$files += @{ Key = 'ReleaseJson'; Component = 'ReleaseJson'; Name = 'release.json'; Path = "$work\release.json" }

# --- Cabinet ---

$ddf = @(
  '.Set CabinetNameTemplate=browsers.cab'
  ".Set DiskDirectoryTemplate=`"$work`""
  '.Set CompressionType=LZX'
  '.Set MaxDiskSize=0'
  '.Set RptFileName=nul'
  '.Set InfFileName=nul'
) + ($files | ForEach-Object { "`"$($_.Path)`" $($_.Key)" })
Set-Content -Path "$work\files.ddf" -Value $ddf -Encoding Default

makecab.exe /F "$work\files.ddf" | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'makecab failed' }

# --- Database ---

# The automation objects only support late binding
function Invoke-Method($object, [string] $name, [object[]] $arguments) {
  $object.GetType().InvokeMember($name, 'InvokeMethod', $null, $object, $arguments)
}

function Set-ComProperty($object, [string] $name, [object[]] $arguments) {
  $object.GetType().InvokeMember($name, 'SetProperty', $null, $object, $arguments) | Out-Null
}

$installer = New-Object -ComObject WindowsInstaller.Installer
New-Item -ItemType Directory -Force (Split-Path $Out) | Out-Null
# 3 = create a new database
$database = Invoke-Method $installer 'OpenDatabase' @($Out, 3)

function Invoke-Sql([string] $sql, $record) {
  $view = Invoke-Method $database 'OpenView' @($sql)
  # COM needs the bare object, not PowerShell's wrapper around it
  $arguments = @()
  if ($null -ne $record) { $arguments = @(, $record.psobject.BaseObject) }
  Invoke-Method $view 'Execute' $arguments | Out-Null
  Invoke-Method $view 'Close' @() | Out-Null
}

# $null leaves the field empty, [IO.FileInfo] is stored as binary data
function Add-Row([string] $table, [string[]] $columns, [object[]] $values) {
  $record = Invoke-Method $installer 'CreateRecord' @($values.Count)
  for ($i = 0; $i -lt $values.Count; $i++) {
    $value = $values[$i]
    $field = $i + 1
    if ($null -eq $value) { continue }
    if ($value -is [IO.FileInfo]) {
      Invoke-Method $record 'SetStream' @($field, [string] $value.FullName) | Out-Null
    } elseif ($value -is [int]) {
      Set-ComProperty $record 'IntegerData' @($field, [int] $value)
    } else {
      Set-ComProperty $record 'StringData' @($field, [string] $value)
    }
  }
  $names = ($columns | ForEach-Object { "``$_``" }) -join ', '
  $marks = ($columns | ForEach-Object { '?' }) -join ', '
  Invoke-Sql "INSERT INTO ``$table`` ($names) VALUES ($marks)" $record
}

# $columns are "Name TYPE" strings, the first $keyCount of them form the primary key
function Add-Table([string] $table, [int] $keyCount, [string[]] $columns, [object[]] $rows) {
  $names = @($columns | ForEach-Object { ($_ -split ' ')[0] })
  $definitions = ($columns | ForEach-Object { $name, $type = $_ -split ' ', 2; "``$name`` $type" }) -join ', '
  $keys = ($names[0..($keyCount - 1)] | ForEach-Object { "``$_``" }) -join ', '
  Invoke-Sql "CREATE TABLE ``$table`` ($definitions PRIMARY KEY $keys)" $null
  foreach ($row in $rows) { Add-Row $table $names $row }
}

Add-Table 'Property' 1 @('Property CHAR(72) NOT NULL', 'Value LONGCHAR NOT NULL LOCALIZABLE') @(
  , @('ProductCode', (New-Guid-Braced))
  , @('ProductName', 'Browsers')
  , @('ProductVersion', $Version)
  , @('ProductLanguage', '1033')
  , @('Manufacturer', 'Browsers.software')
  , @('UpgradeCode', $upgradeCode)
  , @('ALLUSERS', '1')
  , @('ARPPRODUCTICON', 'browsers.ico')
  , @('ARPURLINFOABOUT', 'https://browsers.software/')
  , @('ARPHELPLINK', 'https://github.com/Browsers-software/browsers/issues')
  , @('SecureCustomProperties', 'OLDERFOUND;NEWERFOUND')
)

Add-Table 'Directory' 1 @('Directory CHAR(72) NOT NULL', 'Directory_Parent CHAR(72)',
  'DefaultDir CHAR(255) NOT NULL LOCALIZABLE') @(
  , @('TARGETDIR', $null, 'SourceDir')
  , @('ProgramFiles64Folder', 'TARGETDIR', '.')
  , @('INSTALLFOLDER', 'ProgramFiles64Folder', 'SOFTWA~1|software.Browsers')
  , @('ResourcesDir', 'INSTALLFOLDER', 'RESOUR~1|resources')
  , @('IconsDir', 'ResourcesDir', 'icons')
  , @('Icons512Dir', 'IconsDir', '512x512')
  , @('RepositoryDir', 'ResourcesDir', 'REPOSI~1|repository')
  , @('ProgramMenuFolder', 'TARGETDIR', '.')
  , @('StartMenuDir', 'ProgramMenuFolder', 'Browsers')
)

# Attributes: 256 = 64-bit component, 4 = KeyPath is in the Registry table
Add-Table 'Component' 1 @('Component CHAR(72) NOT NULL', 'ComponentId CHAR(38)', 'Directory_ CHAR(72) NOT NULL',
  'Attributes SHORT NOT NULL', 'Condition CHAR(255)', 'KeyPath CHAR(72)') @(
  , @('Exe', '{5B0E5C1A-3D6F-4F0B-9E57-6A1B2C7D8E01}', 'INSTALLFOLDER', 256, $null, 'BrowsersExe')
  , @('Icon', '{5B0E5C1A-3D6F-4F0B-9E57-6A1B2C7D8E02}', 'Icons512Dir', 256, $null, 'AppIcon')
  , @('Repository', '{5B0E5C1A-3D6F-4F0B-9E57-6A1B2C7D8E03}', 'RepositoryDir', 256, $null, 'Repository')
  , @('Registration', '{5B0E5C1A-3D6F-4F0B-9E57-6A1B2C7D8E04}', 'INSTALLFOLDER', 260, $null, 'ProgId')
  , @('ReleaseJson', '{5B0E5C1A-3D6F-4F0B-9E57-6A1B2C7D8E05}', 'ResourcesDir', 256, $null, 'ReleaseJson')
)

Add-Table 'Feature' 1 @('Feature CHAR(38) NOT NULL', 'Feature_Parent CHAR(38)', 'Title CHAR(64) LOCALIZABLE',
  'Description CHAR(255) LOCALIZABLE', 'Display SHORT', 'Level SHORT NOT NULL', 'Directory_ CHAR(72)',
  'Attributes SHORT NOT NULL') @(
  , @('Main', $null, 'Browsers', $null, 1, 1, 'INSTALLFOLDER', 0)
)

Add-Table 'FeatureComponents' 2 @('Feature_ CHAR(38) NOT NULL', 'Component_ CHAR(72) NOT NULL') @(
  , @('Main', 'Exe')
  , @('Main', 'Icon')
  , @('Main', 'Repository')
  , @('Main', 'ReleaseJson')
  , @('Main', 'Registration')
)

$sequence = 0
$fileRows = foreach ($file in $files) {
  $sequence++
  $info = Get-Item $file.Path
  $fileVersion = $null
  $language = $null
  if ($info.Extension -eq '.exe') {
    $v = $info.VersionInfo
    $fileVersion = "$($v.FileMajorPart).$($v.FileMinorPart).$($v.FileBuildPart).$($v.FilePrivatePart)"
    $language = '0'
  }
  , @($file.Key, $file.Component, $file.Name, [int] $info.Length, $fileVersion, $language, 512, $sequence)
}
Add-Table 'File' 1 @('File CHAR(72) NOT NULL', 'Component_ CHAR(72) NOT NULL',
  'FileName CHAR(255) NOT NULL LOCALIZABLE', 'FileSize LONG NOT NULL', 'Version CHAR(72)', 'Language CHAR(20)',
  'Attributes SHORT', 'Sequence LONG NOT NULL') $fileRows

# "#" means the cabinet is a stream inside the .msi
Add-Table 'Media' 1 @('DiskId SHORT NOT NULL', 'LastSequence LONG NOT NULL', 'DiskPrompt CHAR(64) LOCALIZABLE',
  'Cabinet CHAR(255)', 'VolumeLabel CHAR(32)', 'Source CHAR(72)') @(
  , @(1, $files.Count, $null, '#browsers.cab', $null, $null)
)
Add-Row '_Streams' @('Name', 'Data') @('browsers.cab', [IO.FileInfo] "$work\browsers.cab")

Add-Table 'Icon' 1 @('Name CHAR(72) NOT NULL', 'Data OBJECT NOT NULL') @(
  , @('browsers.ico', [IO.FileInfo] "$root\extra\windows\icons\browsers.ico")
)

Add-Table 'Shortcut' 1 @('Shortcut CHAR(72) NOT NULL', 'Directory_ CHAR(72) NOT NULL',
  'Name CHAR(128) NOT NULL LOCALIZABLE', 'Component_ CHAR(72) NOT NULL', 'Target CHAR(72) NOT NULL',
  'Arguments CHAR(255)', 'Description CHAR(255) LOCALIZABLE', 'Hotkey SHORT', 'Icon_ CHAR(72)',
  'IconIndex SHORT', 'ShowCmd SHORT', 'WkDir CHAR(72)') @(
  , @('StartMenu', 'StartMenuDir', 'Browsers', 'Exe', '[#BrowsersExe]', $null, $null, $null, $null, $null,
    $null, 'INSTALLFOLDER')
)

Add-Table 'MsiShortcutProperty' 1 @('MsiShortcutProperty CHAR(72) NOT NULL', 'Shortcut_ CHAR(72) NOT NULL',
  'PropertyKey CHAR(0) NOT NULL', 'PropVariantValue CHAR(0) NOT NULL') @(
  , @('AppUserModelId', 'StartMenu', 'System.AppUserModel.ID', 'software.Browsers')
)

# InstallMode 2 = remove the (empty) folder on uninstall
Add-Table 'RemoveFile' 1 @('FileKey CHAR(72) NOT NULL', 'Component_ CHAR(72) NOT NULL',
  'FileName CHAR(255) LOCALIZABLE', 'DirProperty CHAR(72) NOT NULL', 'InstallMode SHORT NOT NULL') @(
  , @('StartMenuDir', 'Exe', $null, 'StartMenuDir', 2)
)

$description = 'Open the right browser at the right time'
$progId = 'Software\Classes\software.Browsers'
$client = 'Software\Clients\StartMenuInternet\software.Browsers'
$appPaths = 'Software\Microsoft\Windows\CurrentVersion\App Paths\browsers.exe'

# key, value name ($null is the default value), value
$registry = @(
  , @($progId, $null, 'Browsers HTML Document')
  , @($progId, 'AppUserModelId', 'software.Browsers')
  , @("$progId\Application", 'AppUserModelId', 'software.Browsers')
  , @("$progId\Application", 'ApplicationIcon', '[#BrowsersExe],0')
  , @("$progId\Application", 'ApplicationName', 'Browsers')
  , @("$progId\Application", 'ApplicationDescription', $description)
  , @("$progId\Application", 'ApplicationCompany', 'Browsers.software team')
  , @("$progId\DefaultIcon", $null, '[#BrowsersExe],0')
  , @("$progId\shell\open\command", $null, '"[#BrowsersExe]" "%1"')
  , @($client, $null, 'Browsers')
  , @("$client\Capabilities", 'ApplicationIcon', '[#BrowsersExe],0')
  , @("$client\Capabilities", 'ApplicationName', 'Browsers')
  , @("$client\Capabilities", 'ApplicationDescription', $description)
  , @("$client\Capabilities\URLAssociations", 'http', 'software.Browsers')
  , @("$client\Capabilities\URLAssociations", 'https', 'software.Browsers')
  , @("$client\DefaultIcon", $null, '[#BrowsersExe],0')
  , @("$client\shell\open\command", $null, '"[#BrowsersExe]"')
  , @('Software\Classes\.html\OpenWithProgids', 'software.Browsers', $null)
  , @('Software\Classes\.htm\OpenWithProgids', 'software.Browsers', $null)
  , @('Software\Classes\.xhtml\OpenWithProgids', 'software.Browsers', $null)
  , @('Software\Classes\.xht\OpenWithProgids', 'software.Browsers', $null)
  , @('Software\RegisteredApplications', 'software.Browsers', "$client\Capabilities")
  , @($appPaths, $null, '[#BrowsersExe]')
  , @($appPaths, 'Path', '[INSTALLFOLDER]')
  , @("$appPaths\SupportedProtocols", 'http', $null)
  , @("$appPaths\SupportedProtocols", 'https', $null)
)
$id = 0
$registryRows = foreach ($entry in $registry) {
  $key, $name, $value = $entry
  # the first entry is the KeyPath of the Registration component
  $rowId = if ($id -eq 0) { 'ProgId' } else { "Reg$id" }
  $id++
  # 2 = HKEY_LOCAL_MACHINE
  , @($rowId, 2, $key, $name, $value, 'Registration')
}
Add-Table 'Registry' 1 @('Registry CHAR(72) NOT NULL', 'Root SHORT NOT NULL', 'Key CHAR(255) NOT NULL LOCALIZABLE',
  'Name CHAR(255) LOCALIZABLE', 'Value LONGCHAR LOCALIZABLE', 'Component_ CHAR(72) NOT NULL') $registryRows

# Replace older and same versions (768 = min and max inclusive), only detect newer ones (2)
Add-Table 'Upgrade' 5 @('UpgradeCode CHAR(38) NOT NULL', 'VersionMin CHAR(20)', 'VersionMax CHAR(20)',
  'Language CHAR(255)', 'Attributes LONG NOT NULL', 'Remove CHAR(255)', 'ActionProperty CHAR(72) NOT NULL') @(
  , @($upgradeCode, '0.0.0', $Version, $null, 768, $null, 'OLDERFOUND')
  , @($upgradeCode, $Version, $null, $null, 2, $null, 'NEWERFOUND')
)

Add-Table 'LaunchCondition' 1 @('Condition CHAR(255) NOT NULL', 'Description CHAR(255) NOT NULL LOCALIZABLE') @(
  , @('Installed OR NOT NEWERFOUND', 'A newer version of Browsers is already installed.')
)

$sequenceColumns = @('Action CHAR(72) NOT NULL', 'Condition CHAR(255)', 'Sequence SHORT')
function ConvertTo-SequenceRows($actions) {
  foreach ($action in $actions.Keys) { , @($action, $null, [int] $actions[$action]) }
}

Add-Table 'InstallExecuteSequence' 1 $sequenceColumns (ConvertTo-SequenceRows ([ordered] @{
  FindRelatedProducts = 25; LaunchConditions = 100; ValidateProductID = 700; CostInitialize = 800
  FileCost = 900; CostFinalize = 1000; MigrateFeatureStates = 1200; InstallValidate = 1400
  RemoveExistingProducts = 1401; InstallInitialize = 1500; ProcessComponents = 1600
  UnpublishFeatures = 1800; RemoveRegistryValues = 2600; RemoveShortcuts = 3200; RemoveFiles = 3500
  RemoveFolders = 3600; CreateFolders = 3700; InstallFiles = 4000; CreateShortcuts = 4500
  WriteRegistryValues = 5000; RegisterUser = 6000; RegisterProduct = 6100; PublishFeatures = 6300
  PublishProduct = 6400; InstallFinalize = 6600
}))

Add-Table 'InstallUISequence' 1 $sequenceColumns (ConvertTo-SequenceRows ([ordered] @{
  FindRelatedProducts = 25; LaunchConditions = 100; ValidateProductID = 700; CostInitialize = 800
  FileCost = 900; CostFinalize = 1000; MigrateFeatureStates = 1200; ExecuteAction = 1300
}))

# --- Summary information ---

$template = @{ x64 = 'x64;1033'; arm64 = 'Arm64;1033' }[$Arch]
$summary = $database.GetType().InvokeMember('SummaryInformation', 'GetProperty', $null, $database, @(20))
$properties = [ordered] @{
  1 = 1252                        # codepage
  2 = 'Installation Database'     # title
  3 = 'Browsers'                  # subject
  4 = 'Browsers.software'         # author
  7 = $template                   # platform;language
  9 = (New-Guid-Braced)           # package code
  14 = 500                        # minimum Windows Installer version (5.0)
  15 = 2                          # files are compressed
  19 = 2                          # read-only recommended
}
foreach ($property in $properties.GetEnumerator()) {
  Set-ComProperty $summary 'Property' @([int] $property.Key, $property.Value)
}
Invoke-Method $summary 'Persist' @() | Out-Null

Invoke-Method $database 'Commit' @() | Out-Null
Remove-Item -Recurse -Force $work
Write-Host "Created $Out"
