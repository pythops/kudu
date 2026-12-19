use ratatui::crossterm;
use ratatui::crossterm::event::{
    KeyCode::{self},
    KeyEvent,
};
use regex::Regex;
use rustix::path::Arg;
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    process::{Command, Stdio},
};

use anyhow::Result;
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Margin},
    style::{Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, BorderType, Borders, Clear},
};
use tui_input::{Input, backend::crossterm::EventHandler};

use serde_json::Value;
use std::path::PathBuf;

use crate::{ASCII, Arch};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Drive {
    pub path: PathBuf,
    pub interface: Interface,
    pub media: Media,
    pub format: Format,
    pub read_only: bool,
    pub unit: Option<u16>,
    pub size: Option<u64>,
}

impl Drive {
    pub fn format_size(size: u64) -> String {
        match size {
            0..1_000_000 => {
                format!("{:>3}KiB", size / 1024)
            }
            1_000_000..1_000_000_000 => {
                format!("{:>3}MiB", size / (1024 * 1024))
            }
            _ => {
                format!("{:>3}GiB", size / (1024 * 1024 * 1024))
            }
        }
    }
    pub fn size(path: &Path) -> Result<u64> {
        let output = Command::new("qemu-img")
            .arg("info")
            .arg("--output")
            .arg("json")
            .arg(path)
            .output()?;

        let output = String::from_utf8(output.stdout)?;
        let output: Value = serde_json::from_str(&output)?;
        Ok(output["virtual-size"].as_u64().unwrap())
    }

    pub fn resize(path: &Path, format: Format, current_size: u64, new_size: &str) -> Result<()> {
        let mut command = Command::new("qemu-img");
        command.arg("resize");

        let shrink = {
            let re = Regex::new(r"([\+-]?)(\d+)([KMG])").unwrap();

            let caps = re.captures(new_size).unwrap();

            let sign = caps.get(1).unwrap().as_str();
            let value = caps.get(2).unwrap().as_str();
            let value = value.parse::<u64>().unwrap();
            let unit = caps.get(3).unwrap().as_str();
            let value = match unit {
                "G" => value * 1024 * 1024 * 1024,
                "M" => value * 1024 * 1024,
                "K" => value * 1024,
                _ => unreachable!(),
            };

            sign == "-" || (sign.is_empty() && value < current_size)
        };

        if shrink {
            command.arg("--shrink");
        }
        command
            .arg("-f")
            .arg(format.to_string())
            .arg(path)
            .arg(new_size);
        command.stdout(Stdio::null());
        command.stderr(Stdio::piped());

        let output = command.output()?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).to_string();
            return Err(anyhow::anyhow!(stderr));
        }

        Ok(())
    }

    pub fn format(path: &Path) -> Result<Format> {
        let output = Command::new("qemu-img")
            .arg("info")
            .arg("--output")
            .arg("json")
            .arg(path)
            .output()?;

        let output = String::from_utf8(output.stdout)?;
        let output: Value = serde_json::from_str(&output)?;
        let format = output["format"].as_str().unwrap();
        Ok(Format::from(format))
    }

    pub fn to_qemu_arg(&self) -> String {
        let mut args = Vec::new();

        args.push(format!("file={}", self.path.to_string_lossy()));

        args.push(format!("if={}", self.interface));

        args.push(format!("format={}", self.format));

        if self.read_only {
            args.push("readonly=on".to_string());
        }

        if self.media == Media::CdRom {
            args.push("media=cdrom".to_string());
        }

        if let Some(unit) = self.unit {
            args.push(format!("unit={}", unit));
        }

        args.join(",").to_string()
    }
}

#[non_exhaustive]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, strum::Display)]
#[strum(serialize_all = "snake_case")]
pub enum Interface {
    #[default]
    Virtio,
    Ide,
    Pflash,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, strum::Display, Serialize, Deserialize)]
#[strum(serialize_all = "snake_case")]
pub enum Media {
    #[default]
    Disk,
    CdRom,
}

#[derive(Debug, Clone, Default)]
pub struct DiskBuilder {
    section: Section,
    pub format: Format,
    size: UserInputField,
    interface: Interface,
}

