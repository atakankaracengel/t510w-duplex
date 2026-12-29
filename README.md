# T510W Duplex

A small native Rust GUI for reliable manual duplex printing on the **Brother DCP-T510W**
and other printers without automatic two-sided support.

The app prepares the two printer passes, shows a real PDF preview, tells you exactly how
to reload the paper, and submits each side through the platform's native print system.

## Features

- **Manual duplex made explicit:** first pass prints even output positions in reverse;
  second pass prints odd output positions normally.
- **Real PDF preview:** pages are rendered locally with `hayro`; thumbnails show the
  actual first-pass and second-pass print order.
- **Cross-platform printing:** CUPS/`lp` on macOS and Linux; the Windows backend uses
  `winprint`, `Windows.Data.Pdf` and the native XPS print pipeline.
- **Drag and drop:** drop a PDF anywhere in the window, choose a file from the dialog,
  or pass a PDF path as the first command-line argument.
- **Page selection:** print all pages or a custom selection such as `1-8,12,15-18`.
- **Reload guidance:** blank side down, top page first; separate notes for portrait,
  landscape, long-edge and short-edge binding.
- **Print controls:** page ranges, copies, paper size, print quality, monochrome and
  short-edge rotation. On Unix, fit-to-page and extra `lp -o` options are also sent
  through CUPS.
- **Safe dry run:** dry-run mode is enabled by default and logs the generated print
  command or Windows job preview without sending a job to the printer.
- **Responsive single-window UI:** wide windows use a preview/settings split view;
  narrow windows collapse into a single column.

## Download

Prebuilt release assets are attached to each GitHub release:

- `t510w-duplex-windows-x86_64.exe`
- `t510w-duplex-macos-universal.dmg` — universal Apple Silicon/Intel app bundle
- `t510w-duplex-linux-x86_64.tar.gz`
- platform-specific `SHA256SUMS-*.txt` files

The macOS app is unsigned. After opening the DMG, drag `T510W Duplex.app` to
`Applications`; on first launch use right-click → **Open** if Gatekeeper blocks an
unidentified developer.

## Requirements

### Windows

- Windows 10 or newer
- The printer installed as a normal Windows printer
- No CUPS installation is required

Windows copies, paper size, print quality, grayscale and second-side rotation are sent
through a native PrintTicket when the selected driver exposes matching capabilities.
Paper source and other driver-specific preferences use the printer's configured defaults.

### macOS and Linux

- CUPS
- `lp` and `lpstat` available on `PATH`
- The printer registered as a CUPS queue, for example `Brother_DCP_T510W`

### Building from source

- Rust 1.97 or newer

## Build

```bash
cargo build --release
```

The binary is written to:

```text
target/release/t510w-duplex
```

Run it directly:

```bash
./target/release/t510w-duplex
```

Or open a PDF immediately:

```bash
./target/release/t510w-duplex /path/to/document.pdf
```

For development:

```bash
cargo run -- /path/to/document.pdf
```

## Printing workflow

1. Drop a PDF into the window or use **Choose file**.
2. Select the system printer.
3. Optionally set a page range and long/short-edge binding.
4. Leave **Dry run** enabled first if you want to inspect the generated print request.
5. Disable **Dry run**, then press **Start manual duplex**.
6. After the first pass finishes, reload the paper:
   - blank side facing down
   - top page first
7. Press **Paper ready, print the second side**.

For a 10-page selection, the app sends:

```text
Pass 1: pages 10,8,6,4,2
Pass 2: pages 1,3,5,7,9
```

Page parity is based on the selected output sequence, not necessarily the original PDF
page number. For example, selecting `3-8` makes `4,6,8` the first-pass pages and `3,5,7`
the second-pass pages.

## Platform printing details

### Unix/CUPS

The app builds commands equivalent to:

```bash
lp -d Brother_DCP_T510W \
   -n 1 \
   -t "T510W manual duplex - even side" \
   -o page-ranges=2,4,6,8,10 \
   -o outputorder=reverse \
   -o fit-to-page \
   document.pdf
```

Optional settings add values such as:

- `media=A4`, `media=Letter`, `media=iso_b5_176x250mm`
- `print-quality=3|4|5`
- `print-color-mode=monochrome`
- `orientation-requested=5|6` for rotated second-side output
- additional one-option-per-line `lp -o` arguments from **Advanced options**

### Windows

Windows has no `page-ranges`/`outputorder` print option equivalent in the native XPS
pipeline. The app therefore builds a separate in-memory PDF for each pass, already in
the exact page order needed, then submits it through the Windows spooler. For
short-edge binding, the second-side pages are rotated in the generated pass PDF.

## Architecture

| Module | Responsibility |
|---|---|
| `src/app.rs` | egui user interface, workflow state, reload instructions |
| `src/duplex.rs` | page-range parsing and Brother first/second-pass planning |
| `src/preview.rs` | background PDF rasterization and egui texture cache |
| `src/cups.rs` | platform printer discovery and job submission |
| `src/pdf.rs` | PDF loading, page counting and ordered pass-PDF generation |
| `src/main.rs` | native window setup and optional PDF argument |

## Tests and checks

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
```

The test suite covers page-range parsing, deduplication, output-position parity, odd
page counts, single-page jobs, compact page-range generation, ordered pass-PDF
extraction and second-side rotation.

## Troubleshooting

### The printer does not appear

On Windows, verify that the printer is visible in **Settings → Bluetooth & devices →
Printers & scanners**, then type its exact name manually if needed.

On Unix, run:

```bash
lpstat -a
```

Then type the queue name into the printer field manually. The app strips the trailing
comma that `lpstat -a` may show after the queue name.

### `lp` or `lpstat` was not found on macOS/Linux

Install or enable CUPS and make sure `/usr/bin` (or the platform equivalent) is on
`PATH`. On macOS both commands are normally provided by the system.

### The second side is upside down

Switch binding from **Long edge** to **Short edge**. Unix requests a 180° rotation
through `orientation-requested`; Windows bakes the rotation into the generated
second-pass PDF.

### The page order is wrong

Printer output stacking can differ between drivers and paper paths. Before printing a
large document, test with a four-page PDF and check whether the second pass needs a
different reload orientation.

## Limitations

- This is a manual duplex helper; it does not add hardware duplex support to the printer.
- Windows queue inspection is not currently shown; the app submits jobs and reports the
  spooler's result.
- Windows fit-to-page and extra `lp -o` options are not applicable to the native
  PrintTicket backend.
- Real output still depends on the installed printer driver and supported options.
- Very large PDFs may take a moment to render previews, but rendering runs in a
  background thread.
- An odd number of selected pages leaves the reverse side of the last sheet blank.

## License

Licensed under the [MIT License](LICENSE).
