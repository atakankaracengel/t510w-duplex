use crate::cups;
use crate::duplex::{self, DuplexPlan};
use crate::pdf;
use crate::preview::{PdfPreview, PreviewSize};
use eframe::egui;
use std::path::PathBuf;
use std::time::Duration;

const BG: egui::Color32 = egui::Color32::from_rgb(10, 15, 22);
const CARD: egui::Color32 = egui::Color32::from_rgb(18, 25, 36);
const CARD_ALT: egui::Color32 = egui::Color32::from_rgb(25, 34, 48);
const BORDER: egui::Color32 = egui::Color32::from_rgb(51, 65, 84);
const TEXT: egui::Color32 = egui::Color32::from_rgb(236, 241, 247);
const MUTED: egui::Color32 = egui::Color32::from_rgb(143, 155, 171);
const BLUE: egui::Color32 = egui::Color32::from_rgb(38, 132, 255);
const BLUE_DARK: egui::Color32 = egui::Color32::from_rgb(18, 76, 143);
const GREEN: egui::Color32 = egui::Color32::from_rgb(38, 166, 91);
const AMBER: egui::Color32 = egui::Color32::from_rgb(238, 166, 48);
const RED: egui::Color32 = egui::Color32::from_rgb(224, 84, 84);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PaperOrientation {
    Portrait,
    Landscape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BindingEdge {
    LongEdge,
    ShortEdge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PaperSize {
    Auto,
    A4,
    Letter,
    Executive,
    JisB5,
    JisB6,
    A5,
    SixteenK,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quality {
    Default,
    Draft,
    Normal,
    Best,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    Setup,
    WaitingForReload,
    Done,
}

pub struct T510wDuplexApp {
    pdf_path: Option<PathBuf>,
    pdf_error: Option<String>,
    page_count: u32,
    page_selection: String,
    plan: Result<DuplexPlan, String>,

    printers: Vec<cups::Printer>,
    printer_name: String,
    printer_error: Option<String>,

    paper_orientation: PaperOrientation,
    binding_edge: BindingEdge,
    paper_size: PaperSize,
    quality: Quality,
    fit_to_page: bool,
    monochrome: bool,
    copies: u16,
    extra_options: String,
    dry_run: bool,

    stage: Stage,
    first_job: Option<String>,
    second_job: Option<String>,
    queue_status: Option<Result<String, String>>,
    log: Vec<String>,
    preview: Option<PdfPreview>,
    preview_page: Option<u32>,
}

impl Default for T510wDuplexApp {
    fn default() -> Self {
        let mut app = Self {
            pdf_path: None,
            pdf_error: None,
            page_count: 0,
            page_selection: "all".to_string(),
            plan: Err("No PDF selected".to_string()),
            printers: Vec::new(),
            printer_name: String::new(),
            printer_error: None,
            paper_orientation: PaperOrientation::Portrait,
            binding_edge: BindingEdge::LongEdge,
            paper_size: PaperSize::Auto,
            quality: Quality::Default,
            fit_to_page: true,
            monochrome: false,
            copies: 1,
            extra_options: String::new(),
            dry_run: true,
            stage: Stage::Setup,
            first_job: None,
            second_job: None,
            queue_status: None,
            log: Vec::new(),
            preview: None,
            preview_page: None,
        };
        app.refresh_printers();
        app
    }
}

impl T510wDuplexApp {
    fn configure_style(ctx: &egui::Context) {
        ctx.set_theme(egui::Theme::Dark);
        ctx.style_mut_of(egui::Theme::Dark, |style| {
            style.spacing.item_spacing = egui::vec2(10.0, 10.0);
            style.spacing.button_padding = egui::vec2(14.0, 9.0);
            style.spacing.text_edit_width = 220.0;
            style.visuals.panel_fill = BG;
            style.visuals.window_fill = BG;
            style.visuals.extreme_bg_color = CARD;
            style.visuals.faint_bg_color = CARD_ALT;
            style.visuals.widgets.noninteractive.bg_fill = CARD;
            style.visuals.widgets.noninteractive.fg_stroke.color = TEXT;
            style.visuals.widgets.inactive.bg_fill = CARD_ALT;
            style.visuals.widgets.inactive.weak_bg_fill = CARD_ALT;
            style.visuals.widgets.inactive.fg_stroke.color = TEXT;
            style.visuals.widgets.hovered.bg_fill = BLUE_DARK;
            style.visuals.widgets.hovered.weak_bg_fill = BLUE_DARK;
            style.visuals.widgets.hovered.fg_stroke.color = TEXT;
            style.visuals.widgets.active.bg_fill = BLUE;
            style.visuals.widgets.active.weak_bg_fill = BLUE;
            style.visuals.widgets.active.fg_stroke.color = TEXT;
            style.visuals.selection.bg_fill = BLUE;
            style.visuals.selection.stroke.color = TEXT;
            for widgets in [
                &mut style.visuals.widgets.noninteractive,
                &mut style.visuals.widgets.inactive,
                &mut style.visuals.widgets.hovered,
                &mut style.visuals.widgets.active,
                &mut style.visuals.widgets.open,
            ] {
                widgets.corner_radius = egui::CornerRadius::same(10);
            }
        });
    }

    fn refresh_printers(&mut self) {
        match cups::list_printers() {
            Ok(printers) => {
                if self.printer_name.is_empty() {
                    if let Some(t510w) = printers
                        .iter()
                        .find(|printer| cups::is_probable_t510w(&printer.name))
                    {
                        self.printer_name = t510w.name.clone();
                    } else if let Some(first) = printers.first() {
                        self.printer_name = first.name.clone();
                    }
                }
                self.printers = printers;
                self.printer_error = None;
            }
            Err(error) => {
                self.printer_error = Some(error);
            }
        }
    }

    fn pick_pdf(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .pick_file()
        {
            self.load_pdf(path);
        }
    }

    pub(crate) fn load_pdf(&mut self, path: PathBuf) {
        self.pdf_error = None;
        match pdf::page_count(&path) {
            Ok(count) => {
                self.page_count = count;
                self.preview = Some(PdfPreview::spawn(&path));
                self.preview_page = Some(1);
                self.pdf_path = Some(path);
                self.log(format!("PDF loaded: {} pages", self.page_count));
                self.rebuild_plan();
                self.reset_stage();
            }
            Err(error) => {
                self.page_count = 0;
                self.pdf_path = None;
                self.preview = None;
                self.preview_page = None;
                self.plan = Err(error.clone());
                self.pdf_error = Some(error);
            }
        }
    }

    fn handle_dropped_files(&mut self, ui: &egui::Ui) {
        let dropped_files = ui
            .ctx()
            .input_mut(|input| std::mem::take(&mut input.raw.dropped_files));
        for file in dropped_files {
            let path = file.path().to_path_buf();
            if is_pdf_path(&path) {
                self.load_pdf(path);
                break;
            }
        }
    }

    fn rebuild_plan(&mut self) {
        self.plan = duplex::parse_page_selection(&self.page_selection, self.page_count)
            .and_then(duplex::build_t510w_plan);
        if let Ok(plan) = &self.plan {
            let page_is_selected = self
                .preview_page
                .map(|page| plan.selected_pages.contains(&page))
                .unwrap_or(false);
            if !page_is_selected {
                self.preview_page = plan.selected_pages.first().copied();
            }
        }
    }

    fn reset_stage(&mut self) {
        self.stage = Stage::Setup;
        self.first_job = None;
        self.second_job = None;
        self.queue_status = None;
    }

    fn selected_printer_name(&self) -> Result<String, String> {
        let name = cups::normalize_printer_name(&self.printer_name);
        if name.is_empty() {
            Err("No printer selected".to_string())
        } else {
            Ok(name)
        }
    }

    fn media_option(&self) -> Option<String> {
        match self.paper_size {
            PaperSize::Auto => None,
            PaperSize::A4 => Some("A4".to_string()),
            PaperSize::Letter => Some("Letter".to_string()),
            PaperSize::Executive => Some("Executive".to_string()),
            PaperSize::JisB5 => Some("iso_b5_176x250mm".to_string()),
            PaperSize::JisB6 => Some("jis_b6_128x182mm".to_string()),
            PaperSize::A5 => Some("A5".to_string()),
            PaperSize::SixteenK => Some("195x270mm".to_string()),
        }
    }

    fn print_options(&self, reverse: bool, back_side: bool) -> cups::PrintOptions {
        let rotate_back = if back_side && self.binding_edge == BindingEdge::ShortEdge {
            Some(match self.paper_orientation {
                PaperOrientation::Portrait => 6,
                PaperOrientation::Landscape => 5,
            })
        } else {
            None
        };

        cups::PrintOptions {
            media: self.media_option(),
            fit_to_page: self.fit_to_page,
            monochrome: self.monochrome,
            quality: match self.quality {
                Quality::Default => None,
                Quality::Draft => Some(3),
                Quality::Normal => Some(4),
                Quality::Best => Some(5),
            },
            reverse,
            rotate_back,
            extra_options: self
                .extra_options
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect(),
            copies: self.copies,
            dry_run: self.dry_run,
        }
    }

    fn submit_first_pass(&mut self) {
        let Ok(plan) = self.plan.clone() else {
            self.log(self.plan.clone().unwrap_err());
            return;
        };
        let Ok(printer) = self.selected_printer_name() else {
            self.log("No printer selected".to_string());
            return;
        };
        let Some(pdf_path) = self.pdf_path.clone() else {
            self.log("Select a PDF first".to_string());
            return;
        };

        self.queue_status = None;
        if plan.first_pass_pages.is_empty() {
            self.log("No duplex first pass; switching to single-sided output".to_string());
            self.submit_second_pass();
            return;
        }

        let options = self.print_options(true, false);
        match cups::print_pdf(
            &pdf_path,
            &printer,
            &plan.first_pass_pages,
            "T510W manual duplex - even side",
            &options,
        ) {
            Ok(result) => {
                self.first_job = Some(result.clone());
                self.stage = Stage::WaitingForReload;
                self.log(format!("First pass ready/submitted: {result}"));
            }
            Err(error) => {
                self.log(format!("First pass failed: {error}"));
            }
        }
    }

    fn submit_second_pass(&mut self) {
        let Ok(plan) = self.plan.clone() else {
            self.log(self.plan.clone().unwrap_err());
            return;
        };
        let Ok(printer) = self.selected_printer_name() else {
            self.log("No printer selected".to_string());
            return;
        };
        let Some(pdf_path) = self.pdf_path.clone() else {
            self.log("Select a PDF first".to_string());
            return;
        };

        let options = self.print_options(false, !plan.first_pass_pages.is_empty());
        match cups::print_pdf(
            &pdf_path,
            &printer,
            &plan.second_pass_pages,
            "T510W manual duplex - odd side",
            &options,
        ) {
            Ok(result) => {
                self.second_job = Some(result.clone());
                self.stage = Stage::Done;
                self.log(format!("Second pass ready/submitted: {result}"));
            }
            Err(error) => {
                self.log(format!("Second pass failed: {error}"));
            }
        }
    }

    fn refresh_queue_status(&mut self) {
        match self.selected_printer_name() {
            Ok(printer) => self.queue_status = Some(cups::queued_jobs(&printer)),
            Err(error) => self.queue_status = Some(Err(error)),
        }
    }

    fn log(&mut self, message: String) {
        self.log.push(message);
    }

    fn header(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("T510W Duplex")
                        .size(27.0)
                        .strong()
                        .color(TEXT),
                );
                ui.label(
                    egui::RichText::new("Drop a PDF → preview it → print in two passes")
                        .color(MUTED),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (text, color) = match self.stage {
                    Stage::Setup => ("READY", BLUE),
                    Stage::WaitingForReload => ("WAITING FOR PAPER", AMBER),
                    Stage::Done => ("DONE", GREEN),
                };
                badge(ui, text, color);
            });
        });
    }

    fn pdf_panel(&mut self, ui: &mut egui::Ui) {
        self.drop_zone(ui);
        ui.add_space(14.0);
        self.preview_panel(ui);
    }

    fn drop_zone(&mut self, ui: &mut egui::Ui) {
        let hovering_pdf = ui.ctx().input(|input| {
            input.raw.hovered_files.iter().any(|file| {
                file.path
                    .as_ref()
                    .is_some_and(|path| is_pdf_path(path.as_path()))
            })
        });
        let fill = if hovering_pdf { BLUE_DARK } else { CARD };
        let stroke = if hovering_pdf { BLUE } else { BORDER };

        egui::Frame::new()
            .fill(fill)
            .stroke(egui::Stroke::new(1.5, stroke))
            .corner_radius(18.0)
            .inner_margin(egui::Margin::same(20))
            .show(ui, |ui| {
                ui.set_min_height(118.0);
                let compact = ui.available_width() < 540.0;
                if compact {
                    self.drop_zone_contents(ui, hovering_pdf, true);
                } else {
                    ui.horizontal(|ui| {
                        self.drop_zone_contents(ui, hovering_pdf, false);
                    });
                }
            });
        if let Some(error) = &self.pdf_error {
            ui.colored_label(RED, error);
        }
    }

    fn drop_zone_contents(&mut self, ui: &mut egui::Ui, hovering_pdf: bool, compact: bool) {
        egui::Frame::new()
            .fill(if hovering_pdf { BLUE } else { BLUE_DARK })
            .corner_radius(12.0)
            .inner_margin(egui::Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.label(egui::RichText::new("PDF").size(20.0).strong().color(TEXT));
            });
        ui.vertical(|ui| {
            if let Some(path) = &self.pdf_path {
                ui.label(
                    egui::RichText::new(
                        path.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string(),
                    )
                    .size(17.0)
                    .strong()
                    .color(TEXT),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "{} pages · drop another PDF to replace it",
                        self.page_count
                    ))
                    .color(MUTED),
                );
            } else {
                ui.label(
                    egui::RichText::new("Drag and drop a PDF here")
                        .size(18.0)
                        .strong()
                        .color(TEXT),
                );
                ui.label(
                    egui::RichText::new("You can drop it anywhere in this window").color(MUTED),
                );
            }
        });
        if compact {
            if ui
                .add(
                    egui::Button::new(egui::RichText::new("Choose file").strong().color(TEXT))
                        .fill(BLUE)
                        .min_size(egui::vec2(ui.available_width(), 40.0)),
                )
                .clicked()
            {
                self.pick_pdf();
            }
        } else {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("Choose file").strong().color(TEXT))
                            .fill(BLUE)
                            .min_size(egui::vec2(112.0, 40.0)),
                    )
                    .clicked()
                {
                    self.pick_pdf();
                }
            });
        }
    }

    fn preview_panel(&mut self, ui: &mut egui::Ui) {
        surface(ui, |ui| {
            section_header(ui, "Preview", "Click a page or use the arrows");
            if self.pdf_path.is_none() {
                ui.add_space(20.0);
                ui.centered_and_justified(|ui| {
                    ui.label(
                        egui::RichText::new("Select a PDF to see its preview here")
                            .size(15.0)
                            .color(MUTED),
                    );
                });
                return;
            }

            let plan = self.plan.clone();
            let selected_pages = plan
                .as_ref()
                .map(|plan| plan.selected_pages.clone())
                .unwrap_or_default();
            self.large_preview(ui, &selected_pages);

            match plan {
                Ok(plan) => {
                    ui.add_space(12.0);
                    self.pass_preview_strip(ui, "First pass", &plan.first_pass_pages, true, BLUE);
                    ui.add_space(10.0);
                    self.pass_preview_strip(
                        ui,
                        "Second pass",
                        &plan.second_pass_pages,
                        false,
                        GREEN,
                    );
                }
                Err(error) => {
                    ui.colored_label(RED, error);
                }
            }

            if let Some(error) = self
                .preview
                .as_ref()
                .and_then(|preview| preview.error.clone())
            {
                ui.colored_label(RED, error);
            }
        });
    }

    fn large_preview(&mut self, ui: &mut egui::Ui, selected_pages: &[u32]) {
        let mut target_page = self
            .preview_page
            .or_else(|| selected_pages.first().copied());

        egui::Frame::new()
            .fill(egui::Color32::from_rgb(8, 12, 18))
            .stroke(egui::Stroke::new(1.0, BORDER))
            .corner_radius(14.0)
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                let preview_width = (ui.available_width() - 24.0).max(260.0);
                let preview_height = (preview_width * 0.62).clamp(260.0, 430.0);
                ui.set_min_size(egui::vec2(preview_width, preview_height));
                ui.centered_and_justified(|ui| {
                    if let (Some(page), Some(preview)) = (target_page, self.preview.as_mut()) {
                        preview.ensure(page, PreviewSize::Large);
                        if let Some(texture) = preview.texture(page, PreviewSize::Large) {
                            ui.add(
                                egui::Image::from_texture(texture).max_size(egui::vec2(
                                    preview_width - 24.0,
                                    preview_height - 24.0,
                                )),
                            );
                        } else {
                            ui.vertical(|ui| {
                                ui.spinner();
                                ui.small(egui::RichText::new("Rendering preview").color(MUTED));
                            });
                        }
                    } else {
                        ui.label(egui::RichText::new("No page").color(MUTED));
                    }
                });
            });

        let position = target_page
            .and_then(|page| selected_pages.iter().position(|selected| *selected == page));
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    position.is_some_and(|index| index > 0),
                    egui::Button::new("‹"),
                )
                .clicked()
                && let Some(index) = position
            {
                target_page = selected_pages.get(index - 1).copied();
            }
            if ui
                .add_enabled(
                    position.is_some_and(|index| index + 1 < selected_pages.len()),
                    egui::Button::new("›"),
                )
                .clicked()
                && let Some(index) = position
            {
                target_page = selected_pages.get(index + 1).copied();
            }
            ui.label(match (position, target_page) {
                (Some(index), Some(page)) => {
                    format!("PDF {page} · {}/{}", index + 1, selected_pages.len())
                }
                (_, Some(page)) => format!("PDF {page}"),
                _ => "—".to_string(),
            });
        });
        self.preview_page = target_page;
    }

    fn pass_preview_strip(
        &mut self,
        ui: &mut egui::Ui,
        title: &str,
        pages: &[u32],
        reverse: bool,
        color: egui::Color32,
    ) {
        ui.horizontal(|ui| {
            badge(ui, title, color);
            ui.label(
                egui::RichText::new(if reverse {
                    "reverse order"
                } else {
                    "normal order"
                })
                .small()
                .color(MUTED),
            );
        });
        if pages.is_empty() {
            ui.small(egui::RichText::new("No pages in this pass").color(MUTED));
            return;
        }

        let ordered_pages = if reverse {
            pages.iter().rev().copied().collect::<Vec<_>>()
        } else {
            pages.to_vec()
        };
        egui::ScrollArea::horizontal()
            .id_salt(title)
            .max_height(156.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut selected = self.preview_page;
                    if let Some(preview) = self.preview.as_mut() {
                        for (index, page) in ordered_pages.iter().enumerate() {
                            if page_thumbnail(
                                ui,
                                preview,
                                *page,
                                index + 1,
                                selected == Some(*page),
                                color,
                            ) {
                                selected = Some(*page);
                            }
                        }
                    } else {
                        ui.colored_label(RED, "Preview unavailable");
                    }
                    self.preview_page = selected;
                });
            });
    }

    fn control_panel(&mut self, ui: &mut egui::Ui) {
        self.print_controls(ui);
        ui.add_space(14.0);
        self.action_card(ui);
        ui.add_space(14.0);
        self.advanced_options(ui);
        ui.add_space(10.0);
        self.log_panel(ui);
    }

    fn print_controls(&mut self, ui: &mut egui::Ui) {
        surface(ui, |ui| {
            section_header(ui, "Print", "Only the essentials");

            ui.label(egui::RichText::new("Printer").small().color(MUTED));
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("printer_combo")
                    .selected_text(if self.printer_name.is_empty() {
                        "Select printer…".to_string()
                    } else {
                        self.printer_name.clone()
                    })
                    .width(230.0)
                    .show_ui(ui, |ui| {
                        for printer in &self.printers {
                            ui.selectable_value(
                                &mut self.printer_name,
                                printer.name.clone(),
                                &printer.name,
                            )
                            .on_hover_text(&printer.status_line);
                        }
                    });
                if ui.button("↻").on_hover_text("Refresh printers").clicked() {
                    self.refresh_printers();
                }
            });
            ui.add(
                egui::TextEdit::singleline(&mut self.printer_name)
                    .desired_width(f32::INFINITY)
                    .hint_text("Brother_DCP_T510W"),
            );
            if self.printers.is_empty() {
                #[cfg(unix)]
                ui.small(
                    egui::RichText::new("No CUPS printer found; type the queue name manually.")
                        .color(MUTED),
                );
                #[cfg(windows)]
                ui.small(
                    egui::RichText::new("No printer found; type the printer name manually.")
                        .color(MUTED),
                );
            }
            if let Some(error) = &self.printer_error {
                ui.colored_label(RED, error);
            }

            ui.add_space(8.0);
            ui.label(egui::RichText::new("Pages").small().color(MUTED));
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.page_selection)
                        .desired_width(f32::INFINITY)
                        .hint_text("all or 1-8,12"),
                )
                .changed()
            {
                self.rebuild_plan();
                self.reset_stage();
            }

            ui.label(egui::RichText::new("Binding").small().color(MUTED));
            segmented(
                ui,
                &mut self.binding_edge,
                &[
                    (BindingEdge::LongEdge, "Long edge"),
                    (BindingEdge::ShortEdge, "Short edge"),
                ],
            );

            ui.horizontal_wrapped(|ui| {
                #[cfg(unix)]
                ui.checkbox(&mut self.fit_to_page, "Fit");
                ui.checkbox(&mut self.dry_run, "Dry run");
            });
            if self.dry_run {
                #[cfg(unix)]
                ui.small(
                    egui::RichText::new(
                        "Dry run is on: no job is sent; the lp command is written to the log",
                    )
                    .color(AMBER),
                );
                #[cfg(windows)]
                ui.small(
                    egui::RichText::new(
                        "Dry run is on: no job is sent; the Windows job preview is written to the log",
                    )
                    .color(AMBER),
                );
            }
        });
    }

    fn action_card(&mut self, ui: &mut egui::Ui) {
        surface(ui, |ui| {
            match self.stage {
                Stage::Setup => {
                    let label = match &self.plan {
                        Ok(plan) if plan.first_pass_pages.is_empty() => "Print single-sided",
                        _ => "Start manual duplex",
                    };
                    let enabled = self.plan.is_ok()
                        && self.pdf_path.is_some()
                        && !self.printer_name.trim().is_empty();
                    let button = egui::Button::new(
                        egui::RichText::new(label).size(17.0).strong().color(TEXT),
                    )
                    .fill(BLUE)
                    .min_size(egui::vec2(ui.available_width(), 54.0));
                    if ui.add_enabled(enabled, button).clicked() {
                        self.submit_first_pass();
                    }
                    ui.small(
                        egui::RichText::new(
                            "First pass: even positions in reverse. Second pass: odd positions normally.",
                        )
                        .color(MUTED),
                    );
                }
                Stage::WaitingForReload => {
                    egui::Frame::new()
                        .fill(egui::Color32::from_rgb(48, 37, 18))
                        .stroke(egui::Stroke::new(1.0, AMBER))
                        .corner_radius(12.0)
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new("Put the paper back")
                                    .size(17.0)
                                    .strong()
                                    .color(TEXT),
                            );
                            ui.label(
                                egui::RichText::new("Blank side down · the top page prints first")
                                    .color(AMBER),
                            );
                            ui.small(match self.paper_orientation {
                                PaperOrientation::Portrait => "Keep the portrait A orientation.",
                                PaperOrientation::Landscape => "Keep the landscape A orientation.",
                            });
                            ui.small(match self.binding_edge {
                                BindingEdge::LongEdge => {
                                    "Long edge: the second side prints normally."
                                }
                                BindingEdge::ShortEdge => {
                                    "Short edge: the second side is rotated 180°."
                                }
                            });
                        });
                    ui.add_space(10.0);
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Paper ready, print the second side")
                                    .size(16.0)
                                    .strong()
                                    .color(TEXT),
                            )
                            .fill(GREEN)
                            .min_size(egui::vec2(ui.available_width(), 52.0)),
                        )
                        .clicked()
                    {
                        self.submit_second_pass();
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Check queue").clicked() {
                            self.refresh_queue_status();
                        }
                        if ui.button("Reset").clicked() {
                            self.reset_stage();
                        }
                    });
                    if let Some(status) = &self.queue_status {
                        match status {
                            Ok(output) if output.is_empty() => {
                                ui.small(egui::RichText::new("Queue is empty").color(MUTED));
                            }
                            Ok(output) => {
                                ui.small(
                                    egui::RichText::new(format!("Queue:\n{output}")).color(MUTED),
                                );
                            }
                            Err(error) => {
                                ui.colored_label(RED, error);
                            }
                        }
                    }
                }
                Stage::Done => {
                    ui.label(
                        egui::RichText::new("Job complete")
                            .size(18.0)
                            .strong()
                            .color(GREEN),
                    );
                    if ui.button("Start a new job").clicked() {
                        self.reset_stage();
                    }
                }
            }

            if let Some(job) = &self.first_job {
                job_line(ui, "1", job);
            }
            if let Some(job) = &self.second_job {
                job_line(ui, "2", job);
            }
        });
    }

    fn advanced_options(&mut self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(egui::RichText::new("Advanced options").color(TEXT).strong())
            .default_open(false)
            .show(ui, |ui| {
                surface(ui, |ui| {
                    egui::Grid::new("advanced_grid")
                        .num_columns(2)
                        .spacing([14.0, 10.0])
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new("Orientation").color(MUTED));
                            segmented(
                                ui,
                                &mut self.paper_orientation,
                                &[
                                    (PaperOrientation::Portrait, "Portrait"),
                                    (PaperOrientation::Landscape, "Landscape"),
                                ],
                            );
                            ui.end_row();

                            ui.label(egui::RichText::new("Paper").color(MUTED));
                            egui::ComboBox::from_id_salt("paper_size")
                                .selected_text(self.paper_size_label())
                                .show_ui(ui, |ui| {
                                    for (value, label) in [
                                        (PaperSize::Auto, "PDF / default"),
                                        (PaperSize::A4, "A4"),
                                        (PaperSize::Letter, "Letter"),
                                        (PaperSize::Executive, "Executive"),
                                        (PaperSize::JisB5, "JIS B5"),
                                        (PaperSize::JisB6, "JIS B6"),
                                        (PaperSize::A5, "A5"),
                                        (PaperSize::SixteenK, "16K 195×270"),
                                    ] {
                                        ui.selectable_value(&mut self.paper_size, value, label);
                                    }
                                });
                            ui.end_row();

                            ui.label(egui::RichText::new("Quality").color(MUTED));
                            egui::ComboBox::from_id_salt("quality")
                                .selected_text(match self.quality {
                                    Quality::Default => "Default",
                                    Quality::Draft => "Draft",
                                    Quality::Normal => "Normal",
                                    Quality::Best => "Best",
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.quality,
                                        Quality::Default,
                                        "Default",
                                    );
                                    ui.selectable_value(&mut self.quality, Quality::Draft, "Draft");
                                    ui.selectable_value(
                                        &mut self.quality,
                                        Quality::Normal,
                                        "Normal",
                                    );
                                    ui.selectable_value(&mut self.quality, Quality::Best, "Best");
                                });
                            ui.end_row();

                            ui.label(egui::RichText::new("Copies").color(MUTED));
                            ui.add(egui::DragValue::new(&mut self.copies).range(1..=99));
                            ui.end_row();
                        });
                    ui.checkbox(&mut self.monochrome, "Black & white");
                    #[cfg(unix)]
                    {
                        ui.small("Write one extra `lp -o` value per line.");
                        ui.add(
                            egui::TextEdit::multiline(&mut self.extra_options)
                                .desired_rows(3)
                                .desired_width(f32::INFINITY)
                                .hint_text("print-quality=4\noutput-bin=face-down"),
                        );
                    }
                    #[cfg(windows)]
                    ui.small(
                        "Extra `lp -o` values are Unix-only; Windows uses native printer defaults.",
                    );
                });
            });
    }

    fn log_panel(&self, ui: &mut egui::Ui) {
        egui::CollapsingHeader::new(egui::RichText::new("Log").color(TEXT).strong())
            .default_open(false)
            .show(ui, |ui| {
                egui::Frame::new()
                    .fill(egui::Color32::from_rgb(7, 11, 17))
                    .stroke(egui::Stroke::new(1.0, BORDER))
                    .corner_radius(10.0)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(160.0)
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                for line in &self.log {
                                    ui.monospace(egui::RichText::new(line).size(12.0).color(MUTED));
                                }
                            });
                    });
            });
    }

    fn paper_size_label(&self) -> &'static str {
        match self.paper_size {
            PaperSize::Auto => "PDF / default",
            PaperSize::A4 => "A4",
            PaperSize::Letter => "Letter",
            PaperSize::Executive => "Executive",
            PaperSize::JisB5 => "JIS B5",
            PaperSize::JisB6 => "JIS B6",
            PaperSize::A5 => "A5",
            PaperSize::SixteenK => "16K 195×270",
        }
    }
}

