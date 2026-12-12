<p align="center">
  <img src="https://raw.githubusercontent.com/Browsers-software/browsers/main/resources/icons/256x256/software.Browsers.png" width="128" />
  <h1 align="center">Browsers</h1>
  <h3 align="center">Open the right browser at the right time</h3>
  <h3 align="center">For Linux, Mac and Windows</h3>
</p>

![MIT/Apache 2.0](https://img.shields.io/badge/license-MIT%2FApache-blue.svg)

## Description

Browsers is an intuitive context menu that pops up when you press a link in an app other than a web browser.

**See our website for download links and instructions**<br>
**https://browsers.software**

![Text with web link is shown.
User clicks on the web link.
Popover menu with list of browsers and browser profiles is shown that user can choose from.](docs/browsers.gif "Animated recording of our tool")

### Special Skills

- Non-obtrusive design, looking more like a context menu
- Supports opening popular desktop applications directly, e.g Figma, Linear, Notion, Slack, Spotify, Telegram, Zoom.
- Supports user profiles for browsers based on Chrome and Firefox, and for Ladybird
- Supports Firefox containers (also
  need [Open external links in a container](https://addons.mozilla.org/en-US/firefox/addon/open-url-in-container/)
  extension installed until [#1726634](https://bugzilla.mozilla.org/show_bug.cgi?id=1726634) is resolved)

### Technical Special Skills

- Does not run in the background. Opens and closes only when you use it.
- Runs on Mac, Linux and Windows

### Download

Download for your platform

- macOS
  - To stay up with latest releases, install via homebrew:

        brew install --cask browsers-software/tap/browsers

  - [**Browsers.dmg**](https://github.com/Browsers-software/browsers/releases/latest/download/Browsers.dmg) (Apple Silicon and Intel based Macs)
- Linux
  - DEB package
    - [**browsers_amd64.deb**](https://github.com/Browsers-software/browsers/releases/latest/download/browsers_amd64.deb) (x86_64)
    - [**browsers_arm64.deb**](https://github.com/Browsers-software/browsers/releases/latest/download/browsers_arm64.deb) (arm64)
    - [**browsers_armhf.deb**](https://github.com/Browsers-software/browsers/releases/latest/download/browsers_armhf.deb) (armv7l)
  - RPM package
    - [**browsers.x86_64.rpm**](https://github.com/Browsers-software/browsers/releases/latest/download/browsers.x86_64.rpm) (x86_64)
    - [**browsers.aarch64.rpm**](https://github.com/Browsers-software/browsers/releases/latest/download/browsers.aarch64.rpm) (arm64)
    - [**browsers.armhfp.rpm**](https://github.com/Browsers-software/browsers/releases/latest/download/browsers.armhfp.rpm) (armv7l)
  - Universal - [**browsers_linux.tar.gz**](https://github.com/Browsers-software/browsers/releases/latest/download/browsers_linux.tar.gz) (x86_64, arm64 and armv7l)
  - Nix - [#130](https://github.com/Browsers-software/browsers/issues/130)
  - AUR - [browsers-bin](https://aur.archlinux.org/cgit/aur.git/tree/PKGBUILD?h=browsers-bin) and [browsers-git](https://aur.archlinux.org/cgit/aur.git/tree/PKGBUILD?h=browsers-git)
- Windows
  - [**Microsoft Store**](https://apps.microsoft.com/store/detail/9NRWXSFFB38X?cid=DevShareMTwPCS), or with winget:

        winget install 9NRWXSFFB38X --source msstore

  - [**Browsers_windows.zip**](https://github.com/Browsers-software/browsers/releases/latest/download/Browsers_windows.zip) (x86_64 and arm64)

## Attribution

The user interface is implemented using [Slint](https://slint.dev), licensed under the [Slint Royalty-free License 2.0](https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md).

<a href="https://slint.dev">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/MadeWithSlint-logo-light.svg">
    <img src="docs/MadeWithSlint-logo-dark.svg" width="150" alt="Made with Slint" />
  </picture>
</a>

## Social

* [@BrowsersTweets](https://twitter.com/BrowsersTweets) on Twitter

## License

Browsers is free and open source! All code in this repository is dual-licensed under either:

* MIT License ([LICENSE-MIT](LICENSE-MIT) or [http://opensource.org/licenses/MIT](http://opensource.org/licenses/MIT))
* Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)
  or [http://www.apache.org/licenses/LICENSE-2.0](http://www.apache.org/licenses/LICENSE-2.0))

at your option. This means you can select the license you prefer!

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

## Supporters

- JetBrains provides us a free open-source license for their IDEs