#[derive(Debug, Clone, Default)]
struct UserInputField {
    field: Input,
    error: Option<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Disk {
    pub size: u64,
    pub format: Format,
    pub interface: Interface,
}

impl Disk {
    pub fn create(&self, path: &Path) -> Result<()> {
        Command::new("qemu-img")
            .arg("create")
            .arg("-f")
            .arg(self.format.to_string().to_lowercase())
            .arg(path)
            .arg(format!("{}G", self.size))
            .output()?;

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, strum::Display, Serialize, Deserialize)]
#[strum(serialize_all = "snake_case")]
pub enum Format {
    #[default]
    Qcow2,
    Raw,
}

impl From<&str> for Format {
    fn from(value: &str) -> Self {
        match value {
            "qcow2" => Format::Qcow2,
            _ => Format::Raw,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
enum Section {
    #[default]
    Size,
    Format,
    Interface,
}

impl DiskBuilder {
    pub fn new() -> Self {
        DiskBuilder::default()
    }

    pub fn handle_key_events(&mut self, key_event: KeyEvent, arch: Arch) {
        match key_event.code {
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => match self.section {
                Section::Size => self.section = Section::Format,
                Section::Format => self.section = Section::Interface,
                Section::Interface => self.section = Section::Size,
            },
            KeyCode::Up | KeyCode::Char('k') | KeyCode::BackTab => match self.section {
                Section::Size => self.section = Section::Interface,
                Section::Format => self.section = Section::Size,
                Section::Interface => self.section = Section::Format,
            },
            KeyCode::Left | KeyCode::Right | KeyCode::Char('h') | KeyCode::Char('l')
                if self.section == Section::Format =>
            {
                match self.format {
                    Format::Qcow2 => self.format = Format::Raw,
                    Format::Raw => self.format = Format::Qcow2,
                }
            }

            KeyCode::Right | KeyCode::Char('l')
                if self.section == Section::Interface && arch == Arch::X86_64 =>
            {
                match self.interface {
                    Interface::Virtio => self.interface = Interface::Ide,
                    Interface::Ide => self.interface = Interface::Virtio,
                    _ => {}
                }
            }

            KeyCode::Left | KeyCode::Char('h')
                if self.section == Section::Interface && arch == Arch::X86_64 =>
            {
                match self.interface {
                    Interface::Virtio => self.interface = Interface::Ide,
                    Interface::Ide => self.interface = Interface::Virtio,
                    _ => {}
                }
            }

            _ => {
                self.size
                    .field
                    .handle_event(&crossterm::event::Event::Key(key_event));
            }
        }
    }

    pub fn validate(&mut self) -> bool {
        let mut valid = true;

        self.size.error = None;

        if self.size.field.value().is_empty() {
            self.size.error = Some("Field required".into());
            valid = false;
        } else {
            match self.size.field.value().parse::<u16>() {
                Ok(v) => {
                    if v == 0 {
                        self.size.error = Some("Size can not be 0".into());
                        valid = false;
                    }
                }
                Err(_) => {
                    self.size.error = Some("Size value should be a number".into());
                    valid = false;
                }
            }
        }

        valid
    }

    pub fn build(&self) -> Disk {
        let size = self.size.field.value().parse::<u64>().unwrap();
        let format = self.format;
        let interface = self.interface;

        Disk {
            size,
            format,
            interface,
        }
    }

    pub fn render(&self, frame: &mut Frame) {
        let area = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Fill(1),
                Constraint::Length(14),
                Constraint::Fill(1),
            ])
            .margin(1)
            .split(frame.area())[1];

        let area = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Fill(1),
                Constraint::Length(60),
                Constraint::Fill(1),
            ])
            .margin(1)
            .split(area)[1];

        frame.render_widget(Clear, area);

        frame.render_widget(
            Block::new()
                .borders(Borders::all())
                .title(unsafe {
                    if ASCII {
                        " New Disk "
                    } else {
                        " New Disk   "
                    }
                })
                .border_type(BorderType::Thick)
                .title_alignment(ratatui::layout::HorizontalAlignment::Center)
                .border_style(Style::default().yellow()),
            area,
        );

        let area = area.inner(Margin {
            horizontal: 2,
            vertical: 2,
        });

        let (size_block, format_block, interface_block) = {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(2),
                    Constraint::Length(2),
                    Constraint::Length(2),
                ])
                .flex(ratatui::layout::Flex::SpaceBetween)
                .split(area);

            (chunks[0], chunks[1], chunks[2])
        };

        let size = vec![
            Line::from(vec![
                {
                    if self.section == Section::Size {
                        Span::from("> Size   ").bold()
                    } else {
                        Span::from("  Size   ")
                    }
                },
                Span::from(" ".repeat(8)),
                Span::from({
                    let original_length = self.size.field.to_string().len();
                    let target_length = 30;

                    self.size
                        .field
                        .to_string()
                        .chars()
                        .chain(std::iter::repeat_n(' ', target_length - original_length))
                        .collect::<String>()
                })
                .on_dark_gray(),
                Span::from(" GiB"),
            ]),
            Line::from(vec![
                Span::from(" ".repeat(17)),
                Span::from(self.size.clone().error.unwrap_or("".to_string())).red(),
            ]),
        ];

        let format = Line::from(vec![
            {
                if self.section == Section::Format {
                    Span::from("> Format   ").bold()
                } else {
                    Span::from("  Format   ")
                }
            },
            Span::from(" ".repeat(6)),
            Span::from(format!("< {} >", self.format)),
        ]);

        let interface = Line::from(vec![
            {
                if self.section == Section::Interface {
                    Span::from("> Interface").bold()
                } else {
                    Span::from("  Interface")
                }
            },
            Span::from(" ".repeat(6)),
            Span::from(format!("< {} >", self.interface)),
        ]);

        frame.render_widget(Text::from(size), size_block);
        frame.render_widget(Text::from(format), format_block);
        frame.render_widget(Text::from(interface), interface_block);

        if self.section == Section::Size && self.size.field.visual_cursor() < 40 {
            let x = area.x + self.size.field.visual_cursor() as u16 + 17;
            let y = area.y;
            frame.set_cursor_position((x, y));
        }
    }
}