impl eframe::App for T510wDuplexApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        Self::configure_style(ui.ctx());
        self.handle_dropped_files(ui);
        if let Some(preview) = &mut self.preview {
            preview.poll(ui.ctx());
            if preview.is_busy() {
                ui.ctx().request_repaint_after(Duration::from_millis(80));
            }
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG)
                    .inner_margin(egui::Margin::symmetric(20, 16)),
            )
            .show(ui, |ui| {
                self.header(ui);
                ui.add_space(14.0);
                let available = ui.available_rect_before_wrap();
                let side_by_side = available.width() >= 940.0;

                if side_by_side {
                    let right_width = (available.width() * 0.33).clamp(300.0, 380.0);
                    let left_width = (available.width() - right_width - 20.0).max(360.0);
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(left_width, (available.height() - 8.0).max(120.0)),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                egui::ScrollArea::vertical()
                                    .id_salt("pdf_panel")
                                    .show(ui, |ui| self.pdf_panel(ui));
                            },
                        );
                        ui.separator();
                        ui.allocate_ui_with_layout(
                            egui::vec2(right_width, (available.height() - 8.0).max(120.0)),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                egui::ScrollArea::vertical()
                                    .id_salt("control_panel")
                                    .show(ui, |ui| self.control_panel(ui));
                            },
                        );
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("stacked_layout")
                        .show(ui, |ui| {
                            ui.set_max_width(available.width());
                            self.pdf_panel(ui);
                            ui.add_space(14.0);
                            self.control_panel(ui);
                        });
                }
            });
    }
}

