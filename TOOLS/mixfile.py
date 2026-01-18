#!/usr/bin/env python3
"""
MIX File Tool for Command & Conquer / Red Alert

MIX files are archive containers used by Westwood Studios games.
This tool can extract files from MIX archives and create new MIX archives.

Usage:
    python mixfile.py extract <mixfile> <output_dir>
    python mixfile.py pack <input_dir> <mixfile>
    python mixfile.py list <mixfile>
    python mixfile.py crc <filename>

The extract command creates a manifest.json file that maps CRCs to filenames,
which is used when repacking to preserve the original structure.
"""

import argparse
import json
import os
import struct
import sys
from pathlib import Path
from typing import Dict, List, Optional, Tuple


def westwood_crc(data: bytes) -> int:
    """
    Calculate the Westwood CRC for a byte string.

    This is not a true CRC but a fast rolling hash used by Westwood games
    to identify files in MIX archives. The algorithm:
    - Process data in 4-byte chunks
    - For each chunk: CRC = rotate_left_1(CRC) + chunk
    - Handle remainder bytes by zero-padding to 4 bytes

    Args:
        data: The bytes to hash (typically an uppercase filename)

    Returns:
        32-bit signed integer CRC value
    """
    crc = 0

    # Process 4 bytes at a time
    i = 0
    while i + 4 <= len(data):
        # Read 4 bytes as little-endian int32
        chunk = struct.unpack('<I', data[i:i+4])[0]
        # Rotate left by 1 bit, then add
        crc = ((crc << 1) | (crc >> 31)) & 0xFFFFFFFF
        crc = (crc + chunk) & 0xFFFFFFFF
        i += 4

    # Handle remaining bytes (pad with zeros)
    if i < len(data):
        remainder = data[i:].ljust(4, b'\x00')
        chunk = struct.unpack('<I', remainder)[0]
        crc = ((crc << 1) | (crc >> 31)) & 0xFFFFFFFF
        crc = (crc + chunk) & 0xFFFFFFFF

    # Convert to signed int32
    if crc >= 0x80000000:
        crc -= 0x100000000

    return crc


def filename_to_crc(filename: str) -> int:
    """Convert a filename to its Westwood CRC (uppercase, no path)."""
    # Use only the base filename, uppercase
    basename = os.path.basename(filename).upper()
    return westwood_crc(basename.encode('ascii'))


# Known filenames from Red Alert - helps identify extracted files
# This is a subset of common files; add more as needed
KNOWN_FILENAMES = [
    # Palette files
    "TEMPERAT.PAL", "SNOW.PAL", "INTERIOR.PAL", "DESERT.PAL",
    # Theater mix files
    "TEMPERAT.MIX", "SNOW.MIX", "INTERIOR.MIX", "DESERT.MIX",
    # Common data files
    "CONQUER.MIX", "LOCAL.MIX", "HIRES.MIX", "LORES.MIX",
    "GENERAL.MIX", "MOVIES1.MIX", "MOVIES2.MIX", "SCORES.MIX",
    "SOUNDS.MIX", "RUSSIAN.MIX", "ALLIES.MIX", "SPEECH.MIX",
    "MAIN.MIX", "REDALERT.MIX", "EXPAND.MIX", "EXPAND2.MIX",
    # Mission files
    "SCG01EA.INI", "SCG02EA.INI", "SCG03EA.INI", "SCG04EA.INI",
    "SCU01EA.INI", "SCU02EA.INI", "SCU03EA.INI", "SCU04EA.INI",
    # Common graphics
    "TITLE.PCX", "LOGO.PCX", "MOUSE.SHP", "TRANS.LUT",
    # Rules and AI
    "RULES.INI", "AI.INI", "AFTRMATH.INI", "MPLAYER.INI",
    # Sound files
    "SOUNDS.INI", "THEME.INI",
    # Tutorial
    "TUTORIAL.INI",
]

# Build CRC lookup table
CRC_TO_FILENAME: Dict[int, str] = {filename_to_crc(f): f for f in KNOWN_FILENAMES}


class MixEntry:
    """Represents a single file entry in a MIX archive."""

    def __init__(self, crc: int, offset: int, size: int, filename: Optional[str] = None):
        self.crc = crc
        self.offset = offset
        self.size = size
        self.filename = filename or CRC_TO_FILENAME.get(crc)

    def __repr__(self):
        name = self.filename or f"0x{self.crc & 0xFFFFFFFF:08X}"
        return f"MixEntry({name}, offset={self.offset}, size={self.size})"


