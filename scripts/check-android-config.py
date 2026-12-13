#!/usr/bin/env python3
"""Cheap static checks of the Android configuration. Exits non-zero on any problem."""
import pathlib, re, sys

root = pathlib.Path(__file__).resolve().parent.parent
errors = []

manifest = (root / "app/src/main/AndroidManifest.xml").read_text()
for needle in ("android.hardware.vulkan.version", ".MainActivity", "sensorLandscape"):
    if needle not in manifest:
        errors.append(f"AndroidManifest.xml missing: {needle}")

gradle = (root / "app/build.gradle.kts").read_text()
if 'abiFilters += listOf("arm64-v8a")' not in gradle:
    errors.append("app/build.gradle.kts must restrict ABIs to arm64-v8a")

# JNI symbol names in Rust must match the Kotlin external funs.
kt = (root / "app/src/main/kotlin/com/minecraft3/game/NativeBridge.kt").read_text()
rs = (root / "engine/android/src/lib.rs").read_text()
for name in re.findall(r"external fun (native\w+)", kt):
    if f"Java_com_minecraft3_game_NativeBridge_{name}" not in rs:
        errors.append(f"Rust is missing JNI function for {name}")

for secret in ("*.jks", "*.keystore"):
    if secret not in (root / ".gitignore").read_text():
        errors.append(f".gitignore must ignore {secret}")

if errors:
    print("\n".join("ERROR: " + e for e in errors))
    sys.exit(1)
print("Android config OK")
