import zlib, struct
def chunk(t, d):
    return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
def png(path, w, h, rgb):
    raw = b"".join(b"\x00" + bytes((rgb[0], rgb[1], rgb[2], 255)) * w for _ in range(h))
    data = (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9))
            + chunk(b"IEND", b""))
    open(path, "wb").write(data)
for name, size in [("icon.png", 512), ("128x128.png", 128), ("32x32.png", 32), ("tray.png", 32)]:
    png("icons/" + name, size, size, (37, 99, 235))
print("rgba icons ok")
