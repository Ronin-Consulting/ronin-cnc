#!/usr/bin/env python3
"""
CPS Image Converter for Command & Conquer / Red Alert

CPS files are compressed image files used by Westwood Studios games.
This tool can convert CPS files to PNG and back.

Usage:
    python cps_converter.py decode <input.cps> <output.png>
    python cps_converter.py encode <input.png> <output.cps> [--palette <palette.cps>]
    python cps_converter.py info <input.cps>

CPS Format:
    - uint16: file_size (total size minus 2)
    - uint8: compression method (4 = LCW)
    - uint8: pad (0)
    - uint32: uncompressed size
    - uint16: skip (768 for palette)
    - [skip bytes]: palette data (768 bytes = 256 RGB triplets, 6-bit color)
    - [rest]: LCW compressed image data
"""

import argparse
import struct
import sys
from pathlib import Path
from typing import Tuple, Optional

# Try to import PIL for PNG support
try:
    from PIL import Image
    HAS_PIL = True
except ImportError:
    HAS_PIL = False


# Compression types
NOCOMPRESS = 0
LZW12 = 1
LZW14 = 2
HORIZONTAL = 3  # RLE
LCW = 4  # Westwood proprietary


def lcw_decompress(source: bytes, uncompressed_size: int) -> bytes:
    """
    Decompress LCW compressed data.

    LCW compression codes:
    - 0xxxyyyy yyyyyyyy: short copy - back y bytes, run x+3 from dest
    - 10xxxxxx n1..nx+1: medium literal - copy next x+1 bytes from source
    - 11xxxxxx w1: medium copy - x+3 bytes from offset w1 in dest
    - 11111111 w1 w2: long copy - w1 bytes from offset w2 in dest
    - 11111110 w1 b1: long run - fill w1 bytes with b1
    - 10000000: end of data
    """
    dest = bytearray(uncompressed_size)
    src_pos = 0
    dest_pos = 0

    while dest_pos < uncompressed_size and src_pos < len(source):
        op_code = source[src_pos]
        src_pos += 1

        if not (op_code & 0x80):
            # Short copy from destination (0xxxyyyy yyyyyyyy)
            count = (op_code >> 4) + 3
            if src_pos >= len(source):
                break
            offset = source[src_pos] + ((op_code & 0x0F) << 8)
            src_pos += 1

            copy_pos = dest_pos - offset
            count = min(count, uncompressed_size - dest_pos)
            for _ in range(count):
                if copy_pos >= 0 and copy_pos < len(dest):
                    dest[dest_pos] = dest[copy_pos]
                dest_pos += 1
                copy_pos += 1

        elif not (op_code & 0x40):
            # Medium literal or end (10xxxxxx)
            if op_code == 0x80:
                # End of data
                break
            else:
                # Medium literal copy from source
                count = op_code & 0x3F
                for _ in range(count):
                    if src_pos < len(source) and dest_pos < uncompressed_size:
                        dest[dest_pos] = source[src_pos]
                        src_pos += 1
                        dest_pos += 1

        elif op_code == 0xFE:
            # Long run (fill with byte)
            if src_pos + 2 >= len(source):
                break
            count = source[src_pos] | (source[src_pos + 1] << 8)
            data = source[src_pos + 2]
            src_pos += 3

            count = min(count, uncompressed_size - dest_pos)
            for _ in range(count):
                dest[dest_pos] = data
                dest_pos += 1

        elif op_code == 0xFF:
            # Long copy from destination
            if src_pos + 3 >= len(source):
                break
            count = source[src_pos] | (source[src_pos + 1] << 8)
            offset = source[src_pos + 2] | (source[src_pos + 3] << 8)
            src_pos += 4

            count = min(count, uncompressed_size - dest_pos)
            for _ in range(count):
                if offset < len(dest):
                    dest[dest_pos] = dest[offset]
                dest_pos += 1
                offset += 1

        else:
            # Medium copy from destination (11xxxxxx w1)
            count = (op_code & 0x3F) + 3
            if src_pos + 1 >= len(source):
                break
            offset = source[src_pos] | (source[src_pos + 1] << 8)
            src_pos += 2

            count = min(count, uncompressed_size - dest_pos)
            for _ in range(count):
                if offset < len(dest):
                    dest[dest_pos] = dest[offset]
                dest_pos += 1
                offset += 1

    return bytes(dest)


