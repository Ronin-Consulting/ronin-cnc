#!/usr/bin/env python3
"""
Command & Conquer Image Converter

Converts between game image formats (CPS, PCX) and standard formats (PNG).
Supports bi-directional conversion for modding Red Alert.

Usage:
    python cc_image_converter.py convert <input> <output>
    python cc_image_converter.py info <input>
    python cc_image_converter.py batch <input_dir> <output_dir> --to <format>

Supported conversions:
    CPS -> PNG, PNG -> CPS
    PCX -> PNG, PNG -> PCX
    CPS <-> PCX (via intermediate conversion)

CPS Format (Westwood proprietary):
    - 320x200 or 640x400 images with embedded 6-bit palette
    - LCW compressed pixel data

PCX Format (ZSoft):
    - Various dimensions, 8-bit indexed color
    - RLE compressed
"""

import argparse
import struct
import sys
import os
from pathlib import Path
from typing import Tuple, Optional, List

try:
    from PIL import Image
    HAS_PIL = True
except ImportError:
    HAS_PIL = False


def get_pixel_data(img: 'Image.Image') -> bytes:
    """Get pixel data from PIL Image, compatible with old and new Pillow."""
    # Pillow 12+ deprecates getdata() in favor of get_flattened_data()
    if hasattr(img, 'get_flattened_data'):
        return bytes(img.get_flattened_data())
    else:
        return get_pixel_data(img)


# =============================================================================
# LCW Compression (Westwood proprietary)
# =============================================================================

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
                break
            else:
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
    """Compress data using LCW compression."""
    dest = bytearray()
    src_len = len(source)
    pos = 0

    while pos < src_len:
        # Look for a run of identical bytes (RLE)
        run_len = 1
        while pos + run_len < src_len and source[pos + run_len] == source[pos] and run_len < 65535:
            run_len += 1

        if run_len >= 4:
            dest.append(0xFE)
            dest.append(run_len & 0xFF)
            dest.append((run_len >> 8) & 0xFF)
            dest.append(source[pos])
            pos += run_len
            continue

        # Look for a back-reference match
        best_match_len = 0
        best_match_offset = 0
        search_start = max(0, pos - 4095)

        for search_pos in range(search_start, pos):
            match_len = 0
            while (pos + match_len < src_len and
                   match_len < 65535 and
                   source[search_pos + match_len] == source[pos + match_len]):
                match_len += 1
                if search_pos + match_len >= pos:
                    break

            if match_len > best_match_len:
                best_match_len = match_len
                best_match_offset = pos - search_pos

        if best_match_len >= 3:
            if best_match_len <= 10 and best_match_offset <= 4095:
                count_bits = (best_match_len - 3) & 0x07
                offset_high = (best_match_offset >> 8) & 0x0F
                offset_low = best_match_offset & 0xFF
                dest.append((count_bits << 4) | offset_high)
                dest.append(offset_low)
            elif best_match_len <= 64:
                abs_offset = pos - best_match_offset
                dest.append(0xC0 | ((best_match_len - 3) & 0x3F))
                dest.append(abs_offset & 0xFF)
                dest.append((abs_offset >> 8) & 0xFF)
            else:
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
            if pos + 3 < src_len:
                if source[pos] == source[pos + 1] == source[pos + 2] == source[pos + 3]:
                    break
            literal_count += 1
            pos += 1

        if literal_count > 0:
            dest.append(0x80 | literal_count)
            dest.extend(source[literal_start:literal_start + literal_count])

    dest.append(0x80)
    return bytes(dest)


# =============================================================================
# Image Format Classes
# =============================================================================

