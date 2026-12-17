# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/), and this project adheres
to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- macOS: "Download and Install" in Settings → System installs the newest version your macOS can run,
  if you can write to the folder the app is in. Otherwise it opens the release page.
  "Restart Browsers" then starts the new version, with the link that was being picked

## [1.1.0] - 2026-12-18

### Changed

- Checking for a newer version moved from the About window to Settings → System and runs on demand

## [1.0.9] - 2026-12-17

### Added

- The About window shows a link when a newer version is available (except in in the Microsoft Store version)

## [1.0.8] - 2026-12-15

### Added

- Linux: Show Google Chrome profiles when Chrome is installed with Flatpak. Thanks to @arjan for contribution #447

### Fixed

- Windows: Show app icons again
- Linux: Fix opening links in incognito with Flatpak and Snap apps

## [1.0.7] - 2026-12-13

### Changed

- macOS: The DMG installer now looks nicer

## [1.0.6] - 2026-12-13

### Added

- Supports Ladybird private windows now that Ladybird supports it

## [1.0.5] - 2026-12-12

### Changed

- About window: show the CPU architecture next to the version, and link to the source code and license

### Fixed

- Log files are now rotated daily, instead of growing indefinitely

## [1.0.4] - 2026-12-08

### Added

- Windows: MSI installers

### Fixed

- Windows: Fix Settings always saying Browsers is the default browser, and the button to set it as default
  doing nothing

## [1.0.3] - 2026-12-08

### Fixed

- Fix the content not fitting the About window when long directory paths wrap onto multiple lines

## [1.0.2] - 2026-12-06

### Fixed

- Settings and About: Fix a long directory path (e.g. Resources in the Microsoft Store version of the app)
  making the window content wider than the window. Long paths now wrap

## [1.0.1] - 2026-12-05

### Fixed

- Windows: Fix the app not starting when the Microsoft Visual C++ Redistributable is missing or outdated.
  The Redistributable is no longer needed

## [1.0.0] - 2026-12-05

### Changed

- Windows: draw the UI with Direct3D (Skia) instead of OpenGL

### Fixed

- Windows: Fix the main window not showing when OpenGL is not available
- Log the error if the app exits because its window cannot be shown

## [0.8.9] - 2026-11-30

### Fixed

- macOS: Fix an issue where the main window does not show

## [0.8.8] - 2026-11-27

### Added

- Show a spinner in the main window while Refresh is running

### Fixed

- Fix opening the wrong browser after Refresh, and update the list of hidden profiles on Refresh too

## [0.8.7] - 2026-11-23

### Added

- Settings: "Text size" (Normal, Large, Larger) to scale the main window
- Settings: "Visible browsers" to choose how many browsers the main window shows before the list scrolls
- Settings: "Test a URL" to see which rule (or the default) would open a link
- Ladybird profiles (needs a Ladybird build from 2026-07-13 or later)
- Support Discord app for discord.com links

## [0.8.6] - 2026-11-06

### Fixed

- Fix drag and drop reordering moving a profile to the top when some profiles are hidden for the current URL

## [0.8.5] - 2026-11-06

### Fixed

- Fix startup crash when a Chrome profile has an empty picture name. Thanks to @Lordy2001 for reporting #404
- Linux: Show icons of apps that only have an SVG icon (e.g. Epiphany). Thanks to @alsoLut for reporting #334
- macOS: Fix opening local files (e.g html) from Finder. Thanks to @MathPlayer for reporting #419

## [0.8.4] - 2026-11-06

### Added

- Support opening local files (e.g html)

## [0.8.3] - 2026-11-06

### Added

