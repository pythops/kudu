pub mod debian;
pub mod freebsd;
pub mod ubuntu;

use debian::DebianRelease;
use ubuntu::UbuntuRelease;

use std::{
    fmt::Display,
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::Sender,
    time::{Duration, Instant},
};

use anyhow::Result;
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};

use crate::{
    ASCII, Arch,
    event::{DownloadEvent, Event},
    get_kudu_data_dir,
    vm::VmId,
};

#[derive(Debug, Clone, PartialEq, Copy, Deserialize, Serialize)]
#[non_exhaustive]
pub enum Os {
    ArchLinux,
    Debian(DebianRelease),
    Ubuntu(UbuntuRelease),
    Freebsd(freebsd::FreebsdRelease),
}

impl Display for Os {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Os::ArchLinux => unsafe {
                if ASCII {
                    write!(f, "Arch Linux (btw)")
                } else {
                    write!(f, "Arch Linux (btw) 󰣇 ")
                }
            },
            Os::Debian(_) => unsafe {
                if ASCII {
                    write!(f, "Debian")
                } else {
                    write!(f, "Debian  ")
                }
            },
            Os::Ubuntu(_) => unsafe {
                if ASCII {
                    write!(f, "Ubuntu")
                } else {
                    write!(f, "Ubuntu  ")
                }
            },
            Os::Freebsd(_) => unsafe {
                if ASCII {
                    write!(f, "FreeBSD")
                } else {
                    write!(f, "FreeBSD  ")
                }
            },
        }
    }
}

impl Default for Os {
    fn default() -> Self {
        Os::Debian(DebianRelease::Trixie)
    }
}

impl Os {
    pub fn get_file_path(&self, arch: Arch) -> PathBuf {
        let mut path = get_kudu_data_dir().join("storage");

        match self {
            Os::Debian(release) => {
                path.push(format!(
                    "debian-{}-{}.qcow2",
                    release.to_string().to_lowercase(),
                    arch.to_string().to_lowercase()
                ));
            }
            Os::Ubuntu(release) => {
                path.push(format!(
                    "ubuntu-{}-{}.qcow2",
                    release.to_string().to_lowercase(),
                    arch.to_string().to_lowercase()
                ));
            }
            Os::Freebsd(release) => {
                path.push(format!(
                    "freebsd-{}-{}.qcow2",
                    release.to_string().to_lowercase(),
                    arch.to_string().to_lowercase()
                ));
            }
            Os::ArchLinux => {
                path.push("arch.qcow2");
            }
        }

        path
    }
    pub fn download(&self, arch: Arch, sender: Sender<Event>, id: VmId) -> Result<()> {
        let mut path = self.get_file_path(arch);

        let url = match self {
            Os::Debian(release) => release.get_url(arch),
            Os::Ubuntu(release) => release.get_url(arch),
            Os::Freebsd(release) => release.get_url(arch)?,
            Os::ArchLinux => {
                "https://geo.mirror.pkgbuild.com/images/latest/Arch-Linux-x86_64-cloudimg.qcow2"
                    .to_string()
            }
        };

        if !path.exists() {
            let client = Client::new();
            let mut response = client.get(url).send()?.error_for_status()?;

            let file_size: usize = response
                .headers()
                .get(reqwest::header::CONTENT_LENGTH)
                .and_then(|len| len.to_str().ok())
                .and_then(|len| len.parse().ok())
                .filter(|&size| size > 0)
                .ok_or(anyhow::anyhow!("Content-Length is missing or zero"))?;

            let mut content = Vec::new();
            let mut buffer = [0; 4096];

            let mut start = Instant::now();

            loop {
                match response.read(&mut buffer) {
                    Ok(n) => {
                        if !content.is_empty() && n == 0 {
                            let file_name = path.file_name().unwrap().to_str().unwrap();

                            if let Os::Freebsd(_) = self {
                                path.set_file_name(format!("{file_name}.xz"));
                            };

                            fs::write(&path, content)?;

                            if let Os::Freebsd(_) = self {
                                let mut command = Command::new("xz");
                                command.arg("--decompress").arg(path);
                                command
                                    .stdout(Stdio::null())
                                    .stderr(Stdio::piped())
                                    .output()?;
                            }

                            let _ =
                                sender.send(Event::Download((id, DownloadEvent::Progress(100u8))));
                            break;
                        }

                        content.extend_from_slice(&buffer[0..n]);

                        let now = Instant::now();
                        let diff = now.duration_since(start);

                        if diff >= Duration::from_secs(1) {
                            if let Some(rate) = (content.len() * 100).checked_div(file_size) {
                                let rate = rate as u8;
                                let _ = sender
                                    .send(Event::Download((id, DownloadEvent::Progress(rate))));
                            }

                            start = now;
                        }
                    }
                    Err(e) => {
                        return Err(anyhow::anyhow!(e));
                    }
                }
            }
        }

        Ok(())
    }

    pub fn is_available(&self, arch: Arch) -> bool {
        let path = self.get_file_path(arch);
        path.exists()
    }

    pub fn get_from_os_release() -> Result<Option<String>> {
        let os_release_path = Path::new("/etc/os-release");

        if os_release_path.exists() {
            let content = fs::read_to_string(os_release_path)?;
            let id_like_exists = content
                .lines()
                .into_iter()
                .any(|line| line.starts_with("ID_LIKE"));

            if id_like_exists {
                for line in content.lines() {
                    if line.starts_with("ID_LIKE")
                        && let Some((_, os)) = line.split_once('=')
                    {
                        return Ok(Some(os.to_string()));
                    }
                }
            } else {
                for line in content.lines() {
                    if line.starts_with("ID")
                        && let Some((_, os)) = line.split_once('=')
                    {
                        return Ok(Some(os.to_string()));
                    }
                }
            }
        }

        Ok(None)
    }
}
