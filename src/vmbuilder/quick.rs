use anyhow::Result;
use std::{net::Ipv4Addr, path::PathBuf, sync::mpsc::Sender};

use tui_input::{Input, backend::crossterm::EventHandler};

use crate::{
    ASCII, Arch, BootOption,
    access::{RemoteAccess, vnc::VNC},
    cloudinit::Cloudinit,
    event::Event,
    graphics::Graphics,
    network,
    os::{Os, debian::DebianRelease, freebsd::FreebsdRelease, ubuntu::UbuntuRelease},
    vm::Firmware,
    vmbuilder::VMBuildData,
};
use ratatui::crossterm;
use ratatui::crossterm::event::{KeyCode, KeyEvent};

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Margin},
    style::{Style, Stylize},
    text::{Line, Span, Text},
    widgets::{Block, BorderType, Borders, Clear},
};

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Section {
    #[default]
    Name,
    Os,
    Release,
    Cpu,
    Memory,
    Username,
    Password,
}

#[derive(Debug, Clone, Default)]
pub struct UserInputField {
    field: Input,
    error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Quick {
    section: Section,
    name: UserInputField,
    os: Os,
    vcpu: UserInputField,
    memory: UserInputField,
    username: UserInputField,
    password: UserInputField,
    ubuntu_release: UbuntuRelease,
    debian_release: DebianRelease,
    freebsd_release: FreebsdRelease,
}

impl Default for Quick {
    fn default() -> Self {
        Self {
            section: Section::default(),
            name: UserInputField::default(),
            os: Os::default(),
            vcpu: UserInputField {
                field: Input::from("1"),
                error: None,
            },
            memory: UserInputField {
                field: Input::from("512"),
                error: None,
            },
            username: UserInputField {
                field: Input::from("kudu"),
                error: None,
            },
            password: UserInputField {
                field: Input::from("kudu"),
                error: None,
            },
            ubuntu_release: UbuntuRelease::default(),
            debian_release: DebianRelease::default(),
            freebsd_release: FreebsdRelease::default(),
        }
    }
}

impl Quick {
    pub fn new() -> Self {
        Quick::default()
    }

    pub fn name(&self) -> String {
        self.name.field.value().to_string()
    }
    pub fn os(&self) -> Os {
        match self.os {
            Os::Debian(_) => Os::Debian(self.debian_release),
            Os::Ubuntu(_) => Os::Ubuntu(self.ubuntu_release),
            Os::ArchLinux => Os::ArchLinux,
            Os::Freebsd(_) => Os::Freebsd(self.freebsd_release),
        }
    }

    pub fn vcpu(&self) -> u16 {
        self.vcpu.field.value().parse::<u16>().unwrap()
    }

    pub fn memory(&self) -> u32 {
        self.memory.field.value().parse::<u32>().unwrap()
    }

    pub fn arch(&self) -> Arch {
        Arch::try_from(std::env::consts::ARCH).unwrap_or_default()
    }

    pub fn username(&self) -> String {
        self.username.field.value().to_string()
    }
    pub fn password(&self) -> String {
        self.password.field.value().to_string()
    }

    pub fn cloudinit(&self) -> Result<PathBuf> {
        Cloudinit::create_userdata(self.username(), self.password())
    }

