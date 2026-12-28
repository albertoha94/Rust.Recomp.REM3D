"""Makes a release's recomplauncher.json: tools/release/recomplauncher.json, which covers the three
systems, without its Mac parts while there is no Mac package. Windows' zip and Linux' AppImage hold the
same one, so RecompLauncher sees both systems in either.

  python no-mac-manifest.py <recomplauncher.json> <the package's> <version>
"""
import json
import re
import sys

with open(sys.argv[1], encoding="utf-8") as file:
    manifest = json.load(file)
appimage = f"Rust.Recomp.REM3D-v{sys.argv[3]}-linux-x86_64.AppImage"
for step, windows in (("prepare", "rem3d-setup.exe"), ("start", "rem3d.exe")):
    programs = [program for program in manifest[step]["program"] if not program.endswith(".app")]
    if programs != [windows, appimage]:
        sys.exit(f"{sys.argv[1]}: {step} has to name {windows} and {appimage}, not {programs}")
    manifest[step]["program"] = programs
# the setup's time on a Mac
manifest["prepare"]["label"] = re.sub(r", [^,()]* on an? \w* ?Mac(?=[,)])", "", manifest["prepare"]["label"])
system = manifest["system"]
system.pop("macos", None)
# the sentences of the notes about a Mac
system["notes"] = " ".join(s for s in re.split(r"(?<=\.) (?=[A-Z])", system["notes"]) if not s.startswith("On a Mac"))
text = json.dumps(manifest, indent=2, ensure_ascii=False) + "\n"
left = re.findall(r"\bmac\w*|\.app\b", text, re.IGNORECASE)
if left:
    sys.exit(f"{sys.argv[1]}: still names a Mac once cut: {left}")
with open(sys.argv[2], "w", encoding="utf-8", newline="\n") as file:
    file.write(text)
