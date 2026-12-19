use anyhow::Result;
use std::sync::mpsc::Sender;

use ratatui::crossterm::event::{KeyCode, KeyEvent};

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Margin, Rect},
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, List, ListItem, ListState},
};

use crate::ASCII;
use crate::{
    event::Event,
    graphics, network,
    vmbuilder::{VMBuildData, access, fs, hardware, overview, port, storage},
};

#[derive(Debug, Clone, PartialEq)]
pub enum Section {
    Overview,
    Hardware,
    Storage,
    Filesystem,
    Network,
    PortForwarding,
    RemoteAccess,
    Graphics,
    Summary,
}

#[derive(Debug, Clone)]
pub struct Advanced {
    pub focused_section: Section,
    section_state: ListState,
    pub overview: overview::Overview,
    pub hardware: hardware::Hardware,
    pub storage: storage::Storage,
    pub fs: fs::FsBuilder,
    pub network: network::builder::NetworkBuilder,
    pub port_fowrwaring: port::PortForwarding,
    pub remote_access: access::RemoteAccessBuilder,
    pub graphics: graphics::GraphicsBuilder,
}

impl Default for Advanced {
    fn default() -> Self {
        Self::new()
    }
}

impl Advanced {
    pub fn new() -> Advanced {
        let network = network::builder::NetworkBuilder::new();
        let port_fowrwaring = port::PortForwarding::new(network.networks());

        Self {
            focused_section: Section::Overview,
            section_state: ListState::default().with_selected(Some(0)),
            overview: overview::Overview::new(),
            hardware: hardware::Hardware::new(),
            fs: fs::FsBuilder::new(),
            storage: storage::Storage::new(),
            network,
            port_fowrwaring,
            remote_access: access::RemoteAccessBuilder::new(),
            graphics: graphics::GraphicsBuilder::new(None),
        }
    }

    pub fn build(&mut self) -> VMBuildData {
        VMBuildData {
            boot_option: self.overview.boot_option(),
            name: self.overview.name(),
            cloudinit: self.overview.cloudinit(),
            boot_file: self.overview.boot_file(),
            vcpu: self.hardware.vcpu(),
            memory: self.hardware.memory(),
            arch: self.hardware.arch(),
            firmware: self.hardware.firmware(),
            networks: self.network.networks().take(),
            disks: self.storage.disks(),
            fs: self.fs.filesystems(),
            remote_access: self.remote_access.access(),
            graphics: self.graphics.build(),
        }
    }

    fn validate_overview_section(&mut self) -> bool {
        self.overview.validate()
    }

    fn validate_harware_section(&mut self) -> bool {
        self.hardware.validate()
    }

    fn validate_remote_access(&mut self) -> bool {
        self.remote_access.validate()
    }

    fn validate_graphics_section(&mut self) -> bool {
        self.graphics.validate()
    }

    pub fn handle_key_events(&mut self, key_event: KeyEvent, sender: Sender<Event>) -> Result<()> {
        if self.storage.new_disk_popup() {
            self.storage
                .handle_key_events(key_event, self.hardware.arch());
            return Ok(());
        }

        if self.port_fowrwaring.new_mapping_popup() {
            self.port_fowrwaring.handle_key_events(key_event);
            return Ok(());
        }

        if self.network.new_network_popup() {
            self.network.handle_key_events(key_event);
            return Ok(());
        }

        match key_event.code {
            KeyCode::Tab => match self.focused_section {
                Section::Overview => {
                    if self.validate_overview_section() {
                        self.focused_section = Section::Hardware;
                        self.hardware.refresh(self.overview.boot_option());
                    }
                }
                Section::Hardware => {
                    if self.validate_harware_section() {
                        self.focused_section = Section::Storage;
                    }
                }
                Section::Storage => self.focused_section = Section::Filesystem,
                Section::Filesystem => {
                    self.focused_section = Section::Network;
                }

                Section::Network => {
                    self.port_fowrwaring.refresh();
                    self.focused_section = Section::PortForwarding
                }
                Section::PortForwarding => self.focused_section = Section::RemoteAccess,

                Section::RemoteAccess => {
                    if self.validate_remote_access() {
                        self.focused_section = Section::Graphics;
                    }
                }
                Section::Graphics => {
                    if self.validate_graphics_section() {
                        self.focused_section = Section::Summary;
                    }
                }
                Section::Summary => {
                    self.focused_section = Section::Overview;
                }
            },
            KeyCode::BackTab => match self.focused_section {
                Section::Overview => {
                    if self.validate_overview_section() {
                        self.focused_section = Section::Summary;
                    }
                }
                Section::Hardware => {
                    if self.validate_harware_section() {
                        self.focused_section = Section::Overview;
                    }
                }
                Section::Storage => {
                    self.focused_section = Section::Hardware;
                    self.hardware.refresh(self.overview.boot_option());
                }
                Section::Filesystem => {
                    self.focused_section = Section::Storage;
                }
                Section::Network => {
                    self.port_fowrwaring.refresh();
                    self.focused_section = Section::Filesystem;
                }
                Section::PortForwarding => {
                    self.focused_section = Section::Network;
                }
                Section::RemoteAccess => {
                    if self.validate_remote_access() {
                        self.focused_section = Section::PortForwarding;
                    }
                }
                Section::Graphics => {
                    if self.validate_graphics_section() {
                        self.focused_section = Section::RemoteAccess;
                    }
                }
                Section::Summary => {
                    self.focused_section = Section::Graphics;
                }
            },
            _ => match &self.focused_section {
                Section::Overview => {
                    self.overview.handle_key_events(key_event);
                }
                Section::Hardware => {
                    self.hardware.handle_key_events(key_event);
                }
                Section::Storage => {
                    self.storage
                        .handle_key_events(key_event, self.hardware.arch());
                }
                Section::Filesystem => {
                    self.fs.handle_key_events(key_event);
                }
                Section::Network => {
                    self.network.handle_key_events(key_event);
                }
                Section::PortForwarding => {
                    self.port_fowrwaring.handle_key_events(key_event);
                }
                Section::Summary if key_event.code == KeyCode::Enter => {
                    let vm_build_data = self.build();
                    sender.send(Event::VMCreated(vm_build_data))?;
                }
                Section::RemoteAccess => {
                    self.remote_access.handle_key_events(key_event);
                }
                Section::Graphics => {
                    self.graphics.handle_key_events(key_event);
                }
                Section::Summary => {}
            },
        }

        Ok(())
    }

