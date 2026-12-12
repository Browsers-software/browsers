# Build Universal macOS binary

    rustup target add x86_64-apple-darwin
    rustup target add aarch64-apple-darwin

    ./build-mac.sh

## Try the App Sandbox

To see what works in a sandboxed build, make an ad-hoc signed copy of the app bundle:

    extra/macos/sandbox-test.sh target/universal-apple-darwin/release/Browsers.app

This creates `target/sandbox-test/Browsers.app`, using `extra/macos/Entitlements.plist`.
It is not for distribution.

# Build Linux binary

## Setup (e.g Ubuntu)

    sudo apt install build-essential

## Setup (e.g Fedora)

    sudo dnf groupinstall "Development Tools"

## Build Natively

    cargo build --release

## Or build via zigbuild

    brew install zig
    cargo install --locked cargo-zigbuild
    ./build-linux.sh

# Windows builds compile Skia

The C/C++ runtime is linked statically (`.cargo/config.toml`), and there is no prebuilt Skia for that,
so the first build compiles Skia from source. It needs Python 3 and LLVM/Clang 22 or newer,
with `LLVM_HOME` pointing to it.

# Build Windows MSI installers

In Git Bash on Windows:

    ./build-windows-msi.sh

This creates unsigned `target/universal-pc-windows-msvc/release/Browsers_x64.msi` and `Browsers_arm64.msi`,
which install for all users.
No extra tools are needed for packaging, see `extra/windows/msi/build-msi.ps1`.

# Build Windows MSIX package

Needs Windows 10 2004 (build 19041) or newer to run.
In Git Bash on Windows, with the Windows SDK installed:

    ./build-windows-msix.sh

This creates an unsigned `target/msix/Browsers.msixbundle`.

For the Microsoft Store, upload that file (the Store signs it), after setting
`MSIX_IDENTITY_NAME`, `MSIX_PUBLISHER` and `MSIX_PUBLISHER_DISPLAY_NAME`
to the values from Partner Center.

To try it locally without signing, enable Developer Mode in Windows and register the unpacked layout
(PowerShell, use `arm64` instead of `x64` on ARM):

    Add-AppxPackage -Register target\msix\x64\AppxManifest.xml

## Publishing to the Store from CI

CI builds the bundle on every push, and submits it to the Store on tags.
The first submission has to be made by hand in Partner Center.
The Store's "What's new" text comes from the tag's section in `CHANGELOG.md`.

Variables in the `PROD_2028` environment:

- `MS_STORE_PRODUCT_ID` (Store ID of the product)

Secrets in the `PROD_2028` environment:

- `AZURE_AD_TENANT_ID`, `AZURE_AD_APPLICATION_CLIENT_ID`, `AZURE_AD_APPLICATION_SECRET`
  (Entra app registration, added in Partner Center with the Manager role)
- `MS_STORE_SELLER_ID` (Partner Center account settings)
- `MSIX_IDENTITY_NAME`, `MSIX_PUBLISHER`, `MSIX_PUBLISHER_DISPLAY_NAME` (Product identity)

# Updating to a very new crate version

This applies only when `global-min-publish-age` is enabled in `.cargo/config.toml`, it is currently switched off.
Cargo then only picks versions that are at least that old.
To take a newer one, for example to get an urgent fix, skip the check for that one command:

```sh
CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p <crate>
```

Preferably name the crate with `-p`, and check what changed in `Cargo.lock`.
