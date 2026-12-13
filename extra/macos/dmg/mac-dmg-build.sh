#!/usr/bin/env bash

PROJECT_ROOT="../../.."
MACOS_RELEASE_DIR="$PROJECT_ROOT/target/universal-apple-darwin/release"
MACOS_APP_DIR="$MACOS_RELEASE_DIR/Browsers.app"

# Load in some secrets
source "$PROJECT_ROOT/.env" || true

DMG_FROM_DIR="dmg_source"

# Will also be used as the title of the installer
DMG_SRC_DIR="Browsers"

create_dmg() {
  echo "Creating dmg"
  mkdir -p $DMG_SRC_DIR
  mkdir $DMG_SRC_DIR/.background

  cp -r $MACOS_APP_DIR $DMG_SRC_DIR/Browsers.app
  cp $DMG_FROM_DIR/.VolumeIcon.icns $DMG_SRC_DIR/.VolumeIcon.icns
  cp $DMG_FROM_DIR/background.tiff $DMG_SRC_DIR/.background/background.tiff

  # Copies Finder settings (like custom background color and icon placements)
  cp $DMG_FROM_DIR/.DS_Store $DMG_SRC_DIR/.DS_Store

  ln -s /Applications $DMG_SRC_DIR/Applications
  rm -rf $DMG_SRC_DIR/.Trashes

  # The custom-icon flag on the volume root must be set on the mounted volume,
  # because hdiutil doesn't carry it over from the source folder.
  # Mounting with -nobrowse stops macOS from adding a .fseventsd folder to the volume.
  RW_DMG="$DMG_SRC_DIR/../Browsers-rw.dmg"
  hdiutil create -volname "Browsers" -srcfolder $DMG_SRC_DIR -fs HFS+ -format UDRW -ov "$RW_DMG"
  # Use our own mount point, so a leftover "Browsers" disk can't redirect SetFile.
  RW_MOUNT="$(mktemp -d)"
  hdiutil attach -nobrowse -noautoopen -noverify -mountpoint "$RW_MOUNT" "$RW_DMG"
  SetFile -a C "$RW_MOUNT"
  hdiutil detach "$RW_MOUNT"
  rmdir "$RW_MOUNT"
  hdiutil convert "$RW_DMG" -format UDZO -ov -o "$MACOS_RELEASE_DIR/Browsers.dmg"
  rm -f "$RW_DMG"

  # set creator of the file
  #SetFile -c icnC "$DMG_FROM_DIR/.VolumeIcon.icns"

  cp $DMG_FROM_DIR/.VolumeIcon.icns "$DMG_SRC_DIR/copy_VolumeIcon.icns"
  sips -i "$DMG_SRC_DIR/copy_VolumeIcon.icns"

  # let's reuse the temp DMG_SRC_DIR for temp files
  DeRez -only icns "$DMG_SRC_DIR/copy_VolumeIcon.icns" > "$DMG_SRC_DIR/copy_VolumeIcon.rsrc"
  Rez -append "$DMG_SRC_DIR/copy_VolumeIcon.rsrc" -o "$MACOS_RELEASE_DIR/Browsers.dmg"

  # Let's tell the file it has special icon flag set
  SetFile -a C "$MACOS_RELEASE_DIR/Browsers.dmg"

  rm -rf $DMG_SRC_DIR
}

sign() {
  # Sign with hardened runtime (hardened runtime is required for notarization)
  rcodesign sign \
    --p12-file "$P12_FILE" \
    --p12-password "$P12_PASSWORD" \
    --code-signature-flags runtime \
    "$MACOS_RELEASE_DIR/Browsers.dmg"
}

notarize() {
  # Once signed you can do the notarization
  # https://gregoryszorc.com/docs/apple-codesign/main/apple_codesign_getting_started.html#apple-codesign-app-store-connect-api-key

  rcodesign notary-submit \
    --api-key-path "$NOTARY_API_KEY_JSON_FILE" \
    --staple \
    "$MACOS_RELEASE_DIR/Browsers.dmg"
}

create_dmg
sign
notarize