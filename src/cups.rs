use std::path::Path;
use std::process::Command;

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

pub fn list_printers() -> Result<Vec<Printer>, String> {
    let output = Command::new("lpstat")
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

pub fn normalize_printer_name(name: &str) -> String {
    name.trim().trim_end_matches(',').to_string()
}

pub fn is_probable_t510w(name: &str) -> bool {
    let normalized = name.to_ascii_lowercase().replace(['-', '_', ' '], "");
    normalized.contains("t510w") || normalized.contains("dcpt510w")
}

pub fn print_pdf(
    pdf_path: &Path,
    printer_name: &str,
    page_ranges: &str,
    job_title: &str,
    options: &PrintOptions,
) -> Result<String, String> {
    let mut command = Command::new("lp");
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

pub fn queued_jobs(printer_name: &str) -> Result<String, String> {
    let output = Command::new("lpstat")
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
