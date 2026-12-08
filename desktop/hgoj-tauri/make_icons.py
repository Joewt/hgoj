import struct
import zlib
from pathlib import Path


def chunk(t: bytes, d: bytes) -> bytes:
    return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)


def make_png_bytes(w: int, h: int, rgb: tuple[int, int, int]) -> bytes:
    raw = b"".join(b"\x00" + bytes((rgb[0], rgb[1], rgb[2], 255)) * w for _ in range(h))
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def write_ico(path: Path, entries: list[tuple[int, bytes]]) -> None:
    count = len(entries)
    header = struct.pack("<HHH", 0, 1, count)
    offset = 6 + 16 * count
    dir_entries = []
    payloads = []
    for size, png_data in entries:
        dim = 0 if size >= 256 else size
        dir_entries.append(struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(png_data), offset))
        payloads.append(png_data)
        offset += len(png_data)
    path.write_bytes(header + b"".join(dir_entries) + b"".join(payloads))


def write_icns(path: Path, png_128: bytes, png_256: bytes, png_512: bytes) -> None:
    blocks = []
    for ostype, data in [(b"ic07", png_128), (b"ic08", png_256), (b"ic09", png_512)]:
        blocks.append(ostype + struct.pack(">I", len(data) + 8) + data)
    body = b"".join(blocks)
    path.write_bytes(b"icns" + struct.pack(">I", len(body) + 8) + body)


def main() -> None:
    icons_dir = Path(__file__).resolve().parent / "icons"
    icons_dir.mkdir(parents=True, exist_ok=True)
    brand_rgb = (37, 99, 235)
    generated: dict[int, bytes] = {}
    for size in (32, 128, 256, 512):
        generated[size] = make_png_bytes(size, size, brand_rgb)

    (icons_dir / "icon.png").write_bytes(generated[512])
    (icons_dir / "128x128.png").write_bytes(generated[128])
    (icons_dir / "32x32.png").write_bytes(generated[32])
    (icons_dir / "tray.png").write_bytes(generated[32])
    write_ico(icons_dir / "icon.ico", [(32, generated[32]), (128, generated[128]), (256, generated[256])])
    write_icns(icons_dir / "icon.icns", generated[128], generated[256], generated[512])
    print("generated PNG, ICO, and ICNS icons")


if __name__ == "__main__":
    main()