    pub fn handle_key_events(&mut self, key_event: KeyEvent, sender: Sender<Event>) {
        match key_event.code {
            KeyCode::Tab | KeyCode::Down => match self.section {
                Section::Name => {
                    self.section = Section::Os;
                }
                Section::Os => {
                    self.section = Section::Release;
                }
                Section::Release => {
                    self.section = Section::Cpu;
                }
                Section::Cpu => {
                    self.section = Section::Memory;
                }
                Section::Memory => {
                    self.section = Section::Username;
                }
                Section::Username => {
                    self.section = Section::Password;
                }
                Section::Password => {
                    self.section = Section::Name;
                }
            },
            KeyCode::BackTab | KeyCode::Up => match self.section {
                Section::Name => {
                    self.section = Section::Password;
                }
                Section::Os => {
                    self.section = Section::Name;
                }
                Section::Release => {
                    self.section = Section::Os;
                }
                Section::Cpu => {
                    self.section = Section::Release;
                }
                Section::Memory => {
                    self.section = Section::Cpu;
                }
                Section::Username => {
                    self.section = Section::Memory;
                }
                Section::Password => {
                    self.section = Section::Username;
                }
            },
            KeyCode::Enter => {
                if self.validate() {
                    let vm_build_data = self.build();
                    let _ = sender.send(Event::VMCreated(vm_build_data));
                }
            }
            _ => match &self.section {
                Section::Name => {
                    self.name
                        .field
                        .handle_event(&crossterm::event::Event::Key(key_event));
                }
                Section::Os => match key_event.code {
                    KeyCode::Left | KeyCode::Char('h') => match self.os {
                        Os::Debian(_) => {
                            self.os = Os::Ubuntu(UbuntuRelease::default());
                        }
                        Os::Ubuntu(_) => {
                            self.os = Os::ArchLinux;
                        }
                        Os::ArchLinux => {
                            self.os = Os::Freebsd(FreebsdRelease::default());
                        }
                        Os::Freebsd(_) => {
                            self.os = Os::Debian(DebianRelease::default());
                        }
                    },
                    KeyCode::Right | KeyCode::Char('l') => match self.os {
                        Os::Debian(_) => {
                            self.os = Os::Freebsd(FreebsdRelease::default());
                        }
                        Os::Ubuntu(_) => {
                            self.os = Os::Debian(DebianRelease::default());
                        }
                        Os::ArchLinux => {
                            self.os = Os::Ubuntu(UbuntuRelease::default());
                        }
                        Os::Freebsd(_) => {
                            self.os = Os::ArchLinux;
                        }
                    },
                    _ => {}
                },
                Section::Release => match key_event.code {
                    KeyCode::Right | KeyCode::Char('l') => match self.os {
                        Os::Debian(_) => match self.debian_release {
                            DebianRelease::Trixie => {
                                self.debian_release = DebianRelease::Bookworm;
                            }
                            DebianRelease::Bookworm => {
                                self.debian_release = DebianRelease::Forky;
                            }
                            DebianRelease::Forky => {
                                self.debian_release = DebianRelease::Trixie;
                            }
                        },
                        Os::Ubuntu(_) => match self.ubuntu_release {
                            UbuntuRelease::Resolute => {
                                self.ubuntu_release = UbuntuRelease::Noble;
                            }
                            UbuntuRelease::Noble => {
                                self.ubuntu_release = UbuntuRelease::Jammy;
                            }
                            UbuntuRelease::Jammy => {
                                self.ubuntu_release = UbuntuRelease::Resolute;
                            }
                        },
                        Os::Freebsd(_) => match self.freebsd_release {
                            FreebsdRelease::V14 => {
                                self.freebsd_release = FreebsdRelease::V15;
                            }
                            FreebsdRelease::V15 => {
                                self.freebsd_release = FreebsdRelease::V16;
                            }
                            FreebsdRelease::V16 => {
                                self.freebsd_release = FreebsdRelease::V14;
                            }
                        },
                        _ => {}
                    },
                    KeyCode::Left | KeyCode::Char('h') => match self.os {
                        Os::Debian(_) => match self.debian_release {
                            DebianRelease::Trixie => {
                                self.debian_release = DebianRelease::Forky;
                            }
                            DebianRelease::Bookworm => {
                                self.debian_release = DebianRelease::Trixie;
                            }
                            DebianRelease::Forky => {
                                self.debian_release = DebianRelease::Bookworm;
                            }
                        },
                        Os::Ubuntu(_) => match self.ubuntu_release {
                            UbuntuRelease::Resolute => {
                                self.ubuntu_release = UbuntuRelease::Jammy;
                            }
                            UbuntuRelease::Noble => {
                                self.ubuntu_release = UbuntuRelease::Resolute;
                            }
                            UbuntuRelease::Jammy => {
                                self.ubuntu_release = UbuntuRelease::Noble;
                            }
                        },
                        Os::Freebsd(_) => match self.freebsd_release {
                            FreebsdRelease::V14 => {
                                self.freebsd_release = FreebsdRelease::V16;
                            }
                            FreebsdRelease::V15 => {
                                self.freebsd_release = FreebsdRelease::V14;
                            }
                            FreebsdRelease::V16 => {
                                self.freebsd_release = FreebsdRelease::V15;
                            }
                        },
                        _ => {}
                    },
                    _ => {}
                },
                Section::Cpu => {
                    self.vcpu
                        .field
                        .handle_event(&crossterm::event::Event::Key(key_event));
                }
                Section::Memory => {
                    self.memory
                        .field
                        .handle_event(&crossterm::event::Event::Key(key_event));
                }
                Section::Username => {
                    self.username
                        .field
                        .handle_event(&crossterm::event::Event::Key(key_event));
                }
                Section::Password => {
                    self.password
                        .field
                        .handle_event(&crossterm::event::Event::Key(key_event));
                }
            },
        }
    }