def lcw_compress(source: bytes) -> bytes:
    """
    Compress data using LCW compression.

    This is a simplified implementation that uses:
    - Literal runs for non-repeating data
    - RLE for repeating bytes
    - Back-references for repeated sequences
    """
    dest = bytearray()
    src_len = len(source)
    pos = 0

    while pos < src_len:
        # Look for a run of identical bytes (RLE)
        run_len = 1
        while pos + run_len < src_len and source[pos + run_len] == source[pos] and run_len < 65535:
            run_len += 1

        # If we have a good run, encode it
        if run_len >= 4:
            if run_len <= 64:
                # Can use medium copy with offset 0? No, use long run
                # Long run: 0xFE, count (2 bytes), byte
                dest.append(0xFE)
                dest.append(run_len & 0xFF)
                dest.append((run_len >> 8) & 0xFF)
                dest.append(source[pos])
            else:
                # Long run
                dest.append(0xFE)
                dest.append(run_len & 0xFF)
                dest.append((run_len >> 8) & 0xFF)
                dest.append(source[pos])
            pos += run_len
            continue

        # Look for a back-reference match
        best_match_len = 0
        best_match_offset = 0

        # Search window - up to 4096 bytes back for short copy, 65535 for long
        search_start = max(0, pos - 4095)

        for search_pos in range(search_start, pos):
            match_len = 0
            while (pos + match_len < src_len and
                   match_len < 65535 and
                   source[search_pos + match_len] == source[pos + match_len]):
                match_len += 1
                # Don't let the match go past current position for short copies
                if search_pos + match_len >= pos:
                    break

            if match_len > best_match_len:
                best_match_len = match_len
                best_match_offset = pos - search_pos

        # Use back-reference if it's worth it
        if best_match_len >= 3:
            if best_match_len <= 10 and best_match_offset <= 4095:
                # Short copy: 0xxxyyyy yyyyyyyy
                # x = count - 3 (0-7), y = offset (0-4095)
                count_bits = (best_match_len - 3) & 0x07
                offset_high = (best_match_offset >> 8) & 0x0F
                offset_low = best_match_offset & 0xFF
                dest.append((count_bits << 4) | offset_high)
                dest.append(offset_low)
            elif best_match_len <= 64:
                # Medium copy: 11xxxxxx w1
                # x = count - 3, w1 = absolute offset
                abs_offset = pos - best_match_offset
                dest.append(0xC0 | ((best_match_len - 3) & 0x3F))
                dest.append(abs_offset & 0xFF)
                dest.append((abs_offset >> 8) & 0xFF)
            else:
                # Long copy: 0xFF w1 w2
                abs_offset = pos - best_match_offset
                dest.append(0xFF)
                dest.append(best_match_len & 0xFF)
                dest.append((best_match_len >> 8) & 0xFF)
                dest.append(abs_offset & 0xFF)
                dest.append((abs_offset >> 8) & 0xFF)
            pos += best_match_len
            continue

        # No good match found, emit literal bytes
        literal_start = pos
        literal_count = 0

        while pos < src_len and literal_count < 63:
            # Check if next position would be better as RLE or back-ref
            if pos + 3 < src_len:
                # Check for RLE
                if source[pos] == source[pos + 1] == source[pos + 2] == source[pos + 3]:
                    break

            literal_count += 1
            pos += 1

        if literal_count > 0:
            # Medium literal: 10xxxxxx followed by x+1 bytes
            dest.append(0x80 | literal_count)
            dest.extend(source[literal_start:literal_start + literal_count])

    # End marker
    dest.append(0x80)

    return bytes(dest)


