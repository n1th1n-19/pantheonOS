#!/usr/bin/env python3
"""Android sparse image format (the format odin4 and fastboot flash), standard library only.

pack RAW OUT     write OUT as a sparse image of RAW; holes in RAW become "don't care" chunks
unpack SIMG OUT  expand a sparse image back to a raw file
"""

import os
import struct
import sys

MAGIC = 0xED26FF3A
BLOCK = 4096
RAW, FILL, DONT_CARE, CRC32 = 0xCAC1, 0xCAC2, 0xCAC3, 0xCAC4
FILE_HEADER = struct.Struct("<IHHHHIIII")  # magic, major, minor, file_hdr_sz, chunk_hdr_sz, blk_sz, total_blks, total_chunks, checksum
CHUNK_HEADER = struct.Struct("<HHII")  # type, reserved, chunk_sz (blocks), total_sz (bytes, header included)
MAX_RAW_BLOCKS = 16384  # 64 MiB per raw chunk keeps chunks small for the flasher


def data_ranges(fd, size):
    """Yield (start, end) byte ranges that hold data, using SEEK_DATA/SEEK_HOLE."""
    pos = 0
    while pos < size:
        try:
            start = os.lseek(fd, pos, os.SEEK_DATA)
        except OSError:  # ENXIO: no more data
            return
        end = os.lseek(fd, start, os.SEEK_HOLE)
        yield start, min(end, size)
        pos = end


def pack(raw_path, out_path):
    size = os.path.getsize(raw_path)
    if size % BLOCK:
        raise SystemExit(f"sparse: {raw_path} size {size} is not a multiple of {BLOCK}")
    total_blocks = size // BLOCK
    chunks = []  # (type, first_block, block_count)
    fd = os.open(raw_path, os.O_RDONLY)
    try:
        cursor = 0
        for start, end in data_ranges(fd, size):
            first = start // BLOCK
            last = -(-end // BLOCK)  # round up
            if first > cursor:
                chunks.append((DONT_CARE, cursor, first - cursor))
            first = max(first, cursor)
            while first < last:
                n = min(MAX_RAW_BLOCKS, last - first)
                chunks.append((RAW, first, n))
                first += n
            cursor = last
        if cursor < total_blocks:
            chunks.append((DONT_CARE, cursor, total_blocks - cursor))

        with open(out_path, "wb") as out:
            out.write(FILE_HEADER.pack(MAGIC, 1, 0, FILE_HEADER.size, CHUNK_HEADER.size, BLOCK, total_blocks, len(chunks), 0))
            for kind, first, count in chunks:
                if kind == RAW:
                    out.write(CHUNK_HEADER.pack(RAW, 0, count, CHUNK_HEADER.size + count * BLOCK))
                    os.lseek(fd, first * BLOCK, os.SEEK_SET)
                    remaining = count * BLOCK
                    while remaining:
                        buf = os.read(fd, min(remaining, 1 << 20))
                        if not buf:  # past end of file inside the last block: pad with zeros
                            buf = bytes(remaining)
                        out.write(buf)
                        remaining -= len(buf)
                else:
                    out.write(CHUNK_HEADER.pack(DONT_CARE, 0, count, CHUNK_HEADER.size))
    finally:
        os.close(fd)


def unpack(simg_path, out_path):
    with open(simg_path, "rb") as f, open(out_path, "wb") as out:
        magic, major, _minor, fhs, chs, blk, total_blocks, total_chunks, _ = FILE_HEADER.unpack(f.read(FILE_HEADER.size))
        if magic != MAGIC or major != 1:
            raise SystemExit(f"sparse: {simg_path} is not an Android sparse image")
        f.seek(fhs)
        for _ in range(total_chunks):
            kind, _r, count, total = CHUNK_HEADER.unpack(f.read(CHUNK_HEADER.size))
            f.seek(chs - CHUNK_HEADER.size, os.SEEK_CUR)
            payload = total - chs
            if kind == RAW:
                remaining = count * blk
                while remaining:
                    buf = f.read(min(remaining, 1 << 20))
                    out.write(buf)
                    remaining -= len(buf)
            elif kind == FILL:
                pattern = f.read(4)
                out.write(pattern * (count * blk // 4))
            elif kind == DONT_CARE:
                out.seek(count * blk, os.SEEK_CUR)
            elif kind == CRC32:
                f.seek(payload, os.SEEK_CUR)
            else:
                raise SystemExit(f"sparse: unknown chunk type {kind:#x}")
        out.truncate(total_blocks * blk)


def main(argv):
    if len(argv) != 4 or argv[1] not in ("pack", "unpack"):
        print(__doc__, file=sys.stderr)
        return 2
    (pack if argv[1] == "pack" else unpack)(argv[2], argv[3])
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