class ImageData:
    """Common image data container."""

    def __init__(self):
        self.width: int = 0
        self.height: int = 0
        self.pixels: Optional[bytes] = None
        self.palette: Optional[bytes] = None  # 768 bytes (256 * RGB)
        self.palette_bits: int = 8  # 6 for CPS, 8 for PCX/PNG

    def to_pil_image(self) -> 'Image.Image':
        """Convert to PIL Image."""
        if not HAS_PIL:
            raise RuntimeError("PIL/Pillow required. Install with: pip install Pillow")

        img = Image.new('P', (self.width, self.height))
        img.putdata(list(self.pixels))

        if self.palette:
            if self.palette_bits == 6:
                # Convert 6-bit to 8-bit palette
                palette_8bit = []
                for i in range(0, min(768, len(self.palette)), 3):
                    r = (self.palette[i] & 0x3F) * 4
                    g = (self.palette[i + 1] & 0x3F) * 4
                    b = (self.palette[i + 2] & 0x3F) * 4
                    palette_8bit.extend([r, g, b])
                while len(palette_8bit) < 768:
                    palette_8bit.extend([0, 0, 0])
                img.putpalette(palette_8bit)
            else:
                # 8-bit palette, use directly
                pal = list(self.palette[:768])
                while len(pal) < 768:
                    pal.extend([0, 0, 0])
                img.putpalette(pal)

        return img

    @classmethod
    def from_pil_image(cls, img: 'Image.Image', palette_bits: int = 8) -> 'ImageData':
        """Create from PIL Image."""
        data = cls()

        # Convert to palette mode if needed
        if img.mode != 'P':
            img = img.convert('P', palette=Image.ADAPTIVE, colors=256)

        data.width, data.height = img.size
        data.pixels = get_pixel_data(img)
        data.palette_bits = palette_bits

        png_palette = img.getpalette()
        if png_palette:
            if palette_bits == 6:
                # Convert 8-bit to 6-bit palette
                palette_6bit = bytearray()
                for i in range(0, 768, 3):
                    r = png_palette[i] // 4
                    g = png_palette[i + 1] // 4
                    b = png_palette[i + 2] // 4
                    palette_6bit.extend([r, g, b])
                data.palette = bytes(palette_6bit)
            else:
                data.palette = bytes(png_palette[:768])

        return data


class CPSFile:
    """
    CPS file format handler.

    Format:
        uint16: file_size (total size minus 2)
        uint8:  compression (4 = LCW)
        uint8:  pad (0)
        uint32: uncompressed_size
        uint16: palette_size (768 for palette, 0 for none)
        [palette_size bytes]: 6-bit RGB palette
        [rest]: LCW compressed pixel data
    """

    LCW = 4

    @staticmethod
    def load(filepath: str) -> ImageData:
        """Load CPS file and return ImageData."""
        with open(filepath, 'rb') as f:
            data = f.read()

        file_size = struct.unpack('<H', data[0:2])[0]
        method = data[2]
        uncomp_size = struct.unpack('<I', data[4:8])[0]
        skip = struct.unpack('<H', data[8:10])[0]

        img = ImageData()
        img.palette_bits = 6

        # Determine dimensions
        if uncomp_size == 64000:
            img.width, img.height = 320, 200
        elif uncomp_size == 256000:
            img.width, img.height = 640, 400
        else:
            img.width = 320
            img.height = uncomp_size // 320

        offset = 10
        if skip > 0:
            img.palette = data[offset:offset + skip]
            offset += skip

        compressed_data = data[offset:]

        if method == CPSFile.LCW:
            img.pixels = lcw_decompress(compressed_data, uncomp_size)
        else:
            img.pixels = compressed_data[:uncomp_size]

        return img

    @staticmethod
    def save(filepath: str, img: ImageData):
        """Save ImageData to CPS file."""
        # Ensure 6-bit palette
        if img.palette_bits != 6 and img.palette:
            palette_6bit = bytearray()
            for i in range(0, min(768, len(img.palette)), 3):
                r = img.palette[i] // 4
                g = img.palette[i + 1] // 4
                b = img.palette[i + 2] // 4
                palette_6bit.extend([r, g, b])
            palette = bytes(palette_6bit)
        else:
            palette = img.palette

        compressed = lcw_compress(img.pixels)
        uncomp_size = len(img.pixels)
        skip = len(palette) if palette else 0
        file_size = 8 + skip + len(compressed)

        with open(filepath, 'wb') as f:
            f.write(struct.pack('<H', file_size))
            f.write(struct.pack('B', CPSFile.LCW))
            f.write(struct.pack('B', 0))
            f.write(struct.pack('<I', uncomp_size))
            f.write(struct.pack('<H', skip))
            if palette:
                f.write(palette)
            f.write(compressed)

    @staticmethod
    def info(filepath: str) -> dict:
        """Get CPS file information."""
        with open(filepath, 'rb') as f:
            data = f.read(10)

        file_size = struct.unpack('<H', data[0:2])[0]
        method = data[2]
        uncomp_size = struct.unpack('<I', data[4:8])[0]
        skip = struct.unpack('<H', data[8:10])[0]

        if uncomp_size == 64000:
            width, height = 320, 200
        elif uncomp_size == 256000:
            width, height = 640, 400
        else:
            width, height = 320, uncomp_size // 320

        return {
            'format': 'CPS',
            'width': width,
            'height': height,
            'compression': 'LCW' if method == 4 else f'Unknown ({method})',
            'has_palette': skip > 0,
            'palette_colors': skip // 3 if skip > 0 else 0,
            'file_size': file_size + 2,
            'uncompressed_size': uncomp_size,
        }