class MixFile:
    """
    Handles reading and writing Westwood MIX archive files.

    MIX File Format:
        Header:
            int16  count     - Number of files in archive
            int32  size      - Total size of all file data
        Index (repeated 'count' times):
            int32  crc       - CRC of uppercase filename
            int32  offset    - Offset from start of data section
            int32  size      - Size of file data
        Data:
            Raw file data concatenated together
    """

    HEADER_SIZE = 6  # 2 bytes count + 4 bytes size
    ENTRY_SIZE = 12  # 4 bytes CRC + 4 bytes offset + 4 bytes size

    def __init__(self):
        self.entries: List[MixEntry] = []
        self.data_start: int = 0

    @classmethod
    def from_file(cls, filepath: str) -> 'MixFile':
        """Load a MIX file from disk."""
        mix = cls()

        with open(filepath, 'rb') as f:
            # Read header
            header_data = f.read(cls.HEADER_SIZE)
            if len(header_data) < cls.HEADER_SIZE:
                raise ValueError("File too small to be a valid MIX file")

            count, total_size = struct.unpack('<hI', header_data)

            # Handle potential encrypted MIX files (first two bytes would be flags)
            # For now, we assume unencrypted MIX files
            if count < 0:
                raise ValueError("Encrypted MIX files are not yet supported")

            # Calculate where data section starts
            mix.data_start = cls.HEADER_SIZE + (count * cls.ENTRY_SIZE)

            # Read index entries
            for _ in range(count):
                entry_data = f.read(cls.ENTRY_SIZE)
                if len(entry_data) < cls.ENTRY_SIZE:
                    raise ValueError("Unexpected end of file while reading index")

                crc, offset, size = struct.unpack('<iII', entry_data)
                mix.entries.append(MixEntry(crc, offset, size))

        return mix

    def extract(self, mixpath: str, outdir: str) -> Dict[str, any]:
        """
        Extract all files from the MIX archive.

        Args:
            mixpath: Path to the MIX file
            outdir: Directory to extract files to

        Returns:
            Manifest dictionary mapping output filenames to their CRCs
        """
        os.makedirs(outdir, exist_ok=True)
        manifest = {
            "source": os.path.basename(mixpath),
            "files": {}
        }

        with open(mixpath, 'rb') as f:
            for entry in self.entries:
                # Determine output filename
                if entry.filename:
                    out_filename = entry.filename
                else:
                    # Use CRC as filename for unknown files
                    out_filename = f"0x{entry.crc & 0xFFFFFFFF:08X}.dat"

                out_path = os.path.join(outdir, out_filename)

                # Read and write file data
                f.seek(self.data_start + entry.offset)
                data = f.read(entry.size)

                with open(out_path, 'wb') as out_f:
                    out_f.write(data)

                # Record in manifest
                manifest["files"][out_filename] = {
                    "crc": entry.crc,
                    "size": entry.size,
                    "offset": entry.offset
                }

                print(f"  Extracted: {out_filename} ({entry.size} bytes)")

        # Write manifest
        manifest_path = os.path.join(outdir, "manifest.json")
        with open(manifest_path, 'w') as f:
            json.dump(manifest, f, indent=2)

        print(f"\nManifest written to: {manifest_path}")
        return manifest

    @classmethod
    def pack(cls, indir: str, outpath: str, use_manifest: bool = True) -> 'MixFile':
        """
        Create a new MIX file from a directory of files.

        Args:
            indir: Directory containing files to pack
            outpath: Path for the output MIX file
            use_manifest: If True, use manifest.json for CRC values if present

        Returns:
            The created MixFile object
        """
        mix = cls()

        # Check for manifest
        manifest_path = os.path.join(indir, "manifest.json")
        manifest = {}
        if use_manifest and os.path.exists(manifest_path):
            with open(manifest_path, 'r') as f:
                manifest_data = json.load(f)
                manifest = manifest_data.get("files", {})
            print(f"Using manifest from: {manifest_path}")

        # Gather files to pack (exclude manifest.json)
        files_to_pack = []
        for filename in sorted(os.listdir(indir)):
            if filename == "manifest.json":
                continue
            filepath = os.path.join(indir, filename)
            if os.path.isfile(filepath):
                files_to_pack.append((filename, filepath))

        if not files_to_pack:
            raise ValueError(f"No files found in {indir}")

        # Build entries with CRCs and sizes
        entries_data = []  # (crc, size, filepath, filename)
        for filename, filepath in files_to_pack:
            size = os.path.getsize(filepath)

            # Get CRC from manifest or calculate from filename
            if filename in manifest:
                crc = manifest[filename]["crc"]
            elif filename.startswith("0x") and filename.endswith(".dat"):
                # Parse CRC from filename like "0x12345678.dat"
                crc_hex = filename[2:-4]
                crc = int(crc_hex, 16)
                if crc >= 0x80000000:
                    crc -= 0x100000000
            else:
                crc = filename_to_crc(filename)

            entries_data.append((crc, size, filepath, filename))
            print(f"  Adding: {filename} (CRC: 0x{crc & 0xFFFFFFFF:08X}, {size} bytes)")

        # Sort by CRC for binary search compatibility
        entries_data.sort(key=lambda x: x[0])

        # Calculate offsets
        offset = 0
        for crc, size, filepath, filename in entries_data:
            mix.entries.append(MixEntry(crc, offset, size, filename))
            offset += size

        total_size = offset
        count = len(mix.entries)

        # Write MIX file
        with open(outpath, 'wb') as f:
            # Write header
            f.write(struct.pack('<hI', count, total_size))

            # Write index entries (sorted by CRC)
            for entry in mix.entries:
                f.write(struct.pack('<iII', entry.crc, entry.offset, entry.size))

            # Write file data (in CRC-sorted order for simplicity)
            # Note: Original tool wrote in input order, but data order doesn't matter
            # since offsets are absolute
            for entry in mix.entries:
                # Find the file data
                for crc, size, filepath, filename in entries_data:
                    if crc == entry.crc:
                        with open(filepath, 'rb') as data_f:
                            f.write(data_f.read())
                        break

        print(f"\nCreated MIX file: {outpath}")
        print(f"  Files: {count}")
        print(f"  Total size: {total_size + cls.HEADER_SIZE + count * cls.ENTRY_SIZE} bytes")

        return mix

    def list_files(self) -> None:
        """Print a listing of all files in the archive."""
        print(f"{'Filename':<30} {'CRC':>12} {'Offset':>10} {'Size':>10}")
        print("-" * 65)

        for entry in self.entries:
            name = entry.filename or f"0x{entry.crc & 0xFFFFFFFF:08X}.dat"
            crc_str = f"0x{entry.crc & 0xFFFFFFFF:08X}"
            print(f"{name:<30} {crc_str:>12} {entry.offset:>10} {entry.size:>10}")

        print("-" * 65)
        print(f"Total files: {len(self.entries)}")