- Firefox: Support Firefox new profiles. Thanks to @lweiss-fairphone for reporting #338
- Support [Freetube](https://freetubeapp.io/) app for YouTube links. Thanks @Lockszmith-GH for requesting #414

### Fixed

- Linux: Fix Firefox profiles directory for latest Firefox. Thanks to @mhasse1 for reporting #407

## [0.8.2] - 2026-10-23

### Fixed

- macOS: Skip profile scan if access is denied for browser directory. Thanks to @jeremiahlee for reporting #398

## [0.8.1] - 2026-10-23

### Added

- Show longer url tooltip when hovering url bar

### Fixed

- macOS: Fix directly opening from Rule. Thanks to @leipert for contribution #408

## [0.8.0] - 2026-10-09

### Added

- Profiles can now be reordered/removed via drag and drop
- Linux: Support profiles for Brave Origin browser
- Linux: Support profiles for Microsoft Edge browser
- Switched UI library from Druid to Slint

### Fixed

- Linux: Fix profiles of snap-installed browsers not being found. Thanks to @pandlab for contribution #396

## [0.7.5] - 2026-08-28

### Added

- macOS: Support profiles for Brave Origin browser

### Fixed

- Fix unfocusing focused item when moving mouse away. Thanks to @devnullvoid for contribution #341
- Fix crash when chromium has no profile information yet. Fixes #380

## [0.7.4] - 2026-08-09

### Added

- macOS: Support profiles for Helium browser. Thanks to @DontMash for contribution #357
- Linux: Support profiles for Helium browser. Thanks to @tarik02 for contribution #362
- Windows: Support profiles for Helium browser. Thanks to @tarik02 for contribution #362
- Windows: Support profiles for Zen browser. Thanks to @Lockszmith-GH for contribution #366
- macOS: Support profiles for Firefox browser installed via nix. Thanks to @kdn-pton for contribution #358

## [0.7.3] - 2025-11-12

### Added

- macOS: Support profiles for ChatGPT Atlas, Basilisk, Pale Moon and Zen

### Fixed

- Windows: Don't show same browser twice if it has an entry for user and system at the same time. Thanks to @kfatehi for
  contribution #337

## [0.7.2] - 2025-10-04

### Added

- macOS: Support profiles for Comet browser by Perplexity

## [0.7.1] - 2025-09-29

### Added

- Linux: Support profiles for LibreWolf browser. Thanks to @MYanello for contribution #311

### Fixed

- Fix matching URL fragment (the part after #) even if it contains `/`. Fixes #325

## [0.7.0] - 2025-05-22

### Changed

- Browsers is not checking for existing instance of Browsers anymore due to buggy behaviour

### Fixed

- Linux: fix potentially slow querying of current system theme

## [0.6.0] - 2024-09-24

### Fixed

- Linux: fix detecting installed browsers. Fixes #226

### Added

- macOS: Support profiles for Ulaa browser by Zoho
- Linux: Allow setting Browsers as system default browser straight from context menu
- Linux: Set Browsers as system default browser when running install.sh script

## [0.5.9] - 2024-09-21

### Added

- macOS: Support profiles for Ulaa browser by Zoho
- Linux: Allow setting Browsers as system default browser straight from context menu
- Linux: Set Browsers as system default browser when running install.sh script

## [0.5.8] - 2024-08-15

### Added

- Unwrap URLs (Facebook Messenger, Office 365 Safe Links). Fixes #202

## [0.5.7] - 2024-07-27

### Fixed

- Settings: Fixed Open In dropdown always showing default opener as active in Rules editor

## [0.5.6] - 2024-07-14

### Added

- Add light theme support
- macOS: Support profiles for Slimjet and Mullvad browsers
- Linux: fix having multiple Flatpak applications. Thanks to @ptillemans for contribution #188

## [0.5.5] - 2024-04-23

### Added

- macOS: Support Mimestream 1.3.0+ [deep links](https://mimestream.com/help/user-guide/deep-links)
- macOS: Support Floorp Daylight (daily beta build)
- Linux: Support Floorp Thanks to @pricci1 for contribution #155

### Fixed

- Windows: fix segfault by temporarily disabling app icons

## [0.5.4] - 2024-03-13

### Fixed

- Linux: fix detecting Chromium and Vivaldi
- macOS: Fix detecting Workflowy

### Changed

- Linux - use alternative freedesktop implementation to find installed applications and icons
- If browsers which support profiles don't have valid profiles, still show the browser itself. **Requires Refresh**

## [0.5.3] - 2024-02-21

### Fixed

- Fix parsing Firefox containers for latest Firefox version

## [0.5.2] - 2024-02-08

### Fixed

- Disable support for profiles in Arc. See #94
- Really fix opening Private window in Firefox. Thanks to @mpsijm for fix #134
- macOS: Don't exit on lost focus if Settings or About dialog are still open
- Windows: Fix crashing when Zoom is installed
- Include also locked Firefox profiles. Might help with #81

## [0.5.1] - 2024-01-31

### Fixed

- Opening Private window in Firefox. Thanks to @mpsijm for fix #129

## [0.5.0] - 2024-01-27

### Added

- Add Settings dialog for configuring opening rules.
- Add Edge (stable, dev, beta, canary) profile support for Windows. Fixes #88

## [0.4.5] - 2024-01-11

### Fixed

- Disable keyboard shortcuts if About dialog is focused

## [0.4.4] - 2023-12-29

### Fixed

- Windows: Fix various installer issues. Thanks to @Erquint for thorough report #116
- Windows: Don't require "Microsoft Visual C++ Redistributable" to be installed

### Added

- Windows: Add uninstaller to Installed Apps

## [0.4.3] - 2023-10-24

### Fixed

- macOS: Exit on lost focus when application looses focus not the window. #95

## [0.4.2] - 2023-09-25

### Fixed

- Linux: Fix opening Browsers on top of a Snap application window Contribution by @tommoyer. #87
- Linux: Handle more errors when loading app icons. #90
- Linux: Fix initial position in Wayland
- Windows: Fix shortcut in system-wide installation

### Added

- Support deeplink for a Slack canvas
- Linux: uninstall.sh script in the archive

## [0.4.1] - 2023-08-01

### Fixed

- Fix all urls when using Firefox containers #73. Contribution by @blandir.
- macOS: Don't prompt to be default browser on launch. There is an option to set it via default via options menu. #76
- macOS: Workaround for Safari bug where Safari launches Browsers on hard launch. #79

### Added

- Beta configuration to enable for Browsers to quit when clicking outside the Browsers dialog. #77

## [0.4.0] - 2023-07-15

### Fixed

- Windows: Fix install script
- Firefox Containers: Fix urls with `&` and `+` #73

### Added

- Linux: provide rpm package

## [0.3.9] - 2023-06-19

### Fixed:

- Opening browser in private in Linux and Windows when shift + mouse click
- Opening browser in private mode with shift + <number key>

## [0.3.8] - 2023-06-17

### Added

- Linux: provide deb package

## [0.3.7] - 2023-06-16

### Added

- Support Slack desktop app for `<team>.slack.com` urls
- Allow opening browser by numerical key 1, 2, ..., 9, 0

### Fixed:

- Windows: Fix install script
- Windows: Fix shortcut when installing for all users

## [0.3.6] - 2023-05-31

### Added

- Allow installing under system path in Linux (/usr/local/bin/) and Windows (%ProgramFiles%)

### Fixed:

- Make UI a big higher. Might need to reduce it only in Windows, as Windows seems to fit more
- Stable ordering of profiles when refreshing

## [0.3.5]- 2023-05-28

### Added

- Linux: support armv7l (mostly 32-bit raspberry pi)
- Windows: initial support for non-browser apps (Spotify, Linear, Zoom, etc)
- macOS/Windows: Add support for Workflowy app

### Security

- Get rid of `chrono` library with outdated `time` dependency and use our own `rolling-file-rs` fork

### Changed

- macOS: show always on top

### Fixed

- Linux: fix making window visible when clicking on another link
- Windows: fix running install.bat straight from the zip file
- Fix order of apps when restoring a profile
- Fix 3-dot menu button shifting/disappearing when clicking on another link
- Linux: fix window size in LXDE (Openbox)

## [0.3.4] - 2023-05-20

### Changed

- Wildcards in URL rules #18
- Optional default browser #18

### Fixed

- Linux: Opening browsers with multiargument Exec line in .desktop file #32

## [0.3.3] - 2023-05-14

### Fixed

- Windows: show also browsers installed to current user only

## [0.3.2] - 2023-05-14

### Fixed

- Fix opening link in Windows

## [0.3.1] - 2023-05-14

### Changed

- Use cached Chrome profile images instead of downloading from the internet
- Support Chrome profile images picked from image choice
- Use symlink for linux binary

### Added

- Initial Windows support

## [0.3.0] - 2023-05-02

### Fixed

- Allow picking Browsers as a default browser in XFCE

## [0.2.9] - 2023-05-01

### Fixed

- Run only single instance of Browsers. Fixes #15

## [0.2.8] - 2023-04-30

### Fixed

- Linux: Convert .svg icons and cache all used icons as png.

## [0.2.7] - 2023-04-28

### Fixed

- Linux: Use the full binary path in software.Browsers.desktop, because many distros don't have $HOME/.local/bin in PATH
- Linux: Include icon in About dialog and translations
- Linux: Move config file from $HOME/.local/share/software.Browsers/config.json to
  $HOME/.config/software.Browsers/config.json

## [0.2.6] - 2023-04-27

### Fixed

- Recognize chromium.desktop (e.g MX Linux) as Chrome based browser

## [0.2.5] - 2023-04-25

### Fixed

- Improve installation in Linux (auto-creates ~/.local/bin/ directory)
- Don't crash if Firefox is detected, but profiles.ini is missing

## [0.2.4] - 2023-04-25

### Fixed

- Recognize firefox.desktop (e.g KDE Neon) and firefox-esr.desktop (e.g Raspberry Pi OS) as Firefox
- Recognize chromium-browser.desktop (e.g Raspberry Pi OS) as Chrome
- Remove openssl system dependency (ssl is used to verify https when fetching profile images)

## [0.2.3] - 2023-03-29

### Fixed

- Don't crash if a browser doesn't have an icon #12

## [0.2.2] - 2023-03-14

### Fixed

- Set correct version in macOS Browsers.app

## [0.2.1] - 2023-02-15

### Fixed

- Show dialog when clicking a link when About dialog is also open

## [0.2.0] - 2023-02-14

### Fixed

- Update dialog position when clicking a link when old dialog is still open

## [0.1.0] - 2023-01-17

Initial Release

[unreleased]: https://github.com/Browsers-software/browsers/compare/1.1.0..HEAD

[1.1.0]: https://github.com/Browsers-software/browsers/releases/tag/1.1.0

[1.0.9]: https://github.com/Browsers-software/browsers/releases/tag/1.0.9

[1.0.8]: https://github.com/Browsers-software/browsers/releases/tag/1.0.8

[1.0.7]: https://github.com/Browsers-software/browsers/releases/tag/1.0.7

[1.0.6]: https://github.com/Browsers-software/browsers/releases/tag/1.0.6

[1.0.5]: https://github.com/Browsers-software/browsers/releases/tag/1.0.5

[1.0.4]: https://github.com/Browsers-software/browsers/releases/tag/1.0.4

[1.0.3]: https://github.com/Browsers-software/browsers/releases/tag/1.0.3

[1.0.2]: https://github.com/Browsers-software/browsers/releases/tag/1.0.2

[1.0.1]: https://github.com/Browsers-software/browsers/releases/tag/1.0.1

[1.0.0]: https://github.com/Browsers-software/browsers/releases/tag/1.0.0

[0.8.9]: https://github.com/Browsers-software/browsers/releases/tag/0.8.9

[0.8.8]: https://github.com/Browsers-software/browsers/releases/tag/0.8.8

[0.8.7]: https://github.com/Browsers-software/browsers/releases/tag/0.8.7

[0.8.6]: https://github.com/Browsers-software/browsers/releases/tag/0.8.6

[0.8.5]: https://github.com/Browsers-software/browsers/releases/tag/0.8.5

[0.8.4]: https://github.com/Browsers-software/browsers/releases/tag/0.8.4

[0.8.3]: https://github.com/Browsers-software/browsers/releases/tag/0.8.3

[0.8.2]: https://github.com/Browsers-software/browsers/releases/tag/0.8.2

[0.8.1]: https://github.com/Browsers-software/browsers/releases/tag/0.8.1

[0.8.0]: https://github.com/Browsers-software/browsers/releases/tag/0.8.0

[0.7.5]: https://github.com/Browsers-software/browsers/releases/tag/0.7.5

[0.7.4]: https://github.com/Browsers-software/browsers/releases/tag/0.7.4

[0.7.3]: https://github.com/Browsers-software/browsers/releases/tag/0.7.3

[0.7.2]: https://github.com/Browsers-software/browsers/releases/tag/0.7.2

[0.7.1]: https://github.com/Browsers-software/browsers/releases/tag/0.7.1

[0.7.0]: https://github.com/Browsers-software/browsers/releases/tag/0.7.0

[0.6.0]: https://github.com/Browsers-software/browsers/releases/tag/0.6.0

[0.5.9]: https://github.com/Browsers-software/browsers/releases/tag/0.5.9

[0.5.8]: https://github.com/Browsers-software/browsers/releases/tag/0.5.8

[0.5.7]: https://github.com/Browsers-software/browsers/releases/tag/0.5.7

[0.5.6]: https://github.com/Browsers-software/browsers/releases/tag/0.5.6

[0.5.5]: https://github.com/Browsers-software/browsers/releases/tag/0.5.5

[0.5.4]: https://github.com/Browsers-software/browsers/releases/tag/0.5.4

[0.5.3]: https://github.com/Browsers-software/browsers/releases/tag/0.5.3

[0.5.2]: https://github.com/Browsers-software/browsers/releases/tag/0.5.2

[0.5.1]: https://github.com/Browsers-software/browsers/releases/tag/0.5.1

[0.5.0]: https://github.com/Browsers-software/browsers/releases/tag/0.5.0

[0.4.5]: https://github.com/Browsers-software/browsers/releases/tag/0.4.5

[0.4.4]: https://github.com/Browsers-software/browsers/releases/tag/0.4.4

[0.4.3]: https://github.com/Browsers-software/browsers/releases/tag/0.4.3

[0.4.2]: https://github.com/Browsers-software/browsers/releases/tag/0.4.2

[0.4.1]: https://github.com/Browsers-software/browsers/releases/tag/0.4.1

[0.4.0]: https://github.com/Browsers-software/browsers/releases/tag/0.4.0

[0.3.9]: https://github.com/Browsers-software/browsers/releases/tag/0.3.9

[0.3.8]: https://github.com/Browsers-software/browsers/releases/tag/0.3.8

[0.3.7]: https://github.com/Browsers-software/browsers/releases/tag/0.3.7

[0.3.6]: https://github.com/Browsers-software/browsers/releases/tag/0.3.6

[0.3.5]: https://github.com/Browsers-software/browsers/releases/tag/0.3.5

[0.3.4]: https://github.com/Browsers-software/browsers/releases/tag/0.3.4

[0.3.3]: https://github.com/Browsers-software/browsers/releases/tag/0.3.3

[0.3.2]: https://github.com/Browsers-software/browsers/releases/tag/0.3.2

[0.3.1]: https://github.com/Browsers-software/browsers/releases/tag/0.3.1

[0.3.0]: https://github.com/Browsers-software/browsers/releases/tag/0.3.0

[0.2.9]: https://github.com/Browsers-software/browsers/releases/tag/0.2.9

[0.2.8]: https://github.com/Browsers-software/browsers/releases/tag/0.2.8

[0.2.7]: https://github.com/Browsers-software/browsers/releases/tag/0.2.7

[0.2.6]: https://github.com/Browsers-software/browsers/releases/tag/0.2.6

[0.2.5]: https://github.com/Browsers-software/browsers/releases/tag/0.2.5

[0.2.4]: https://github.com/Browsers-software/browsers/releases/tag/0.2.4

[0.2.3]: https://github.com/Browsers-software/browsers/releases/tag/0.2.3

[0.2.2]: https://github.com/Browsers-software/browsers/releases/tag/0.2.2

[0.2.1]: https://github.com/Browsers-software/browsers/releases/tag/0.2.1

[0.2.0]: https://github.com/Browsers-software/browsers/releases/tag/0.2.0

[0.1.0]: https://github.com/Browsers-software/browsers/releases/tag/0.1.0-rc25