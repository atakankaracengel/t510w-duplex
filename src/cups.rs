use std::path::Path;

#[derive(Debug, Clone)]
pub struct Printer {
    pub name: String,
    pub status_line: String,
}

#[derive(Debug, Clone)]
pub struct PrintOptions {
    pub media: Option<String>,
    pub fit_to_page: bool,
    pub monochrome: bool,
    pub quality: Option<u8>,
    pub reverse: bool,
    pub rotate_back: Option<u8>,
    pub extra_options: Vec<String>,
    pub copies: u16,
    pub dry_run: bool,
}

#[cfg(unix)]
pub fn list_printers() -> Result<Vec<Printer>, String> {
    let output = std::process::Command::new("lpstat")
        .arg("-a")
        .output()
        .map_err(|error| format!("Could not run lpstat: {error}"))?;

    if !output.status.success() {
        return Err(format!(
            "lpstat failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let printers = stdout
        .lines()
        .filter_map(|line| {
            let name = normalize_printer_name(line.split_whitespace().next()?);
            Some(Printer {
                name,
                status_line: line.to_string(),
            })
        })
        .collect::<Vec<_>>();

    Ok(printers)
}

#[cfg(windows)]
pub fn list_printers() -> Result<Vec<Printer>, String> {
    use winprint::{
        printer::PrinterDevice,
        ticket::{FeatureOptionPackWithPredefined, PredefinedDuplexType, PrintCapabilities},
    };

    let default = PrinterDevice::user_default()
        .ok()
        .flatten()
        .map(|device| device.name().to_string());
    let mut devices = PrinterDevice::all()
        .map_err(|error| format!("Could not list Windows printers: {error}"))?;
    devices.sort_by(|left, right| left.name().cmp(right.name()));

    Ok(devices
        .iter()
        .map(|device| {
            let mut status = Vec::new();
            if default.as_deref() == Some(device.name()) {
                status.push("default");
            }
            if device.is_local() {
                status.push("local");
            }
            if device.is_remote() {
                status.push("network");
            }
            let two_sided = PrintCapabilities::fetch(device)
                .map(|capabilities| {
                    capabilities.duplexes().any(|duplex| {
                        matches!(
                            duplex.as_predefined_name(),
                            Some(
                                PredefinedDuplexType::TwoSidedLongEdge
                                    | PredefinedDuplexType::TwoSidedShortEdge
                            )
                        )
                    })
                })
                .unwrap_or(false);
            if two_sided {
                status.push("duplex-capable driver");
            }
            Printer {
                name: device.name().to_string(),
                status_line: status.join(", "),
            }
        })
        .collect())
}

#[cfg(not(any(unix, windows)))]
pub fn list_printers() -> Result<Vec<Printer>, String> {
    Err("Printing is only supported on Unix and Windows".to_string())
}

pub fn normalize_printer_name(name: &str) -> String {
    name.trim().trim_end_matches(',').to_string()
}

pub fn is_probable_t510w(name: &str) -> bool {
    let normalized = name.to_ascii_lowercase().replace(['-', '_', ' '], "");
    normalized.contains("t510w") || normalized.contains("dcpt510w")
}

#[cfg(unix)]
pub fn print_pdf(
    pdf_path: &Path,
    printer_name: &str,
    pages: &[u32],
    job_title: &str,
    options: &PrintOptions,
) -> Result<String, String> {
    let page_ranges = crate::duplex::compact_ranges(pages);
    let mut command = std::process::Command::new("lp");
    command
        .arg("-d")
        .arg(printer_name)
        .arg("-n")
        .arg(options.copies.to_string())
        .arg("-t")
        .arg(job_title);

    if !page_ranges.is_empty() {
        command.arg("-o").arg(format!("page-ranges={page_ranges}"));
    }

    command.arg("-o").arg(format!(
        "outputorder={}",
        if options.reverse { "reverse" } else { "normal" }
    ));

    if let Some(media) = &options.media {
        command.arg("-o").arg(format!("media={media}"));
    }
    if options.fit_to_page {
        command.arg("-o").arg("fit-to-page");
    }
    if options.monochrome {
        command.arg("-o").arg("print-color-mode=monochrome");
    }
    if let Some(quality) = options.quality {
        command.arg("-o").arg(format!("print-quality={quality}"));
    }
    if let Some(orientation) = options.rotate_back {
        command
            .arg("-o")
            .arg(format!("orientation-requested={orientation}"));
    }
    for option in &options.extra_options {
        command.arg("-o").arg(option);
    }

    command.arg(pdf_path);

    if options.dry_run {
        return Ok(format!("DRY RUN: {command:?}"));
    }

    let output = command
        .output()
        .map_err(|error| format!("Could not run lp: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if output.status.success() {
        Ok(if stdout.is_empty() {
            "Print job submitted".to_string()
        } else {
            stdout
        })
    } else {
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

#[cfg(windows)]
pub fn print_pdf(
    pdf_path: &Path,
    printer_name: &str,
    pages: &[u32],
    job_title: &str,
    options: &PrintOptions,
) -> Result<String, String> {
    use std::{io::Write, ops::ControlFlow};
    use winprint::printer::{FilePrinter, PrintOutcome, PrinterDevice, WinPdfPrinter};

    let mut ordered_pages = pages.to_vec();
    if options.reverse {
        ordered_pages.reverse();
    }

    if options.dry_run {
        return Ok(format!(
            "DRY RUN: windows-print printer={printer_name:?} copies={} duplex=one-sided \
             grayscale={} fit={} rotate_180={} extra_options={} pages={ordered_pages:?}",
            options.copies,
            options.monochrome,
            options.fit_to_page,
            options.rotate_back.is_some(),
            options.extra_options.len()
        ));
    }

    let pass_pdf =
        crate::pdf::extract_pages(pdf_path, &ordered_pages, options.rotate_back.is_some())?;
    let mut pass_file = tempfile::Builder::new()
        .prefix("t510w-duplex-")
        .suffix(".pdf")
        .tempfile()
        .map_err(|error| format!("Could not create the pass PDF: {error}"))?;
    pass_file
        .write_all(&pass_pdf)
        .map_err(|error| format!("Could not write the pass PDF: {error}"))?;
    pass_file
        .flush()
        .map_err(|error| format!("Could not write the pass PDF: {error}"))?;
    let (file, temp_path) = pass_file.into_parts();
    drop(file);

    let device = PrinterDevice::by_os_name(printer_name)
        .map_err(|error| format!("Could not find Windows printer {printer_name:?}: {error}"))?;
    let ticket = windows_print_ticket(&device, options)?;
    let outcome = WinPdfPrinter::new(device)
        .print_with_progress(temp_path.as_ref(), ticket, &mut |_| {
            ControlFlow::Continue(())
        })
        .map_err(|error| format!("Could not submit the Windows print job: {error}"))?;

    match outcome {
        PrintOutcome::Completed => Ok(format!("Windows print job submitted: {job_title}")),
        PrintOutcome::Canceled => Err("Windows print job was canceled".to_string()),
    }
}

#[cfg(windows)]
fn windows_print_ticket(
    device: &winprint::printer::PrinterDevice,
    options: &PrintOptions,
) -> Result<winprint::ticket::PrintTicket, String> {
    use winprint::ticket::{
        Copies, FeatureOptionPackWithPredefined, PredefinedDuplexType, PredefinedPageOutputColor,
        PrintCapabilities, PrintTicketBuilder,
    };

    let mut builder = PrintTicketBuilder::new(device)
        .map_err(|error| format!("Could not open the Windows print ticket provider: {error}"))?;
    builder
        .merge(Copies(options.copies))
        .map_err(|error| format!("Could not set the copy count: {error}"))?;

    if let Ok(capabilities) = PrintCapabilities::fetch(device) {
        if let Some(one_sided) = capabilities
            .duplexes()
            .find(|duplex| duplex.as_predefined_name() == Some(PredefinedDuplexType::OneSided))
        {
            builder
                .merge(one_sided)
                .map_err(|error| format!("Could not request one-sided output: {error}"))?;
        }

        if options.monochrome
            && let Some(output_color) = capabilities.page_output_colors().find(|color| {
                matches!(
                    color.as_predefined_name(),
                    Some(
                        PredefinedPageOutputColor::Monochrome
                            | PredefinedPageOutputColor::Grayscale
                    )
                )
            })
        {
            builder
                .merge(output_color)
                .map_err(|error| format!("Could not request monochrome output: {error}"))?;
        }

        if let Some(media_name) = options.media.as_deref().and_then(windows_media_name)
            && let Some(media_size) = capabilities
                .page_media_sizes()
                .find(|media| media.as_predefined_name() == Some(media_name))
        {
            builder
                .merge(media_size)
                .map_err(|error| format!("Could not request the paper size: {error}"))?;
        }

        if let Some(quality_name) = options.quality.and_then(windows_quality_name)
            && let Some(quality) = capabilities
                .page_output_qualities()
                .find(|option| option.as_predefined_name() == Some(quality_name))
        {
            builder
                .merge(quality)
                .map_err(|error| format!("Could not request print quality: {error}"))?;
        }
    }

    builder
        .build()
        .map_err(|error| format!("Could not build the Windows print ticket: {error}"))
}

#[cfg(windows)]
fn windows_media_name(media: &str) -> Option<winprint::ticket::PredefinedMediaName> {
    use winprint::ticket::PredefinedMediaName;
    match media {
        "A4" => Some(PredefinedMediaName::ISOA4),
        "Letter" => Some(PredefinedMediaName::NorthAmericaLetter),
        "Executive" => Some(PredefinedMediaName::NorthAmericaExecutive),
        "iso_b5_176x250mm" => Some(PredefinedMediaName::JISB5),
        "jis_b6_128x182mm" => Some(PredefinedMediaName::JISB6),
        "A5" => Some(PredefinedMediaName::ISOA5),
        "195x270mm" => Some(PredefinedMediaName::PRC16K),
        _ => None,
    }
}

#[cfg(windows)]
fn windows_quality_name(quality: u8) -> Option<winprint::ticket::PredefinedPageOutputQuality> {
    use winprint::ticket::PredefinedPageOutputQuality;
    match quality {
        3 => Some(PredefinedPageOutputQuality::Draft),
        4 => Some(PredefinedPageOutputQuality::Normal),
        5 => Some(PredefinedPageOutputQuality::High),
        _ => None,
    }
}

#[cfg(not(any(unix, windows)))]
pub fn print_pdf(
    _pdf_path: &Path,
    _printer_name: &str,
    _pages: &[u32],
    _job_title: &str,
    _options: &PrintOptions,
) -> Result<String, String> {
    Err("Printing is only supported on Unix and Windows".to_string())
}

#[cfg(unix)]
pub fn queued_jobs(printer_name: &str) -> Result<String, String> {
    let output = std::process::Command::new("lpstat")
        .arg("-o")
        .arg(printer_name)
        .output()
        .map_err(|error| format!("Could not run lpstat -o: {error}"))?;

    if !output.status.success() {
        return Err(format!(
            "Could not read the queue: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(windows)]
pub fn queued_jobs(_printer_name: &str) -> Result<String, String> {
    Ok("Queue inspection is not available on Windows yet".to_string())
}

#[cfg(not(any(unix, windows)))]
pub fn queued_jobs(_printer_name: &str) -> Result<String, String> {
    Err("Queue inspection is not supported on this platform".to_string())
}
