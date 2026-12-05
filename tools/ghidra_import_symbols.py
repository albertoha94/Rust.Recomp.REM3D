# Ghidra script: names functions from build/symbols.csv.
# Load build/code.bin in Ghidra as raw binary, ARM:LE:32:v6, base address 0x00100000,
# then run this from the Script Manager and pick symbols.csv.
#@category RE3D
import csv

from ghidra.program.model.symbol import SourceType

path = askFile("symbols.csv from tools/symbols.py", "Import").getAbsolutePath()
listing = currentProgram.getFunctionManager()
done = 0
with open(path) as f:
    for row in csv.DictReader(f):
        addr = toAddr(int(row["address"], 16))
        name = row["name"].replace("::", "__").replace(" ", "_")
        func = listing.getFunctionAt(addr) or createFunction(addr, None)
        if func is not None:
            func.setName(name, SourceType.IMPORTED)
            func.setComment("subsystem: %s (%s)" % (row["subsystem"], row["kind"]))
            done += 1
print("named %d functions" % done)
