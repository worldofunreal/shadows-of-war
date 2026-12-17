#!/bin/bash
# Local Debug builds only. Pass a destination UDID to select a specific phone.
set -euo pipefail
cd "$(dirname "$0")/.."

mode=${1:-simulator}
id=${2:-}
bundle=games.shadowsofwar.app
derived="$PWD/dist/ios/web-$mode"
args=(-project sow-native/ios/sow_ios.xcodeproj -scheme ShadowsOfWar
      -configuration Debug -derivedDataPath "$derived" -onlyUsePackageVersionsFromResolvedFile
      "MARKETING_VERSION=$(<.version)")

case "$mode" in
  simulator)
    if [[ -z "$id" ]]; then
      phones=$(xcrun simctl list devices available)
      id=$(awk -F '[()]' '/^-- / {ios = /^-- iOS /}
        ios && / iPhone / {
          for (i=2; i<=NF; i++) if (length($i)==36) {
            if (!first) first=$i
            if (/\(Booted\)/) active=$i
          }
        }
        END {print active ? active : first}' <<< "$phones")
    fi
    [[ -n "$id" ]] || { echo "No available iPhone simulator." >&2; exit 1; }
    xcrun simctl bootstatus "$id" -b
    developer=$(xcode-select -p)
    if [[ -d "$developer/Applications/Simulator.app" ]]; then
      open "$developer/Applications/Simulator.app" --args -CurrentDeviceUDID "$id"
    elif [[ -d "$developer/../Applications/DeviceHub.app" ]]; then
      open "$developer/../Applications/DeviceHub.app"
    fi
    xcodebuild "${args[@]}" -destination "platform=iOS Simulator,id=$id" -quiet build
    app="$derived/Build/Products/Debug-iphonesimulator/ShadowsOfWar.app"
    xcrun simctl install "$id" "$app"
    installed=$(xcrun simctl get_app_container "$id" "$bundle" app)
    cmp "$app/ShadowsOfWar" "$installed/ShadowsOfWar"
    xcrun simctl launch --terminate-running-process "$id" "$bundle"
    ;;
  device)
    if [[ -z "$id" ]]; then
      xcrun devicectl list devices
      echo "Usage: $0 device <iPhone UDID>" >&2
      exit 2
    fi
    xcodebuild "${args[@]}" -destination "platform=iOS,id=$id" -quiet build
    app="$derived/Build/Products/Debug-iphoneos/ShadowsOfWar.app"
    codesign --verify --strict "$app"
    xcrun devicectl device install app --device "$id" "$app"
    xcrun devicectl device process launch --device "$id" --terminate-existing "$bundle"
    ;;
  *)
    echo "Usage: $0 simulator [UDID] | device <UDID>" >&2
    exit 2
    ;;
esac