    pub fn build(&self) -> VMBuildData {
        let remote_access = Some(RemoteAccess::Vnc(VNC {
            host: Ipv4Addr::new(127, 0, 0, 1),
            password: None,
        }));

        VMBuildData {
            boot_option: BootOption::CloudImage(self.os()),
            name: self.name(),
            boot_file: None,
            vcpu: self.vcpu(),
            memory: self.memory(),
            arch: self.arch(),
            firmware: Firmware::Uefi,
            networks: vec![network::Network::default()],
            disks: Vec::new(),
            fs: Vec::new(),
            cloudinit: Some(self.cloudinit().unwrap()), //FIX:
            remote_access,
            graphics: Graphics::default(),
        }
    }

    pub fn validate(&mut self) -> bool {
        let mut valid = true;

        self.name.error = None;

        if self.name.field.value().is_empty() {
            self.name.error = Some("Field required".into());
            valid = false;
        }

        if self.vcpu.field.value().is_empty() {
            self.vcpu.error = Some("Field required".into());
            valid = false;
        } else {
            match self.vcpu.field.value().parse::<u16>() {
                Ok(v) => {
                    if v == 0 {
                        self.vcpu.error = Some("vcpu value can not be 0".into());
                        valid = false;
                    }
                }
                Err(_) => {
                    self.vcpu.error = Some("vcpu value should be a number".into());
                    valid = false;
                }
            }
        };

        if self.memory.field.value().is_empty() {
            self.memory.error = Some("Field required".into());
            valid = false;
        } else {
            match self.memory.field.value().parse::<u32>() {
                Ok(v) => {
                    if v == 0 {
                        self.memory.error = Some("Memory value can not be 0".into());
                        valid = false;
                    }
                }
                Err(_) => {
                    self.memory.error = Some("Memory value should be a number".into());
                    valid = false;
                }
            }
        };

        valid
    }

    pub fn render(&self, frame: &mut Frame, cancel_popup: bool) {
        let area = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Fill(1),
                Constraint::Length(27),
                Constraint::Fill(1),
            ])
            .split(frame.area())[1];

