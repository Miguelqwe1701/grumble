#!/usr/bin/env bash
# Builds build/Grumble.apk. No Gradle: the app is small and uses no libraries.
# Needs the Android SDK (ANDROID_HOME), the NDK (NDK), a JDK and Rust.
# Usage: ./build.sh [arm64-v8a armeabi-v7a x86_64]
set -euo pipefail
cd "$(dirname "$0")"
API=36
MIN=26
TOOLS=$(ls -d "$ANDROID_HOME"/build-tools/"$API".* | sort -V | tail -1)
JAR="$ANDROID_HOME/platforms/android-$API/android.jar"
BIN="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' ../src-tauri/Cargo.toml | head -1)
IFS=. read -r a b c <<<"$VERSION"
CODE=$((a * 10000 + b * 100 + c))
OUT=build
rm -rf $OUT && mkdir -p $OUT/{res,classes,apk/lib,assets}

for abi in "${@:-arm64-v8a}"; do
    case $abi in
        arm64-v8a) target=aarch64-linux-android clang=aarch64-linux-android ;;
        armeabi-v7a) target=armv7-linux-androideabi clang=armv7a-linux-androideabi ;;
        x86_64) target=x86_64-linux-android clang=x86_64-linux-android ;;
    esac
    rustup target add $target
    linker=CARGO_TARGET_$(tr 'a-z-' 'A-Z_' <<<$target)_LINKER
    # New phones load memory in 16 KB pieces.
    env "$linker=$BIN/$clang$MIN-clang" RUSTFLAGS="-Clink-arg=-Wl,-z,max-page-size=16384" cargo build --release --lib --target $target
    install -D target/$target/release/libgrumble.so $OUT/apk/lib/$abi/libgrumble.so
done

cp -r app/res $OUT/res-in
cp ../src-tauri/icons/icon.png $OUT/res-in/drawable/icon.png
cp -r ../ui/snacks $OUT/assets/snacks
cp -r ../ui/hats $OUT/assets/hats
"$TOOLS/aapt2" compile --dir $OUT/res-in -o $OUT/res.zip
"$TOOLS/aapt2" link -o $OUT/raw.apk -I "$JAR" --manifest app/AndroidManifest.xml -A $OUT/assets --java $OUT/gen \
    --min-sdk-version $MIN --target-sdk-version $API --version-code $CODE --version-name "$VERSION" $OUT/res.zip
javac -Xlint:all,-deprecation,-classfile,-options -Werror --release 17 -cp "$JAR" -d $OUT/classes $(find app/java $OUT/gen -name '*.java')
"$TOOLS/d8" --release --min-api $MIN --lib "$JAR" --output $OUT/apk $(find $OUT/classes -name '*.class')
# The .so files must not be compressed, so the phone can use them straight from the apk.
(cd $OUT/apk && zip -q ../raw.apk classes.dex && zip -q -0 -r ../raw.apk lib)
"$TOOLS/zipalign" -f -P 16 4 $OUT/raw.apk $OUT/aligned.apk

# Without a real key it gets a throwaway one. Good for testing, but the next build then
# cannot be installed over this one.
if [ -z "${KEYSTORE:-}" ]; then
    KEYSTORE=$OUT/test.keystore KEYSTORE_PASSWORD=android
    keytool -genkeypair -keystore $KEYSTORE -storepass $KEYSTORE_PASSWORD -alias grumble -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Grumble test" 2>/dev/null
fi
export KEYSTORE_PASSWORD
"$TOOLS/apksigner" sign --ks "$KEYSTORE" --ks-pass env:KEYSTORE_PASSWORD --out $OUT/Grumble.apk $OUT/aligned.apk
"$TOOLS/apksigner" verify --verbose $OUT/Grumble.apk | head -4
ls -la $OUT/Grumble.apk
