"""Recover MT Framework class information and name functions after it.

MT Framework registers every class at startup with
    MtDTI::MtDTI(dti, name, parent_dti, object_size, ...)
and then stores the DTI's own vtable into it. Slot 2 of that vtable is the
class's factory (newInstance). It allocates the object, runs the
constructors and stores the class's vtable into the object, and that vtable
lists the class's virtual methods.

Writes:
  build/classes.json   every class: name, dti, parent, size, factory, vtable, methods
  build/symbols.csv    address,name,subsystem,kind for every function named

usage: python tools/symbols.py [build dir]
"""
import csv
import json
import sys
from pathlib import Path

from capstone import arm as A

sys.path.insert(0, str(Path(__file__).parent))
from armsim import Image, bl_target, run  # noqa: E402

DTI_CTOR = 0x478E4C  # MtDTI::MtDTI, found from the registration pattern
FACTORY_SLOT = 2
MAX_VTABLE = 400

SUBSYSTEMS = [
    ("draw", ("nDraw", "sLtRender", "sLtShader", "rLtShader", "rTexture", "rModel", "rMaterial", "rVertices",
              "rGeometry", "Render", "Shader", "Texture", "Primitive", "GpuParticle", "cInstancing", "sCheapShadow",
              "rLtProceduralTexture", "sCapture", "cDraw", "BlendState", "DepthStencil", "rVramLoadList")),
    ("sound", ("Sound", "sLtSound", "rLtSound")),
    ("movie", ("Movie",)),
    ("resource", ("sResource", "rArchive", "cResource", "Archive", "SaveData", "sGameResource", "nFile", "cAsync")),
    ("input", ("sPad", "sGamePad", "sLtHID", "sKeyboard", "sMouse", "Vibration", "rVibration")),
    ("ui", ("GUI",)),
    ("system", ("sMain", "sApp", "Applet", "nApplet", "Cec", "nCec", "sNetwork", "sRemoteProcedure", "sDaemon",
                "Thread", "sTool", "sToolBase", "sDuoManager", "sAchievement", "sIDTrofy")),
    ("collision", ("Collision", "nCollision", "BVH", "ConvexHull")),
    ("ai", ("cAI", "rAI", "nAI", "sFsm", "cFsm", "rAIFSM")),
]


def subsystem(name: str) -> str:
    for tag, keys in SUBSYSTEMS:
        if any(k in name for k in keys):
            return tag
    return "game"


def func_start(img: Image, a: int) -> int | None:
    while a > img.text[0]:
        a -= 4
        if (img.u32(a) & 0xFFFF4000) == 0xE92D4000:  # push {..., lr}
            return a
    return None


def find_registrations(img: Image) -> list[dict]:
    sites = [a for a, w in img.words(*img.text) if bl_target(w, a) == DTI_CTOR]
    found: dict[int, dict] = {}

    def on_call(addr, target, regs):
        if target == DTI_CTOR:
            found[addr] = regs
            return regs.get(A.ARM_REG_R0)
        return None

    for start in sorted({func_start(img, s) for s in sites} - {None}):
        run(img, start, on_call)
    out = []
    for call, regs in sorted(found.items()):
        name = img.cstr(regs[A.ARM_REG_R1]) if A.ARM_REG_R1 in regs else None
        if not name or A.ARM_REG_R0 not in regs:
            continue
        out.append({
            "name": name,
            "dti": regs[A.ARM_REG_R0],
            "parent": regs.get(A.ARM_REG_R2),
            "size": regs.get(A.ARM_REG_R3),
            "registered_at": call,
            "dti_vtable": dti_vtable(img, call),
        })
    return out


def dti_vtable(img: Image, call: int) -> int | None:
    """the literal stored into [r0] right after the DTI constructor returns"""
    for k in range(1, 6):
        i = img.insn(call + 4 * k)
        if i and i.mnemonic == "str" and i.operands[1].mem.base == A.ARM_REG_R0 and i.operands[1].mem.disp == 0:
            src = i.operands[0].reg
            for j in range(k - 1, 0, -1):
                p = img.insn(call + 4 * j)
                if p and p.mnemonic == "ldr" and p.operands[0].reg == src and p.operands[1].mem.base == A.ARM_REG_PC:
                    return img.u32(p.address + 8 + p.operands[1].mem.disp)
    return None


def looks_like_vtable(img: Image, v: int) -> bool:
    """armcc drops virtual functions nothing calls and leaves 0 in their slots,
    so a vtable is RO words that are each 0 or code, at least one code"""
    if not img.in_ro(v):
        return False
    first = [img.u32(v + 4 * i) for i in range(6)]
    if any(f is None or not (f == 0 or img.in_text(f)) for f in first[:2]):
        return False
    return any(f and img.in_text(f) for f in first)


def function_end(img: Image, start: int, limit: int = 600) -> int:
    """first unconditional return or tail jump at or after start"""
    a = start
    for _ in range(limit):
        i = img.insn(a)
        if i is None:
            return a
        al = i.cc in (A.ARM_CC_AL, A.ARM_CC_INVALID)
        if al and (i.mnemonic == "bx" or (i.mnemonic == "pop" and any(o.reg == A.ARM_REG_PC for o in i.operands))):
            # a tail jump right before the return still belongs to the function
            return a + 4
        a += 4
    return a