class CPSFile:
    """Handles reading and writing CPS image files."""

    def __init__(self):
        self.width = 320
        self.height = 200
        self.palette: Optional[bytes] = None
        self.pixels: Optional[bytes] = None
        self.compression = LCW

    @classmethod
    def from_file(cls, filepath: str) -> 'CPSFile':
        """Load a CPS file from disk."""
        cps = cls()

        with open(filepath, 'rb') as f:
            data = f.read()

        # Parse header
        # uint16: file_size (doesn't include this field)
        file_size = struct.unpack('<H', data[0:2])[0]

        # CompHeaderType
        method = data[2]
        pad = data[3]
        uncomp_size = struct.unpack('<I', data[4:8])[0]
        skip = struct.unpack('<H', data[8:10])[0]

        cps.compression = method

        # Determine dimensions from uncompressed size
        if uncomp_size == 64000:
            cps.width, cps.height = 320, 200
        elif uncomp_size == 256000:
            cps.width, cps.height = 640, 400
        else:
            # Try to guess - assume 320 width
            cps.width = 320
            cps.height = uncomp_size // 320

        # Read palette if present
        offset = 10
        if skip > 0:
            cps.palette = data[offset:offset + skip]
            offset += skip

        # Read compressed data
        compressed_data = data[offset:]

        # Decompress
        if method == LCW:
            cps.pixels = lcw_decompress(compressed_data, uncomp_size)
        elif method == NOCOMPRESS:
            cps.pixels = compressed_data[:uncomp_size]
        else:
            raise ValueError(f"Unsupported compression method: {method}")

        return cps

    def to_file(self, filepath: str):
        """Save to a CPS file."""
        if self.pixels is None:
            raise ValueError("No pixel data to save")

        # Compress the pixel data
        if self.compression == LCW:
            compressed = lcw_compress(self.pixels)
        else:
            compressed = self.pixels

        # Build the file
        uncomp_size = len(self.pixels)
        skip = len(self.palette) if self.palette else 0

        # Calculate file size (everything after the first 2 bytes)
        file_size = 8 + skip + len(compressed)  # header + palette + data

        with open(filepath, 'wb') as f:
            # File size
            f.write(struct.pack('<H', file_size))
            # Compression method
            f.write(struct.pack('B', self.compression))
            # Pad
            f.write(struct.pack('B', 0))
            # Uncompressed size
            f.write(struct.pack('<I', uncomp_size))
            # Skip (palette size)
            f.write(struct.pack('<H', skip))
            # Palette
            if self.palette:
                f.write(self.palette)
            # Compressed data
            f.write(compressed)

    def to_png(self, filepath: str):
        """Convert to PNG file."""
        if not HAS_PIL:
            raise RuntimeError("PIL/Pillow is required for PNG conversion. Install with: pip install Pillow")

        if self.pixels is None:
            raise ValueError("No pixel data to convert")

        # Create image
        img = Image.new('P', (self.width, self.height))
        img.putdata(self.pixels)

        # Set palette (CPS uses 6-bit color, scale to 8-bit)
        if self.palette:
            # Convert 6-bit palette to 8-bit
            palette_8bit = []
            for i in range(0, min(768, len(self.palette)), 3):
                r = (self.palette[i] & 0x3F) * 4
                g = (self.palette[i + 1] & 0x3F) * 4
                b = (self.palette[i + 2] & 0x3F) * 4
                palette_8bit.extend([r, g, b])
            # Pad to 256 colors if needed
            while len(palette_8bit) < 768:
                palette_8bit.extend([0, 0, 0])
            img.putpalette(palette_8bit)

        img.save(filepath)

    @classmethod
    def from_png(cls, filepath: str, palette_source: Optional[str] = None) -> 'CPSFile':
        """Create CPS from PNG file."""
        if not HAS_PIL:
            raise RuntimeError("PIL/Pillow is required for PNG conversion. Install with: pip install Pillow")

        cps = cls()

        # Load PNG
        img = Image.open(filepath)

        # Convert to palette mode if not already
        if img.mode != 'P':
            # Quantize to 256 colors
            img = img.convert('P', palette=Image.ADAPTIVE, colors=256)

        cps.width, cps.height = img.size
        cps.pixels = bytes(img.getdata())

        # Get or create palette
        if palette_source:
            # Load palette from another CPS file
            palette_cps = CPSFile.from_file(palette_source)
            cps.palette = palette_cps.palette
        else:
            # Extract palette from PNG and convert to 6-bit
            png_palette = img.getpalette()
            if png_palette:
                palette_6bit = bytearray()
                for i in range(0, 768, 3):
                    r = png_palette[i] // 4
                    g = png_palette[i + 1] // 4
                    b = png_palette[i + 2] // 4
                    palette_6bit.extend([r, g, b])
                cps.palette = bytes(palette_6bit)

        return cps

    def info(self) -> str:
        """Return information about the CPS file."""
        lines = []
        lines.append(f"Dimensions: {self.width}x{self.height}")
        lines.append(f"Pixel count: {len(self.pixels) if self.pixels else 0}")
        lines.append(f"Compression: {self.compression} ({'LCW' if self.compression == LCW else 'Unknown'})")
        lines.append(f"Has palette: {'Yes' if self.palette else 'No'}")
        if self.palette:
            lines.append(f"Palette size: {len(self.palette)} bytes ({len(self.palette) // 3} colors)")
        return '\n'.join(lines)


