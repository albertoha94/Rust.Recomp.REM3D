"""Tiny ARM constant tracker over the game's code, enough to read the
arguments the engine's startup code passes to functions.

It walks one path forward from a start address, follows unconditional
branches, steps over calls (which clobber r0-r3 and r12) and knows registers
only when they come from constants, literal loads, PC-relative addresses or
arithmetic on known registers.
"""
import json
import struct
from pathlib import Path

import capstone
from capstone import arm as A

BASE = 0x00100000


class Image:
    def __init__(self, build: Path = Path("build")):
        self.data = (build / "code.bin").read_bytes()
        self.layout = json.loads((build / "layout.json").read_text())
        segs = self.layout["segments"]
        self.text = (segs["text"]["address"], segs["text"]["address"] + segs["text"]["size"])
        self.ro = (segs["ro"]["address"], segs["ro"]["address"] + segs["ro"]["size"])
        self.dat = (segs["data"]["address"], segs["data"]["address"] + segs["data"]["size"] + self.layout["bss"])
        self.md = capstone.Cs(capstone.CS_ARCH_ARM, capstone.CS_MODE_ARM)
        self.md.detail = True
        self._insn = {}

    def u32(self, addr: int) -> int | None:
        off = addr - BASE
        if 0 <= off <= len(self.data) - 4:
            return struct.unpack_from("<I", self.data, off)[0]
        return None

    def cstr(self, addr: int, limit: int = 256) -> str | None:
        off = addr - BASE
        if not 0 <= off < len(self.data):
            return None
        end = self.data.find(b"\0", off, off + limit)
        if end < 0:
            return None
        try:
            return self.data[off:end].decode("ascii")
        except UnicodeDecodeError:
            return None

    def in_text(self, a: int) -> bool:
        return self.text[0] <= a < self.text[1]

    def in_ro(self, a: int) -> bool:
        return self.ro[0] <= a < self.ro[1]

    def insn(self, addr: int):
        if addr not in self._insn:
            off = addr - BASE
            got = list(self.md.disasm(self.data[off : off + 4], addr, 1))
            self._insn[addr] = got[0] if got else None
        return self._insn[addr]

    def words(self, start: int, end: int):
        for a in range(start, end, 4):
            yield a, self.u32(a)


def bl_target(word: int, addr: int) -> int | None:
    """Target of an unconditional ARM BL at addr, else None."""
    if word is not None and (word & 0xFF000000) == 0xEB000000:
        imm = word & 0xFFFFFF
        if imm & 0x800000:
            imm -= 0x1000000
        return addr + 8 + imm * 4
    return None


def run(img: Image, start: int, on_call, limit: int = 20000, regs=None):
    """Simulates from start; on_call(addr, target, regs) is called at every BL
    with the registers known there and may return a value for r0."""
    regs = dict(regs or {})
    pc = start
    seen = 0
    while seen < limit:
        seen += 1
        i = img.insn(pc)
        if i is None:
            return
        ops = i.operands
        cond_al = i.cc in (A.ARM_CC_AL, A.ARM_CC_INVALID)
        m = i.mnemonic
        nxt = pc + 4

        def reg(op):
            return op.reg

        def val(op):
            if op.type == A.ARM_OP_IMM:
                return op.imm & 0xFFFFFFFF
            if op.type == A.ARM_OP_REG and op.shift.type == 0:
                if op.reg == A.ARM_REG_PC:
                    return (pc + 8) & 0xFFFFFFFF
                return regs.get(op.reg)
            return None

        def setr(r, v):
            if r == A.ARM_REG_PC:
                return
            if v is None or not cond_al:
                regs.pop(r, None)
            else:
                regs[r] = v & 0xFFFFFFFF

        if m in ("bl", "blx") and ops and ops[0].type == A.ARM_OP_IMM:
            r0 = on_call(pc, ops[0].imm, dict(regs))
            for r in (A.ARM_REG_R1, A.ARM_REG_R2, A.ARM_REG_R3, A.ARM_REG_R12, A.ARM_REG_LR):
                regs.pop(r, None)
            setr(A.ARM_REG_R0, r0)
        elif m == "blx" or (m.startswith("bl") and not m.startswith("bls") and not m.startswith("blt") and not m.startswith("ble") and not m.startswith("blo")):
            for r in (A.ARM_REG_R0, A.ARM_REG_R1, A.ARM_REG_R2, A.ARM_REG_R3, A.ARM_REG_R12, A.ARM_REG_LR):
                regs.pop(r, None)
        elif m == "b" and ops[0].type == A.ARM_OP_IMM:
            nxt = ops[0].imm
        elif m in ("bx",) and cond_al:
            return
        elif m == "pop" and cond_al and any(o.reg == A.ARM_REG_PC for o in ops):
            return
        elif m.startswith("ldm") and cond_al and any(o.type == A.ARM_OP_REG and o.reg == A.ARM_REG_PC for o in ops[1:]):
            return
        elif m == "mov" and len(ops) == 2:
            if ops[0].reg == A.ARM_REG_PC:
                return
            setr(reg(ops[0]), val(ops[1]))
        elif m == "mvn" and len(ops) == 2:
            v = val(ops[1])
            setr(reg(ops[0]), None if v is None else ~v)
        elif m in ("movw",) and len(ops) == 2:
            setr(reg(ops[0]), val(ops[1]))
        elif m == "movt" and len(ops) == 2:
            lo = regs.get(reg(ops[0]))
            setr(reg(ops[0]), None if lo is None else (lo & 0xFFFF) | (ops[1].imm << 16))
        elif m in ("add", "sub", "orr", "and", "eor", "rsb") and len(ops) == 3:
            a, b = val(ops[1]), val(ops[2])
            v = None
            if a is not None and b is not None:
                v = {"add": a + b, "sub": a - b, "orr": a | b, "and": a & b, "eor": a ^ b, "rsb": b - a}[m]
            setr(reg(ops[0]), v)
        elif m == "ldr" and len(ops) == 2 and ops[1].type == A.ARM_OP_MEM:
            mem = ops[1].mem
            if mem.base == A.ARM_REG_PC and mem.index == 0:
                lit = img.u32(pc + 8 + mem.disp)
                setr(reg(ops[0]), lit)
            elif mem.base in regs and mem.index == 0 and img.in_ro(regs[mem.base] + mem.disp):
                setr(reg(ops[0]), img.u32(regs[mem.base] + mem.disp))
            else:
                setr(reg(ops[0]), None)
            if ops[0].reg == A.ARM_REG_PC:
                return
        else:
            # anything else that writes registers makes them unknown
            for r in i.regs_access()[1]:
                regs.pop(r, None)
        pc = nxt
