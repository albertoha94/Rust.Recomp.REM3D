"""Makes the Windows zip's recomplauncher.json: tools/release/recomplauncher.json, which covers the
three systems, without its Mac and Linux parts, whose packages a Windows zip can't start.

  python windows-manifest.py <recomplauncher.json> <the zip's>
"""
import json
import re
import sys

with open(sys.argv[1], encoding="utf-8") as file:
    manifest = json.load(file)
for step in ("prepare", "start"):
    manifest[step]["program"] = [program for program in manifest[step]["program"] if program.endswith(".exe")]
system = manifest["system"]
for other in ("linux", "macos"):
    system.pop(other, None)
# the sentences of the notes about a Mac
system["notes"] = " ".join(s for s in re.split(r"(?<=\.) (?=[A-Z])", system["notes"]) if not s.startswith("On a Mac"))
text = json.dumps(manifest, indent=2, ensure_ascii=False) + "\n"
left = re.findall(r"\bmac\w*|\blinux|AppImage|\.app\b|steam deck", text, re.IGNORECASE)
if left or not manifest["prepare"]["program"] or not manifest["start"]["program"]:
    sys.exit(f"{sys.argv[1]}: not Windows only once cut: {left}")
with open(sys.argv[2], "w", encoding="utf-8", newline="\n") as file:
    file.write(text)