def main():
    parser = argparse.ArgumentParser(
        description="MIX File Tool for Command & Conquer / Red Alert",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""
Examples:
  Extract a MIX file:
    python mixfile.py extract CONQUER.MIX ./extracted_conquer

  Repack after modifications:
    python mixfile.py pack ./extracted_conquer CONQUER_MOD.MIX

  List contents:
    python mixfile.py list CONQUER.MIX

  Calculate CRC for a filename:
    python mixfile.py crc RULES.INI
"""
    )

    subparsers = parser.add_subparsers(dest='command', help='Available commands')

    # Extract command
    extract_parser = subparsers.add_parser('extract', help='Extract files from a MIX archive')
    extract_parser.add_argument('mixfile', help='Path to the MIX file')
    extract_parser.add_argument('outdir', help='Output directory for extracted files')

    # Pack command
    pack_parser = subparsers.add_parser('pack', help='Create a MIX archive from files')
    pack_parser.add_argument('indir', help='Directory containing files to pack')
    pack_parser.add_argument('mixfile', help='Output MIX file path')
    pack_parser.add_argument('--no-manifest', action='store_true',
                            help='Ignore manifest.json and calculate CRCs from filenames')

    # List command
    list_parser = subparsers.add_parser('list', help='List contents of a MIX archive')
    list_parser.add_argument('mixfile', help='Path to the MIX file')

    # CRC command
    crc_parser = subparsers.add_parser('crc', help='Calculate CRC for a filename')
    crc_parser.add_argument('filename', help='Filename to calculate CRC for')

    args = parser.parse_args()

    if not args.command:
        parser.print_help()
        return 1

    try:
        if args.command == 'extract':
            print(f"Extracting: {args.mixfile}")
            mix = MixFile.from_file(args.mixfile)
            mix.extract(args.mixfile, args.outdir)

        elif args.command == 'pack':
            print(f"Packing: {args.indir} -> {args.mixfile}")
            MixFile.pack(args.indir, args.mixfile, use_manifest=not args.no_manifest)

        elif args.command == 'list':
            mix = MixFile.from_file(args.mixfile)
            print(f"\nContents of: {args.mixfile}\n")
            mix.list_files()

        elif args.command == 'crc':
            crc = filename_to_crc(args.filename)
            print(f"Filename: {args.filename.upper()}")
            print(f"CRC: 0x{crc & 0xFFFFFFFF:08X} ({crc})")

    except Exception as e:
        print(f"Error: {e}", file=sys.stderr)
        return 1

    return 0


if __name__ == '__main__':
    sys.exit(main())
