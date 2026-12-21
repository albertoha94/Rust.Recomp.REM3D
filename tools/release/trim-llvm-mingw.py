"""Copies the parts of an llvm-mingw (UCRT, x86_64 host) folder that the release's setup step
(rem3d-setup.exe) needs to compile the game's C and link rem3d_game.dll: clang, lld, and only the
headers and libraries that C uses. Leaves out other targets, C++, debuggers, Python and tools.
(After Recomp.RED's tools/release/trim-llvm-mingw.py.)

    python -I tools/release/trim-llvm-mingw.py <llvm-mingw folder> <port\\code> <librem3d.a> <out>

Which headers and libraries: a probe build with the full toolchain lists them (-MD, and the
linker's -verbose): of 3dsrecomp's C from a dev build (port\\code, made by build.ps1 -Recompile:
entries.c, natives.c and the first code file, which include every header the generated C does)
and of every override in overrides\\. Nothing of that probe is kept; only the toolchain's own files
are copied. llvm-mingw: https://github.com/mstorsjo/llvm-mingw (LLVM: Apache-2.0 with LLVM
exceptions; MinGW-w64: its own licences, copied along).
"""
import glob
import os
import re
import shutil
import subprocess
import sys
import tempfile

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def main():
    if len(sys.argv) != 5 or not os.path.isfile(os.path.join(sys.argv[1], "bin", "clang-target-wrapper.exe")):
        sys.exit("usage: trim-llvm-mingw.py <llvm-mingw folder> <port\\code> <librem3d.a> <output folder>")
    src, code, implib, dst = (os.path.abspath(p) for p in sys.argv[1:])
    shutil.rmtree(dst, ignore_errors=True)
    os.makedirs(os.path.join(dst, "bin"))

    # The real compiler (clang.exe in llvm-mingw is a small wrapper) and the linker, with the DLLs
    # they load. The .cfg files give clang llvm-mingw's defaults (compiler-rt, lld) for its
    # default target, x86_64-w64-windows-gnu.
    clang = sorted(glob.glob(os.path.join(src, "bin", "clang-[0-9]*.exe")))[0]
    shutil.copy2(clang, os.path.join(dst, "bin", "clang.exe"))
    for pat in ["ld.lld.exe", "libLLVM-*.dll", "libclang-cpp.dll", "libc++.dll", "libunwind.dll",
                "x86_64-w64-windows-gnu.cfg", "mingw32-common.cfg"]:
        for f in glob.glob(os.path.join(src, "bin", pat)):
            shutil.copy2(f, os.path.join(dst, "bin"))
    shutil.copy2(os.path.join(dst, "bin", "x86_64-w64-windows-gnu.cfg"), os.path.join(dst, "bin", "x86_64-w64-mingw32.cfg"))

    # Probe build with the full toolchain, as the setup builds (3dsrecomp's flags, -shared -static).
    cc = os.path.join(src, "bin", "x86_64-w64-mingw32-clang.exe")
    flags = ["-O2", "-ffp-contract=off", "-fno-math-errno", "-w", "-I", code]
    first = sorted(glob.glob(os.path.join(code, "code[0-9]*.c")))[0]
    sources = [os.path.join(code, "entries.c"), os.path.join(code, "natives.c"), first]
    sources += sorted(glob.glob(os.path.join(REPO, "overrides", "*.c")))
    used = set()
    with tempfile.TemporaryDirectory() as probe:
        objects = []
        for i, source in enumerate(sources):
            obj, dep = os.path.join(probe, f"{i}.o"), os.path.join(probe, f"{i}.d")
            subprocess.run([cc, *flags, "-MD", "-MF", dep, "-c", source, "-o", obj], check=True)
            objects.append(obj)
            # every file the compiler read: headers and the .inl files some include (stdio.h: swprintf.inl)
            for word in re.split(r"\s+", open(dep).read().replace("\\\n", " ")):
                if word and not word.endswith((":", ".o", ".c")):
                    used.add(word)
        # only a few of the code files: the rest of the game's functions stay unresolved
        link = subprocess.run([cc, "-shared", "-static", "-s", "-o", os.path.join(probe, "probe.dll"), *objects, implib,
                               "-Wl,-Xlink=-force:unresolved", "-Wl,-verbose"],
                              check=True, capture_output=True, text=True)
        for word in re.findall(r"[^\s()]+\.(?:a|o)\b", link.stdout + link.stderr):
            used.add(word)

    norm_src = os.path.normcase(os.path.normpath(src))
    headers = libs = 0
    for path in sorted(used):
        full = os.path.normcase(os.path.normpath(path))
        if not full.startswith(norm_src + os.sep):
            continue  # 3dsrecomp's own headers, the probe's objects, librem3d.a
        rel = os.path.relpath(full, norm_src)
        os.makedirs(os.path.join(dst, os.path.dirname(rel)), exist_ok=True)
        shutil.copy2(os.path.join(src, rel), os.path.join(dst, rel))
        if not rel.endswith((".a", ".o")):
            headers += 1
        else:
            libs += 1
    shutil.copy2(os.path.join(src, "LICENSE.TXT"), os.path.join(dst, "LICENSE.TXT"))
    # MinGW-w64's licences (its runtime is linked into rem3d_game.dll).
    shutil.copytree(os.path.join(src, "x86_64-w64-mingw32", "share", "mingw32"), os.path.join(dst, "licenses-mingw-w64"))
    size = sum(os.path.getsize(os.path.join(d, f)) for d, _, fs in os.walk(dst) for f in fs)
    print(f"kept {headers} headers, {libs} libraries: {size / 1048576:.0f} MB in {dst}")
    if headers == 0 or libs == 0:
        sys.exit("nothing found to keep: the probe build's output wasn't understood")

    # the same probe with the trimmed compiler, which has to be enough on its own
    with tempfile.TemporaryDirectory() as check:
        objects = []
        for i, source in enumerate(sources):
            obj = os.path.join(check, f"{i}.o")
            subprocess.run([os.path.join(dst, "bin", "clang.exe"), *flags, "-c", source, "-o", obj], check=True)
            objects.append(obj)
        subprocess.run([os.path.join(dst, "bin", "clang.exe"), "-shared", "-static", "-s", "-o", os.path.join(check, "probe.dll"),
                        *objects, implib, "-Wl,-Xlink=-force:unresolved"], check=True, capture_output=True)
    print("the trimmed compiler builds the probe on its own")


if __name__ == "__main__":
    main()
