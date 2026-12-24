#!/bin/sh
# Makes our own F-Droid repository, a folder of static files, from the published APK:
#   packaging/android/fdroid/repo.sh unhush-fdroid.apk OUT
# Signed with the same key as the APK: UNHUSH_KEYSTORE, UNHUSH_KEYSTORE_PASSWORD, UNHUSH_KEY_ALIAS.
# Needs fdroidserver and apksigner (Debian has both).
set -eu
HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$(cd "$HERE/../../.." && pwd); ID=io.github.canersin.unhush
URL=https://canersin.github.io/unhush/fdroid/repo
APK=$(realpath "$1"); mkdir -p "$2"; OUT=$(realpath "$2")
V=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1); CODE=$(sed -n 's/^android-version-code = //p' "$ROOT/Cargo.toml")
KEY=$(sed -n 's/^AllowedAPKSigningKeys: //p' "$HERE/$ID.yml" | tr a-f A-F)
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT; cd "$TMP"

mkdir -p repo metadata
cp "$APK" "repo/${ID}_$CODE.apk"
sed "s/^CurrentVersion: .*/CurrentVersion: $V/; s/^CurrentVersionCode: .*/CurrentVersionCode: $CODE/" "$HERE/$ID.yml" > "metadata/$ID.yml"
cp -r "$ROOT/fastlane/metadata/android" "metadata/$ID"
cp "metadata/$ID/en-US/images/icon.png" icon.png
cat > config.yml <<EOF
repo_url: $URL
repo_name: Unhush
repo_description: Unhush, straight from its developer.
repo_icon: icon.png
archive_older: 0
keystore: $(realpath "$UNHUSH_KEYSTORE")
repo_keyalias: $UNHUSH_KEY_ALIAS
keystorepass: {env: UNHUSH_KEYSTORE_PASSWORD}
keypass: {env: UNHUSH_KEYSTORE_PASSWORD}
EOF
chmod 600 config.yml
fdroid update
# An APK with another name, version or key is left out with only a warning
grep -q "\"packageName\": *\"$ID\"" repo/index-v1.json && grep -q "\"versionCode\": *$CODE\b" repo/index-v1.json || { echo "$APK is not in the repository" >&2; exit 1; }

mkdir -p "$OUT/fdroid"; rm -rf "$OUT/fdroid/repo"; cp -r repo "$OUT/fdroid/repo"
cp icon.png "$OUT/icon.png"
sed "s|@LINK@|$URL?fingerprint=$KEY|g; s|@KEY@|$KEY|g; s|@URL@|$URL|g" "$HERE/page.html" > "$OUT/index.html"