        let area = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Fill(1),
                Constraint::Length(85),
                Constraint::Fill(1),
            ])
            .split(area)[1];

        frame.render_widget(Clear, area);

        frame.render_widget(
            Block::new()
                .title(unsafe { if ASCII { " New VM " } else { " New VM 󰏖  " } })
                .title_alignment(ratatui::layout::HorizontalAlignment::Center)
                .borders(Borders::all())
                .border_type(if cancel_popup {
                    BorderType::default()
                } else {
                    BorderType::Thick
                })
                .border_style(Style::default().yellow()),
            area,
        );

        let area = area.inner(Margin {
            horizontal: 3,
            vertical: 3,
        });

        let area = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Fill(1),
                Constraint::Length(90),
                Constraint::Fill(1),
            ])
            .flex(ratatui::layout::Flex::Center)
            .split(area)[1];

        let (
            name_block,
            os_block,
            release_block,
            cpu_block,
            memory_block,
            username_block,
            password_block,
        ) = {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                    Constraint::Length(3),
                ])
                .split(area);

            (
                chunks[0], chunks[1], chunks[2], chunks[3], chunks[4], chunks[5], chunks[6],
            )
        };

        let name = vec![
            Line::from(vec![
                {
                    if self.section == Section::Name {
                        Span::from("> Name   ").bold()
                    } else {
                        Span::from("  Name   ")
                    }
                },
                Span::from(" ".repeat(5)),
                Span::from({
                    let original_length = self.name.field.to_string().len();
                    let target_length = 65_usize;

                    self.name
                        .field
                        .to_string()
                        .chars()
                        .chain(std::iter::repeat_n(
                            ' ',
                            target_length.saturating_sub(original_length),
                        ))
                        .collect::<String>()
                })
                .on_dark_gray(),
            ]),
            Line::from(vec![
                Span::from(" ".repeat(14)),
                Span::from(self.name.clone().error.unwrap_or("".to_string())).red(),
            ]),
        ];

        let os = Line::from(vec![
            {
                if self.section == Section::Os {
                    Span::from("> OS     ").bold()
                } else {
                    Span::from("  OS     ")
                }
            },
            Span::from(" ".repeat(5)),
            Span::from(format!("< {} >", self.os)),
        ]);

        let release = Line::from(vec![
            {
                if self.section == Section::Release {
                    Span::from("> Release").bold()
                } else {
                    Span::from("  Release")
                }
            },
            Span::from(" ".repeat(5)),
            Span::from({
                match self.os {
                    Os::Ubuntu(_) => format!(
                        "< {} - {} >",
                        self.ubuntu_release,
                        self.ubuntu_release.get_version_number()
                    ),
                    Os::Debian(_) => {
                        format!(
                            "< {} - {} >",
                            self.debian_release,
                            self.debian_release.get_version_number(),
                        )
                    }
                    Os::Freebsd(_) => {
                        format!("< {} >", self.freebsd_release,)
                    }
                    _ => "-".to_string(),
                }
            }),
        ]);

        let cpu = vec![
            Line::from(vec![
                {
                    if self.section == Section::Cpu {
                        Span::from("> vCPU  ").bold()
                    } else {
                        Span::from("  vCPU  ")
                    }
                },
                Span::from(" ".repeat(6)),
                Span::from({
                    let original_length = self.vcpu.field.to_string().len();
                    let target_length = 65_usize;

                    self.vcpu
                        .field
                        .to_string()
                        .chars()
                        .chain(std::iter::repeat_n(
                            ' ',
                            target_length.saturating_sub(original_length),
                        ))
                        .collect::<String>()
                })
                .on_dark_gray(),
            ]),
            Line::from(vec![
                Span::from(" ".repeat(14)),
                Span::from(self.vcpu.clone().error.unwrap_or("".to_string())).red(),
            ]),
        ];

        let memory = vec![
            Line::from(vec![
                {
                    if self.section == Section::Memory {
                        Span::from("> Memory").bold()
                    } else {
                        Span::from("  Memory")
                    }
                },
                Span::from(" ".repeat(6)),
                Span::from({
                    let original_length = self.memory.field.to_string().len();
                    let target_length = 62_usize;

                    self.memory
                        .field
                        .to_string()
                        .chars()
                        .chain(std::iter::repeat_n(
                            ' ',
                            target_length.saturating_sub(original_length),
                        ))
                        .collect::<String>()
                })
                .on_dark_gray(),
                Span::from(" MB"),
            ]),
            Line::from(vec![
                Span::from(" ".repeat(14)),
                Span::from(self.memory.clone().error.unwrap_or("".to_string())).red(),
            ]),
        ];

        let username = vec![
            Line::from(vec![
                {
                    if self.section == Section::Username {
                        Span::from("> Username").bold()
                    } else {
                        Span::from("  Username")
                    }
                },
                Span::from(" ".repeat(4)),
                Span::from({
                    let original_length = self.username.field.to_string().len();
                    let target_length = 65_usize;

                    self.username
                        .field
                        .to_string()
                        .chars()
                        .chain(std::iter::repeat_n(
                            ' ',
                            target_length.saturating_sub(original_length),
                        ))
                        .collect::<String>()
                })
                .on_dark_gray(),
            ]),
            Line::from(vec![
                Span::from(" ".repeat(14)),
                Span::from(self.username.clone().error.unwrap_or("".to_string())).red(),
            ]),
        ];

        let password = vec![
            Line::from(vec![
                {
                    if self.section == Section::Password {
                        Span::from("> Password").bold()
                    } else {
                        Span::from("  Password")
                    }
                },
                Span::from(" ".repeat(4)),
                Span::from({
                    let original_length = self.password.field.to_string().len();
                    let target_length = 65_usize;

                    self.password
                        .field
                        .to_string()
                        .chars()
                        .chain(std::iter::repeat_n(
                            ' ',
                            target_length.saturating_sub(original_length),
                        ))
                        .collect::<String>()
                })
                .on_dark_gray(),
            ]),
            Line::from(vec![
                Span::from(" ".repeat(14)),
                Span::from(self.password.clone().error.unwrap_or("".to_string())).red(),
            ]),
        ];

        frame.render_widget(Text::from(name), name_block);
        frame.render_widget(os, os_block);
        frame.render_widget(release, release_block);
        frame.render_widget(Text::from(cpu), cpu_block);
        frame.render_widget(Text::from(memory), memory_block);
        frame.render_widget(Text::from(username), username_block);
        frame.render_widget(Text::from(password), password_block);

        // FIX: cursor shows on the confirmation popup
        if !cancel_popup {
            match self.section {
                Section::Name if self.name.field.visual_cursor() < 65 => {
                    let x = area.x + self.name.field.visual_cursor() as u16 + 14;
                    let y = area.y;
                    frame.set_cursor_position((x, y));
                }
                Section::Cpu if self.vcpu.field.visual_cursor() < 50 => {
                    let x = area.x + self.vcpu.field.visual_cursor() as u16 + 14;
                    let y = area.y + 9;
                    frame.set_cursor_position((x, y));
                }
                Section::Memory if self.memory.field.visual_cursor() < 50 => {
                    let x = area.x + self.memory.field.visual_cursor() as u16 + 14;
                    let y = area.y + 12;
                    frame.set_cursor_position((x, y));
                }
                Section::Username if self.username.field.visual_cursor() < 50 => {
                    let x = area.x + self.username.field.visual_cursor() as u16 + 14;
                    let y = area.y + 15;
                    frame.set_cursor_position((x, y));
                }
                Section::Password if self.password.field.visual_cursor() < 50 => {
                    let x = area.x + self.password.field.visual_cursor() as u16 + 14;
                    let y = area.y + 18;
                    frame.set_cursor_position((x, y));
                }
                _ => {}
            }
        }
    }

    pub fn help(&self) -> Vec<Line<'static>> {
        vec![Line::from(vec![
            Span::from("↑").bold(),
            Span::from("  Up"),
            Span::from(" | "),
            Span::from("↓").bold(),
            Span::from("  Down"),
            Span::from(" | "),
            Span::from("h,←").bold(),
            Span::from("  Left"),
            Span::from(" | "),
            Span::from("l,→").bold(),
            Span::from("  Right"),
            Span::from(" | "),
            Span::from("Tab").bold(),
            Span::from(" Nav"),
            Span::from(" | "),
            Span::from("Esc").bold(),
            Span::from(" Cancel"),
            Span::from(" | "),
            Span::from("Enter").bold(),
            Span::from(" Create"),
        ])]
    }
}