class PCXFile:
    """
    PCX file format handler.
    Uses PIL for actual reading/writing since PCX is well-supported.
    """

    @staticmethod
    def load(filepath: str) -> ImageData:
        """Load PCX file and return ImageData."""
        if not HAS_PIL:
            raise RuntimeError("PIL/Pillow required. Install with: pip install Pillow")

        pil_img = Image.open(filepath)

        # Convert to palette mode if needed
        if pil_img.mode != 'P':
            pil_img = pil_img.convert('P', palette=Image.ADAPTIVE, colors=256)

        img = ImageData()
        img.width, img.height = pil_img.size
        img.pixels = get_pixel_data(pil_img)
        img.palette_bits = 8

        pal = pil_img.getpalette()
        if pal:
            img.palette = bytes(pal[:768])

        return img

    @staticmethod
    def save(filepath: str, img: ImageData):
        """Save ImageData to PCX file."""
        if not HAS_PIL:
            raise RuntimeError("PIL/Pillow required. Install with: pip install Pillow")

        pil_img = img.to_pil_image()
        pil_img.save(filepath, format='PCX')

    @staticmethod
    def info(filepath: str) -> dict:
        """Get PCX file information."""
        if not HAS_PIL:
            raise RuntimeError("PIL/Pillow required. Install with: pip install Pillow")

        pil_img = Image.open(filepath)

        return {
            'format': 'PCX',
            'width': pil_img.size[0],
            'height': pil_img.size[1],
            'mode': pil_img.mode,
            'has_palette': pil_img.mode == 'P',
            'palette_colors': 256 if pil_img.mode == 'P' else 0,
            'file_size': os.path.getsize(filepath),
        }


class PNGFile:
    """PNG file format handler using PIL."""

    @staticmethod
    def load(filepath: str) -> ImageData:
        """Load PNG file and return ImageData."""
        if not HAS_PIL:
            raise RuntimeError("PIL/Pillow required. Install with: pip install Pillow")

        pil_img = Image.open(filepath)

        if pil_img.mode != 'P':
            pil_img = pil_img.convert('P', palette=Image.ADAPTIVE, colors=256)

        img = ImageData()
        img.width, img.height = pil_img.size
        img.pixels = get_pixel_data(pil_img)
        img.palette_bits = 8

        pal = pil_img.getpalette()
        if pal:
            img.palette = bytes(pal[:768])

        return img

    @staticmethod
    def save(filepath: str, img: ImageData):
        """Save ImageData to PNG file."""
        if not HAS_PIL:
            raise RuntimeError("PIL/Pillow required. Install with: pip install Pillow")

        pil_img = img.to_pil_image()
        pil_img.save(filepath, format='PNG')

    @staticmethod
    def info(filepath: str) -> dict:
        """Get PNG file information."""
        if not HAS_PIL:
            raise RuntimeError("PIL/Pillow required. Install with: pip install Pillow")

        pil_img = Image.open(filepath)

        return {
            'format': 'PNG',
            'width': pil_img.size[0],
            'height': pil_img.size[1],
            'mode': pil_img.mode,
            'has_palette': pil_img.mode == 'P',
            'file_size': os.path.getsize(filepath),
        }


