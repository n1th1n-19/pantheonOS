#!/usr/bin/env python3
"""Copy a newc ("070701") cpio archive, dropping the named paths.

Used to slim an initramfs without unpacking it: unpacking as a normal user would lose root
ownership and device nodes. Every kept entry is copied header and data byte for byte.

usage: cpio_filter.py IN.cpio OUT.cpio [PATH ...]   (PATH as stored, without a leading ./)
"""

import sys

HEADER = 110  # "070701" + 13 fields of 8 hex digits


def pad4(n):
    return (4 - n % 4) % 4


def entries(data):
    pos = 0
    while pos + HEADER <= len(data):
        head = data[pos:pos + HEADER]
        if head[:6] != b"070701":
            raise SystemExit(f"cpio_filter: not a newc entry at offset {pos}")
        filesize = int(head[54:62], 16)
        namesize = int(head[94:102], 16)
        name_start = pos + HEADER
        name = data[name_start:name_start + namesize - 1].decode()
        data_start = name_start + namesize + pad4(HEADER + namesize)
        end = data_start + filesize + pad4(filesize)
        yield name, data[pos:end]
        if name == "TRAILER!!!":
            return
        pos = end


def main(argv):
    if len(argv) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    drop = {p.lstrip("./") for p in argv[3:]}
    with open(argv[1], "rb") as f:
        data = f.read()
    kept = dropped = 0
    with open(argv[2], "wb") as out:
        for name, raw in entries(data):
            if name.lstrip("./") in drop:
                dropped += 1
                continue
            out.write(raw)
            kept += 1
        # the trailer is the last kept entry; pad the archive to 512 bytes like cpio does
        size = out.tell()
        out.write(bytes((512 - size % 512) % 512))
    missing = len(drop) - dropped
    print(f"cpio_filter: kept {kept} entries, dropped {dropped}" + (f", {missing} names not found" if missing else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