    fn render_header(&mut self, frame: &mut Frame, block: Rect) {
        self.section_state
            .select(Some(self.focused_section.clone() as usize));
        let sections = vec![
            ListItem::new(vec![
                Line::from(""),
                Line::from(unsafe {
                    if ASCII {
                        " Overview "
                    } else {
                        " Overview   "
                    }
                }),
                Line::from(""),
            ]),
            ListItem::new(vec![
                Line::from(""),
                Line::from(unsafe {
                    if ASCII {
                        " Hardware "
                    } else {
                        " Hardware   "
                    }
                }),
                Line::from(""),
            ]),
            ListItem::new(vec![
                Line::from(""),
                Line::from(unsafe {
                    if ASCII {
                        " Storage "
                    } else {
                        " Storage 󱛟  "
                    }
                }),
                Line::from(""),
            ]),
            ListItem::new(vec![
                Line::from(""),
                Line::from(unsafe {
                    if ASCII {
                        " Filesystem "
                    } else {
                        " Filesystem   "
                    }
                }),
                Line::from(""),
            ]),
            ListItem::new(vec![
                Line::from(""),
                Line::from(unsafe {
                    if ASCII {
                        " Network "
                    } else {
                        " Network 󰛳  "
                    }
                }),
                Line::from(""),
            ]),
            ListItem::new(vec![
                Line::from(""),
                Line::from(unsafe {
                    if ASCII {
                        " Port Forwarding "
                    } else {
                        " Port Forwarding   "
                    }
                }),
                Line::from(""),
            ]),
            ListItem::new(vec![
                Line::from(""),
                Line::from(unsafe {
                    if ASCII {
                        " Remote Access "
                    } else {
                        " Remote Access 󰢹  "
                    }
                }),
                Line::from(""),
            ]),
            ListItem::new(vec![
                Line::from(""),
                Line::from(unsafe {
                    if ASCII {
                        " Graphics "
                    } else {
                        " Graphics 󰢮  "
                    }
                }),
                Line::from(""),
            ]),
            ListItem::new(vec![
                Line::from(""),
                Line::from(unsafe {
                    if ASCII {
                        " Summary "
                    } else {
                        " Summary  󱇗  "
                    }
                }),
                Line::from(""),
            ]),
        ];

        let list = List::new(sections)
            .highlight_style(Style::default().bg(Color::Yellow).fg(Color::Black).bold());

        frame.render_stateful_widget(list, block, &mut self.section_state);
    }

