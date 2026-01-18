# MIX File Tweaker Tools

Tools for extracting, modifying, and repacking Command & Conquer / Red Alert game assets.

## Prerequisites

```bash
# Install Pillow for PNG image conversion
pip install Pillow
```

## Tools Overview

| Tool | Description |
|------|-------------|
| `mixfile.py` | Extract and pack MIX archive files |
| `cps_converter.py` | Convert CPS images to/from PNG |

## Quick Reference

```bash
# MIX file operations
python tools/mixfile.py list <file.MIX>                    # List contents
python tools/mixfile.py extract <file.MIX> <output_dir>    # Extract all files
python tools/mixfile.py pack <input_dir> <file.MIX>        # Create MIX from directory
python tools/mixfile.py crc <filename>                     # Calculate filename CRC

# CPS image operations
python tools/cps_converter.py info <file.CPS>              # Show image info
python tools/cps_converter.py decode <file.CPS> <out.png>  # Convert to PNG
python tools/cps_converter.py encode <in.png> <out.CPS>    # Convert to CPS
python tools/cps_converter.py encode <in.png> <out.CPS> --palette <original.CPS>
```

## Workflow: Modifying the Main Menu Background

The main menu background is stored as `TITLE.CPS` in `LOCAL.MIX`.

### Step 1: Extract the MIX file

```bash
# Create a working directory
mkdir -p mix_workspace/local

# Extract LOCAL.MIX (adjust path to your game files)
python tools/mixfile.py extract /path/to/game/LOCAL.MIX mix_workspace/local
```

### Step 2: Convert CPS to PNG

```bash
# Backup the original
cp mix_workspace/local/TITLE.CPS mix_workspace/local/TITLE.CPS.bak

# Convert to PNG for editing
python tools/cps_converter.py decode mix_workspace/local/TITLE.CPS mix_workspace/title.png
```

### Step 3: Edit the Image

Open `mix_workspace/title.png` in your image editor (GIMP, Photoshop, etc.)

**Important constraints:**
- Keep dimensions at **320x200** pixels
- Use **256 colors or fewer** (indexed/palette mode)
- Save as PNG

### Step 4: Convert Back to CPS

```bash
# Convert PNG to CPS, using the original palette for best compatibility
python tools/cps_converter.py encode mix_workspace/title.png mix_workspace/local/TITLE.CPS --palette mix_workspace/local/TITLE.CPS.bak
```

### Step 5: Repack the MIX File

```bash
# Create modified MIX file
python tools/mixfile.py pack mix_workspace/local LOCAL_MOD.MIX

# Copy to your game directory
cp LOCAL_MOD.MIX /path/to/game/LOCAL.MIX
```

## Common MIX Files and Their Contents

| MIX File | Contents |
|----------|----------|
| `LOCAL.MIX` | Title screen (TITLE.CPS), palettes, fonts, rules |
| `HIRES.MIX` | High-resolution UI elements, icons |
| `LORES.MIX` | Low-resolution UI elements |
| `CONQUER.MIX` | Core game data |
| `GENERAL.MIX` | Maps and general game files |
| `SPEECH.MIX` | Voice audio files |
| `SOUNDS.MIX` | Sound effects |

## Image Formats

### CPS (Compressed Picture)
- 320x200 (low-res) or 640x400 (high-res)
- 256-color indexed palette
- 6-bit color depth (0-63 per RGB channel)
- LCW compressed

### SHP (Shape/Sprite)
- Variable dimensions
- Multiple frames (animations)
- *Not yet supported by these tools*

### PCX
- Standard PCX format
- Used for some high-res images
- Can be edited with most image editors directly

## Troubleshooting

### Colors look wrong after conversion
Use the `--palette` flag to preserve the original game palette:
```bash
python tools/cps_converter.py encode new.png output.CPS --palette original.CPS
```

### Image dimensions changed
CPS files must be exactly 320x200 (or 640x400 for high-res). Resize your image before converting.

### Game crashes or shows black screen
- Verify the CPS file isn't corrupted: `python tools/cps_converter.py info output.CPS`
- Make sure you're using the correct palette
- Check that the image is 256 colors (indexed mode)

### MIX file not recognized
- Encrypted MIX files are not yet supported
- Ensure you're extracting from an unmodified game installation

## Technical Details

### MIX File Format
```
[Header]
  int16  count      - Number of files
  int32  size       - Total data size
[Index] × count
  int32  CRC        - Filename CRC (uppercase)
  int32  offset     - Offset in data section
  int32  size       - File size
[Data]
  Raw file data concatenated
```

### CPS File Format
```
[Header]
  uint16 file_size  - Size after this field
  uint8  method     - Compression (4 = LCW)
  uint8  pad        - Always 0
  uint32 uncomp_size- Uncompressed size
  uint16 skip       - Palette size (768)
[Palette]
  768 bytes         - 256 RGB triplets (6-bit)
[Data]
  LCW compressed image data
```

### LCW Compression
Westwood's proprietary compression using:
- Literal byte runs
- Back-references (copy from earlier in output)
- RLE (run-length encoding for repeated bytes)

## Directory Structure

```
RoninRA/
├── tools/
│   ├── mixfile.py           # MIX archive tool
│   ├── cps_converter.py     # CPS image converter
│   └── MIX-TWEAKER-README.md
└── mix_workspace/           # Working directory (git-ignored)
    └── local/               # Extracted LOCAL.MIX contents
        ├── manifest.json    # File CRC mappings
        ├── TITLE.CPS        # Main menu background
        └── ...
```