# =============================================================================
# Format Detection and Conversion
# =============================================================================

def get_format(filepath: str) -> str:
    """Detect file format from extension."""
    ext = Path(filepath).suffix.upper()
    format_map = {
        '.CPS': 'CPS',
        '.PCX': 'PCX',
        '.PNG': 'PNG',
    }
    return format_map.get(ext, 'UNKNOWN')


def get_handler(format: str):
    """Get the appropriate handler class for a format."""
    handlers = {
        'CPS': CPSFile,
        'PCX': PCXFile,
        'PNG': PNGFile,
    }
    return handlers.get(format)


def convert(input_path: str, output_path: str, palette_source: Optional[str] = None):
    """
    Convert between image formats.

    Args:
        input_path: Source file path
        output_path: Destination file path
        palette_source: Optional file to copy palette from (for CPS output)
    """
    in_format = get_format(input_path)
    out_format = get_format(output_path)

    if in_format == 'UNKNOWN':
        raise ValueError(f"Unknown input format: {input_path}")
    if out_format == 'UNKNOWN':
        raise ValueError(f"Unknown output format: {output_path}")

    in_handler = get_handler(in_format)
    out_handler = get_handler(out_format)

    # Load image
    img = in_handler.load(input_path)

    # Apply palette from source if specified
    if palette_source and out_format == 'CPS':
        pal_format = get_format(palette_source)
        pal_handler = get_handler(pal_format)
        pal_img = pal_handler.load(palette_source)
        img.palette = pal_img.palette
        img.palette_bits = pal_img.palette_bits

    # Save in output format
    out_handler.save(output_path, img)

    return {
        'input': input_path,
        'output': output_path,
        'in_format': in_format,
        'out_format': out_format,
        'width': img.width,
        'height': img.height,
    }


def get_info(filepath: str) -> dict:
    """Get information about an image file."""
    format = get_format(filepath)
    if format == 'UNKNOWN':
        raise ValueError(f"Unknown format: {filepath}")

    handler = get_handler(format)
    return handler.info(filepath)


def batch_convert(input_dir: str, output_dir: str, to_format: str,
                  from_formats: Optional[List[str]] = None):
    """
    Batch convert all supported images in a directory.

    Args:
        input_dir: Source directory
        output_dir: Destination directory
        to_format: Target format (PNG, CPS, PCX)
        from_formats: List of source formats to convert (default: all)
    """
    if from_formats is None:
        from_formats = ['CPS', 'PCX', 'PNG']

    to_format = to_format.upper()
    ext_map = {'PNG': '.png', 'CPS': '.CPS', 'PCX': '.PCX'}

    if to_format not in ext_map:
        raise ValueError(f"Unknown target format: {to_format}")

    os.makedirs(output_dir, exist_ok=True)

    results = []
    for root, dirs, files in os.walk(input_dir):
        for filename in files:
            in_path = os.path.join(root, filename)
            in_format = get_format(in_path)

            if in_format not in from_formats or in_format == to_format:
                continue

            # Create output path
            rel_path = os.path.relpath(root, input_dir)
            out_subdir = os.path.join(output_dir, rel_path) if rel_path != '.' else output_dir
            os.makedirs(out_subdir, exist_ok=True)

            base_name = Path(filename).stem
            out_path = os.path.join(out_subdir, base_name + ext_map[to_format])

            try:
                result = convert(in_path, out_path)
                result['status'] = 'OK'
                results.append(result)
            except Exception as e:
                results.append({
                    'input': in_path,
                    'output': out_path,
                    'status': 'ERROR',
                    'error': str(e),
                })

    return results