def vtable_stores(img: Image, start: int) -> list[int]:
    """vtables a function stores into the start of an object, in order"""
    end = function_end(img, start)
    loaded: dict[int, int] = {}
    stores = []
    for a in range(start, end, 4):
        i = img.insn(a)
        if i is None:
            break
        # by instruction id, so a conditional ldrne/strne after a null check counts too
        if i.id == A.ARM_INS_LDR and len(i.operands) == 2 and i.operands[1].mem.base == A.ARM_REG_PC and i.operands[1].mem.index == 0:
            loaded[i.operands[0].reg] = img.u32(a + 8 + i.operands[1].mem.disp)
        elif i.id == A.ARM_INS_STR and i.operands[1].mem.disp == 0 and i.operands[1].mem.index == 0:
            v = loaded.get(i.operands[0].reg)
            if v is not None and looks_like_vtable(img, v):
                stores.append(v)
        elif i.mnemonic in ("bl", "blx"):
            for r in (A.ARM_REG_R0, A.ARM_REG_R1, A.ARM_REG_R2, A.ARM_REG_R3, A.ARM_REG_R12):
                loaded.pop(r, None)
    return stores


def last_call(img: Image, start: int) -> int | None:
    """the last function called, by BL or by a tail jump (an unconditional B)"""
    end = function_end(img, start)
    target = None
    for a in range(start, end, 4):
        w = img.u32(a)
        t = bl_target(w, a)
        if t is None and (w & 0xFF000000) == 0xEA000000:
            t = bl_target((w & 0x00FFFFFF) | 0xEB000000, a)
        if t is not None:
            target = t
    return target


def class_vtable(img: Image, factory: int) -> int | None:
    stores = vtable_stores(img, factory)
    if stores:
        return stores[-1]
    # the constructor wasn't inlined: the factory's last call is it
    ctor = last_call(img, factory)
    if ctor and img.in_text(ctor):
        stores = vtable_stores(img, ctor)
        if stores:
            return stores[-1]
    return None


def vtable_methods(img: Image, v: int, vtable_starts: set[int]) -> list[int]:
    methods = []
    for k in range(MAX_VTABLE):
        a = v + 4 * k
        if k and a in vtable_starts:
            break
        f = img.u32(a)
        if f is None or not (f == 0 or img.in_text(f)):
            break
        methods.append(f)
    while methods and methods[-1] == 0:
        methods.pop()
    return methods


def main() -> None:
    build = Path(sys.argv[1] if len(sys.argv) > 1 else "build")
    img = Image(build)
    classes = find_registrations(img)
    by_dti = {c["dti"]: c for c in classes}
    for c in classes:
        dv = c["dti_vtable"]
        c["factory"] = img.u32(dv + 4 * FACTORY_SLOT) if dv else None
        if c["factory"] is not None and not img.in_text(c["factory"]):
            c["factory"] = None
        c["vtable"] = class_vtable(img, c["factory"]) if c["factory"] else None
        parent = by_dti.get(c["parent"])
        c["parent_name"] = parent["name"] if parent else None

    vtable_starts = {c["vtable"] for c in classes if c["vtable"]}
    for c in classes:
        c["methods"] = vtable_methods(img, c["vtable"], vtable_starts) if c["vtable"] else []

    # a slot belongs to the first class up the chain that put its own function there
    def ancestors(c):
        seen = set()
        while c and c["dti"] not in seen:
            seen.add(c["dti"])
            c = by_dti.get(c["parent"])
            if c:
                yield c

    names: dict[int, tuple[str, str, str]] = {}

    def name(addr, label, sub, kind, weight):
        if addr and img.in_text(addr):
            old = names.get(addr)
            if old is None or weight < old[3]:
                names[addr] = (label, sub, kind, weight)

    for c in classes:
        sub = subsystem(c["name"])
        if c["factory"]:
            name(c["factory"], f"{c['name']}::MyDTI::newInstance", sub, "factory", 0)
        for slot, f in enumerate(c["methods"]):
            inherited = any(len(p["methods"]) > slot and p["methods"][slot] == f for p in ancestors(c))
            if f and not inherited:
                # shared bodies (empty functions etc.) keep the most basic class that uses them
                name(f, f"{c['name']}::vf{slot}", sub, "virtual", 1 + len(list(ancestors(c))))

    # names worked out by hand win over generated ones
    manual = Path(__file__).parent / "manual_symbols.csv"
    if manual.exists():
        with manual.open(newline="") as f:
            for row in csv.DictReader(f):
                names[int(row["address"], 16)] = (row["name"], row["subsystem"], "manual", -1)

    out = build / "classes.json"
    out.write_text(json.dumps([{**c, "methods": [hex(m) for m in c["methods"]]} for c in classes], indent=1,
                              default=lambda v: hex(v) if isinstance(v, int) else v))
    with (build / "symbols.csv").open("w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["address", "name", "subsystem", "kind"])
        for addr in sorted(names):
            label, sub, kind, _ = names[addr]
            w.writerow([f"0x{addr:08X}", label, sub, kind])

    with_vt = sum(1 for c in classes if c["vtable"])
    print(f"{len(classes)} classes, {sum(1 for c in classes if c['factory'])} with a factory, {with_vt} with a vtable")
    print(f"{len(names)} functions named -> {build / 'symbols.csv'}")
    counts: dict[str, int] = {}
    for label, sub, kind, _ in names.values():
        counts[sub] = counts.get(sub, 0) + 1
    print("  " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items(), key=lambda kv: -kv[1])))


if __name__ == "__main__":
    main()
