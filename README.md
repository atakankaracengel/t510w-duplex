# T510W Duplex

A small native Rust GUI for reliable manual duplex printing on the **Brother DCP-T510W**
and other CUPS printers that do not expose automatic two-sided printing.

The app prepares the two printer passes, shows a real PDF preview, tells you exactly how
to reload the paper, and submits the pages through `lp` in the order used by Brother's
manual duplex workflow.

## Features

- **Manual duplex made explicit:** first pass prints even output positions in reverse;
  second pass prints odd output positions normally.
- **Real PDF preview:** pages are rendered locally with `hayro`; thumbnails show the
  actual first-pass and second-pass print order.
- **Drag and drop:** drop a PDF anywhere in the window, choose a file from the dialog,
  or pass a PDF path as the first command-line argument.
- **CUPS integration:** lists printers with `lpstat`, submits jobs with `lp`, and can
  inspect the selected queue before the second pass.
- **Page selection:** print all pages or a custom selection such as `1-8,12,15-18`.
- **Reload guidance:** blank side down, top page first; separate notes for portrait,
  landscape, long-edge and short-edge binding.
- **Print controls:** page ranges, paper size, quality, copies, fit-to-page, monochrome,
  short-edge rotation and extra `lp -o` options.
- **Safe dry run:** dry-run mode is enabled by default and logs the exact command without
  sending a job to the printer.
- **Responsive single-window UI:** wide windows use a preview/settings split view; narrow
  windows collapse into a single column.

## Requirements

- macOS or Linux with **CUPS**
- `lp` and `lpstat` available on `PATH`
- The printer registered as a CUPS queue, for example `Brother_DCP_T510W`
- Rust 1.88 or newer when building from source

The current release flow has been developed and tested on macOS.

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
2. Select the CUPS printer queue.
3. Optionally set a page range and long/short-edge binding.
4. Leave **Dry run** enabled first if you want to inspect the generated `lp` command.
5. Disable **Dry run**, then press **Start manual duplex**.
6. After the first pass finishes, reload the paper:
   - blank side facing down
   - top page first
7. Press **Paper ready, print the second side**.

For a 10-page selection, the app sends:

```text
Pass 1: pages 10,8,6,4,2 with outputorder=reverse
Pass 2: pages 1,3,5,7,9 with outputorder=normal
```

Page parity is based on the selected output sequence, not necessarily the original PDF
page number. For example, selecting `3-8` makes `4,6,8` the first-pass pages and `3,5,7`
the second-pass pages.

## CUPS options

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

## Architecture

| Module | Responsibility |
|---|---|
| `src/app.rs` | egui user interface, workflow state, reload instructions |
| `src/duplex.rs` | page-range parsing and Brother first/second-pass planning |
| `src/preview.rs` | background PDF rasterization and egui texture cache |
| `src/cups.rs` | printer discovery, `lp` command construction and queue inspection |
| `src/pdf.rs` | PDF loading and page counting |
| `src/main.rs` | native window setup and optional PDF argument |

## Tests and checks

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
cargo build --release --locked
```

The test suite covers page-range parsing, deduplication, output-position parity, odd
page counts, single-page jobs and compact page-range generation.

## Troubleshooting

### `lp` or `lpstat` was not found

Install or enable CUPS and make sure `/usr/bin` (or the platform equivalent) is on
`PATH`. On macOS both commands are normally provided by the system.

### The printer does not appear

Run:

```bash
lpstat -a
```

Then type the queue name into the printer field manually. The app strips the trailing
comma that `lpstat -a` may show after the queue name.

### The second side is upside down

Switch binding from **Long edge** to **Short edge**. The app requests a 180° rotation
for the second side with `orientation-requested`, but support still depends on the
selected CUPS driver/filter.

### The page order is wrong

Printer output stacking can differ between drivers and paper paths. Before printing a
large document, test with a four-page PDF and check whether the second pass needs a
reverse-order option or a different reload orientation.

## Limitations

- This is a manual duplex helper; it does not add hardware duplex support to the printer.
- Real output depends on the installed CUPS printer driver and its supported options.
- Very large PDFs may take a moment to render previews, but rendering runs in a
  background thread.
- An odd number of selected pages leaves the reverse side of the last sheet blank.

## License

Licensed under the [MIT License](LICENSE).