fn is_pdf_path(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
}

fn surface(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(CARD)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .corner_radius(16.0)
        .inner_margin(egui::Margin::same(16))
        .show(ui, add_contents);
}

fn section_header(ui: &mut egui::Ui, title: &str, subtitle: &str) {
    ui.label(egui::RichText::new(title).size(18.0).strong().color(TEXT));
    ui.label(egui::RichText::new(subtitle).size(12.5).color(MUTED));
    ui.add_space(6.0);
}

fn badge(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.18))
        .stroke(egui::Stroke::new(1.0, color))
        .corner_radius(18.0)
        .inner_margin(egui::Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).size(11.0).strong().color(TEXT));
        });
}

fn segmented<T: Copy + PartialEq>(ui: &mut egui::Ui, value: &mut T, options: &[(T, &str)]) {
    ui.horizontal(|ui| {
        for (option, label) in options {
            let selected = *value == *option;
            let button = egui::Button::new(egui::RichText::new(*label).color(if selected {
                TEXT
            } else {
                MUTED
            }))
            .fill(if selected { BLUE_DARK } else { CARD_ALT })
            .corner_radius(9.0);
            if ui.add(button).clicked() {
                *value = *option;
            }
        }
    });
}

fn page_thumbnail(
    ui: &mut egui::Ui,
    preview: &mut PdfPreview,
    page: u32,
    print_order: usize,
    selected: bool,
    color: egui::Color32,
) -> bool {
    preview.ensure(page, PreviewSize::Thumb);
    let mut clicked = false;
    egui::Frame::new()
        .fill(if selected { CARD_ALT } else { CARD })
        .stroke(egui::Stroke::new(
            if selected { 2.0 } else { 1.0 },
            if selected { color } else { BORDER },
        ))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::same(7))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new(format!("#{print_order}"))
                        .size(11.0)
                        .strong()
                        .color(if selected { color } else { MUTED }),
                );
                let response = if let Some(texture) = preview.texture(page, PreviewSize::Thumb) {
                    ui.add(
                        egui::Image::from_texture(texture)
                            .max_size(egui::vec2(88.0, 112.0))
                            .sense(egui::Sense::click()),
                    )
                } else {
                    let (rect, response) =
                        ui.allocate_exact_size(egui::vec2(88.0, 112.0), egui::Sense::click());
                    ui.painter().rect_filled(
                        rect,
                        egui::CornerRadius::same(6),
                        egui::Color32::from_rgb(10, 15, 22),
                    );
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "…",
                        egui::FontId::proportional(24.0),
                        MUTED,
                    );
                    response
                };
                clicked |= response.clicked();
                ui.label(
                    egui::RichText::new(format!("PDF {page}"))
                        .size(10.5)
                        .color(MUTED),
                );
            });
        });
    clicked
}

fn job_line(ui: &mut egui::Ui, label: &str, job: &str) {
    egui::Frame::new()
        .fill(CARD_ALT)
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(format!("Pass {label}"))
                    .strong()
                    .color(MUTED),
            );
            ui.monospace(egui::RichText::new(job).size(12.0).color(TEXT));
        });
}
