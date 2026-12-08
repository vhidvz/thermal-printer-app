import os
import pty
import select
import sys

master, slave = pty.openpty()
print("DEVICE=" + os.ttyname(slave), flush=True)

out = sys.argv[1]
cause = int(sys.argv[2], 0)

with open(out, "wb"):
    pass

while True:
    ready, _, _ = select.select([master], [], [], 0.5)
    if master not in ready:
        continue
    data = os.read(master, 4096)
    if not data:
        continue
    if len(data) == 3 and data[0] == 0x10 and data[1] == 0x04:
        byte = cause if data[2] == 2 else 0
        os.write(master, bytes([byte]))
    else:
        with open(out, "ab") as receipt:
            receipt.write(data)