def main():
    parser = argparse.ArgumentParser(
        description="CPS Image Converter for Command & Conquer / Red Alert",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  Decode CPS to PNG:
    python cps_converter.py decode TITLE.CPS title.png

  Encode PNG to CPS:
    python cps_converter.py encode title.png TITLE.CPS

  Encode with palette from original:
    python cps_converter.py encode modified.png NEW.CPS --palette ORIGINAL.CPS

  Show CPS file info:
    python cps_converter.py info TITLE.CPS

Note: PNG conversion requires Pillow. Install with: pip install Pillow
"""
    )

    subparsers = parser.add_subparsers(dest='command', help='Available commands')

    # Decode command
    decode_parser = subparsers.add_parser('decode', help='Convert CPS to PNG')
    decode_parser.add_argument('input', help='Input CPS file')
    decode_parser.add_argument('output', help='Output PNG file')

    # Encode command
    encode_parser = subparsers.add_parser('encode', help='Convert PNG to CPS')
    encode_parser.add_argument('input', help='Input PNG file')
    encode_parser.add_argument('output', help='Output CPS file')
    encode_parser.add_argument('--palette', '-p', help='CPS file to copy palette from')

    # Info command
    info_parser = subparsers.add_parser('info', help='Show CPS file information')
    info_parser.add_argument('input', help='Input CPS file')

    args = parser.parse_args()

    if not args.command:
        parser.print_help()
        return 1

    try:
        if args.command == 'decode':
            print(f"Decoding: {args.input} -> {args.output}")
            cps = CPSFile.from_file(args.input)
            cps.to_png(args.output)
            print(f"Success! Created {args.output}")
            print(cps.info())

        elif args.command == 'encode':
            print(f"Encoding: {args.input} -> {args.output}")
            cps = CPSFile.from_png(args.input, args.palette)
            cps.to_file(args.output)
            print(f"Success! Created {args.output}")
            print(cps.info())

        elif args.command == 'info':
            cps = CPSFile.from_file(args.input)
            print(f"\nCPS File: {args.input}\n")
            print(cps.info())

    except FileNotFoundError as e:
        print(f"Error: File not found - {e}", file=sys.stderr)
        return 1
    except Exception as e:
        print(f"Error: {e}", file=sys.stderr)
        return 1

    return 0


if __name__ == '__main__':
    sys.exit(main())