    pub fn render(&mut self, frame: &mut Frame, cancel_popup: bool) {
        let area = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Fill(1),
                Constraint::Length(31),
                Constraint::Fill(1),
            ])
            .split(frame.area())[1];

        let area = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Fill(1),
                Constraint::Length(130),
                Constraint::Fill(1),
            ])
            .split(area)[1];

        frame.render_widget(Clear, area);

        frame.render_widget(
            Block::new()
                .title(unsafe { if ASCII { " New VM " } else { " New VM 󰏖  " } })
                .title_alignment(ratatui::layout::HorizontalAlignment::Center)
                .borders(Borders::all())
                .border_type(
                    if cancel_popup
                        | self.storage.new_disk_popup()
                        | self.port_fowrwaring.new_mapping_popup()
                        | self.network.new_network_popup()
                    {
                        BorderType::default()
                    } else {
                        BorderType::Thick
                    },
                )
                .border_style(Style::default().yellow()),
            area,
        );

        let area = area.inner(Margin {
            horizontal: 2,
            vertical: 2,
        });

        let (section_block, area) = {
            let chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Length(20),
                    Constraint::Fill(1),
                    Constraint::Max(100),
                ])
                .split(area);

            (chunks[0], chunks[2])
        };

        self.render_header(frame, section_block);

        match &self.focused_section {
            Section::Overview => {
                self.overview.render(frame, area, cancel_popup);
            }

            Section::Hardware => {
                self.hardware.render(frame, area, cancel_popup);
            }

            Section::Storage => {
                self.storage.render(frame, area);
            }

            Section::Filesystem => {
                self.fs.render(frame, area);
            }

            Section::Network => {
                self.network.render(frame, area);
            }

            Section::PortForwarding => {
                self.port_fowrwaring.render(frame, area);
            }

            Section::RemoteAccess => {
                self.remote_access.render(frame, area, cancel_popup);
            }

            Section::Graphics => {
                self.graphics.render(frame, area);
            }

            Section::Summary => {
                let mut items = Vec::new();

                items.extend(self.overview.summary());
                items.extend(self.hardware.summary());
                items.extend(self.storage.summary());
                items.extend(self.fs.summary());
                items.extend(self.network.summary());
                items.extend(self.port_fowrwaring.summary());
                items.extend(self.remote_access.summary());
                items.extend(self.graphics.summary());

                let list_width = items.iter().map(|item| item.width()).max().unwrap() as u16;
                let list = List::new(items);

                let area = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([
                        Constraint::Fill(1),
                        Constraint::Length(list_width),
                        Constraint::Fill(1),
                    ])
                    .flex(ratatui::layout::Flex::Center)
                    .split(area)[1];

                frame.render_widget(list, area);
            }
        }
    }

    pub fn help(&self) -> Vec<Line<'static>> {
        match self.focused_section {
            Section::Storage => {
                if self.storage.new_disk_popup() {
                    vec![Line::from(vec![
                        Span::from("k,↑").bold(),
                        Span::from(" Up"),
                        Span::from(" | "),
                        Span::from("j,↓").bold(),
                        Span::from(" Down"),
                        Span::from(" | "),
                        Span::from("h,←").bold(),
                        Span::from(" Left"),
                        Span::from(" | "),
                        Span::from("l,→").bold(),
                        Span::from(" Right"),
                        Span::from(" | "),
                        Span::from("Esc").bold(),
                        Span::from(" Cancel"),
                        Span::from(" | "),
                        Span::from("Enter").bold(),
                        Span::from(" Confirm"),
                        Span::from(" | "),
                        Span::from("Tab").bold(),
                        Span::from(" Nav"),
                    ])]
                } else {
                    vec![Line::from(vec![
                        Span::from("k,↑").bold(),
                        Span::from(" Up"),
                        Span::from(" | "),
                        Span::from("j,↓").bold(),
                        Span::from(" Down"),
                        Span::from(" | "),
                        Span::from("n").bold(),
                        Span::from(" Add"),
                        Span::from(" | "),
                        Span::from("d").bold(),
                        Span::from(" Delete"),
                        Span::from(" | "),
                        Span::from("Esc").bold(),
                        Span::from(" Cancel"),
                        Span::from(" | "),
                        Span::from("Tab").bold(),
                        Span::from(" Nav"),
                    ])]
                }
            }
            Section::Filesystem => {
                if self.fs.new_fs_popup() {
                    vec![Line::from(vec![
                        Span::from("↑").bold(),
                        Span::from(" Up"),
                        Span::from(" | "),
                        Span::from("↓").bold(),
                        Span::from(" Down"),
                        Span::from(" | "),
                        Span::from("h,←").bold(),
                        Span::from(" Left"),
                        Span::from(" | "),
                        Span::from("l,→").bold(),
                        Span::from(" Right"),
                        Span::from(" | "),
                        Span::from("Esc").bold(),
                        Span::from(" Cancel"),
                        Span::from(" | "),
                        Span::from("Enter").bold(),
                        Span::from(" Confirm"),
                        Span::from(" | "),
                        Span::from("Tab").bold(),
                        Span::from(" Nav"),
                    ])]
                } else {
                    vec![Line::from(vec![
                        Span::from("k,↑").bold(),
                        Span::from(" Up"),
                        Span::from(" | "),
                        Span::from("j,↓").bold(),
                        Span::from(" Down"),
                        Span::from(" | "),
                        Span::from("n").bold(),
                        Span::from(" Add"),
                        Span::from(" | "),
                        Span::from("d").bold(),
                        Span::from(" Delete"),
                        Span::from(" | "),
                        Span::from("Esc").bold(),
                        Span::from(" Cancel"),
                        Span::from(" | "),
                        Span::from("Tab").bold(),
                        Span::from(" Nav"),
                    ])]
                }
            }
            Section::PortForwarding => {
                if self.port_fowrwaring.new_mapping_popup() {
                    vec![Line::from(vec![
                        Span::from("k,↑").bold(),
                        Span::from(" Up"),
                        Span::from(" | "),
                        Span::from("j,↓").bold(),
                        Span::from(" Down"),
                        Span::from(" | "),
                        Span::from("h,←").bold(),
                        Span::from(" Left"),
                        Span::from(" | "),
                        Span::from("l,→").bold(),
                        Span::from(" Right"),
                        Span::from(" | "),
                        Span::from("Esc").bold(),
                        Span::from(" Cancel"),
                        Span::from(" | "),
                        Span::from("Enter").bold(),
                        Span::from(" Confirm"),
                        Span::from(" | "),
                        Span::from("Tab").bold(),
                        Span::from(" Nav"),
                    ])]
                } else {
                    vec![Line::from(vec![
                        Span::from("k,↑").bold(),
                        Span::from(" Up"),
                        Span::from(" | "),
                        Span::from("j,↓").bold(),
                        Span::from(" Down"),
                        Span::from(" | "),
                        Span::from("n").bold(),
                        Span::from(" Add"),
                        Span::from(" | "),
                        Span::from("d").bold(),
                        Span::from(" Delete"),
                        Span::from(" | "),
                        Span::from("Esc").bold(),
                        Span::from(" Cancel"),
                        Span::from(" | "),
                        Span::from("Tab").bold(),
                        Span::from(" Nav"),
                    ])]
                }
            }
            Section::Graphics => {
                vec![Line::from(vec![Span::from("⇄").bold(), Span::from(" Nav")])]
            }
            Section::Summary => {
                vec![Line::from(vec![
                    Span::from("Esc").bold(),
                    Span::from(" Cancel"),
                    Span::from(" | "),
                    Span::from("Enter").bold(),
                    Span::from(" Create"),
                    Span::from(" | "),
                    Span::from("Tab").bold(),
                    Span::from(" Nav"),
                ])]
            }
            Section::Network => {
                if self.network.new_network_popup() {
                    vec![Line::from(vec![
                        Span::from("k,↑").bold(),
                        Span::from(" Up"),
                        Span::from(" | "),
                        Span::from("j,↓").bold(),
                        Span::from(" Down"),
                        Span::from(" | "),
                        Span::from("h,←").bold(),
                        Span::from(" Left"),
                        Span::from(" | "),
                        Span::from("l,→").bold(),
                        Span::from(" Right"),
                        Span::from(" | "),
                        Span::from("Esc").bold(),
                        Span::from(" Cancel"),
                        Span::from(" | "),
                        Span::from("Enter").bold(),
                        Span::from(" Confirm"),
                        Span::from(" | "),
                        Span::from("Tab").bold(),
                        Span::from(" Nav"),
                    ])]
                } else {
                    vec![Line::from(vec![
                        Span::from("k,↑").bold(),
                        Span::from(" Up"),
                        Span::from(" | "),
                        Span::from("j,↓").bold(),
                        Span::from(" Down"),
                        Span::from(" | "),
                        Span::from("n").bold(),
                        Span::from(" Add"),
                        Span::from(" | "),
                        Span::from("d").bold(),
                        Span::from(" Delete"),
                        Span::from(" | "),
                        Span::from("Esc").bold(),
                        Span::from(" Cancel"),
                        Span::from(" | "),
                        Span::from("Tab").bold(),
                        Span::from(" Nav"),
                    ])]
                }
            }
            _ => {
                vec![Line::from(vec![
                    Span::from("↑").bold(),
                    Span::from(" Up"),
                    Span::from(" | "),
                    Span::from("↓").bold(),
                    Span::from(" Down"),
                    Span::from(" | "),
                    Span::from("h,←").bold(),
                    Span::from("  Left"),
                    Span::from(" | "),
                    Span::from("l,→").bold(),
                    Span::from("  Right"),
                    Span::from(" | "),
                    Span::from("Esc").bold(),
                    Span::from(" Cancel"),
                    Span::from(" | "),
                    Span::from("Tab").bold(),
                    Span::from(" Nav"),
                ])]
            }
        }
    }
}