# =============================================================================
# CLI Interface
# =============================================================================

def main():
    parser = argparse.ArgumentParser(
        description="Command & Conquer Image Converter - CPS/PCX/PNG",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  Convert CPS to PNG:
    python cc_image_converter.py convert TITLE.CPS title.png

  Convert PNG to CPS:
    python cc_image_converter.py convert title.png TITLE.CPS

  Convert PNG to CPS with palette from original:
    python cc_image_converter.py convert modified.png NEW.CPS --palette ORIGINAL.CPS

  Convert PCX to PNG:
    python cc_image_converter.py convert AFTR_HI.PCX aftr_hi.png

  Convert PNG to PCX:
    python cc_image_converter.py convert image.png IMAGE.PCX

  Show file info:
    python cc_image_converter.py info TITLE.CPS

  Batch convert all CPS/PCX to PNG:
    python cc_image_converter.py batch ./extracted ./converted --to png

  Batch convert all PNG back to CPS:
    python cc_image_converter.py batch ./modified ./output --to cps --from png

Supported formats: CPS, PCX, PNG
Note: Requires Pillow for PNG/PCX support. Install with: pip install Pillow
"""
    )

    subparsers = parser.add_subparsers(dest='command', help='Commands')

    # Convert command
    convert_parser = subparsers.add_parser('convert', help='Convert a single image')
    convert_parser.add_argument('input', help='Input file')
    convert_parser.add_argument('output', help='Output file')
    convert_parser.add_argument('--palette', '-p', help='File to copy palette from (for CPS output)')

    # Info command
    info_parser = subparsers.add_parser('info', help='Show image file information')
    info_parser.add_argument('input', help='Input file')

    # Batch command
    batch_parser = subparsers.add_parser('batch', help='Batch convert images')
    batch_parser.add_argument('input_dir', help='Input directory')
    batch_parser.add_argument('output_dir', help='Output directory')
    batch_parser.add_argument('--to', required=True, choices=['png', 'cps', 'pcx'],
                              help='Target format')
    batch_parser.add_argument('--from', dest='from_formats', nargs='+',
                              choices=['png', 'cps', 'pcx'],
                              help='Source formats to convert (default: all)')

    args = parser.parse_args()

    if not args.command:
        parser.print_help()
        return 1

    try:
        if args.command == 'convert':
            print(f"Converting: {args.input} -> {args.output}")
            result = convert(args.input, args.output, args.palette)
            print(f"  Format: {result['in_format']} -> {result['out_format']}")
            print(f"  Size: {result['width']}x{result['height']}")
            print("Done!")

        elif args.command == 'info':
            info = get_info(args.input)
            print(f"\nFile: {args.input}\n")
            for key, value in info.items():
                print(f"  {key}: {value}")

        elif args.command == 'batch':
            from_formats = [f.upper() for f in args.from_formats] if args.from_formats else None
            results = batch_convert(args.input_dir, args.output_dir,
                                    args.to.upper(), from_formats)

            ok_count = sum(1 for r in results if r['status'] == 'OK')
            err_count = sum(1 for r in results if r['status'] == 'ERROR')

            print(f"\nBatch conversion complete:")
            print(f"  Converted: {ok_count}")
            print(f"  Errors: {err_count}")

            if err_count > 0:
                print("\nErrors:")
                for r in results:
                    if r['status'] == 'ERROR':
                        print(f"  {r['input']}: {r['error']}")

    except FileNotFoundError as e:
        print(f"Error: File not found - {e}", file=sys.stderr)
        return 1
    except Exception as e:
        print(f"Error: {e}", file=sys.stderr)
        return 1

    return 0


if __name__ == '__main__':
    sys.exit(main())
