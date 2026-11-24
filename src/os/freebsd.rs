use anyhow::Result;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::Arch::{self};

#[derive(Debug, Default, Clone, Copy, PartialEq, strum::Display, Deserialize, Serialize)]
pub enum FreebsdRelease {
    V14,
    #[default]
    V15,
    V16,
}

impl FreebsdRelease {
    fn get_url_version(&self) -> Result<String> {
        let url = "https://download.freebsd.org/ftp/snapshots/VM-IMAGES/";
        let re = Regex::new(&format!(
            r#"^.*href="(?<version>{}\.\d-(?:STABLE|CURRENT)).*$"#,
            self.get_version_number()
        ))?;

        let response = reqwest::blocking::get(url)?.text()?;

        for line in response.lines() {
            if let Some(c) = re.captures(line) {
                return Ok(c["version"].to_string());
            }
        }

        Err(anyhow::anyhow!("Can not fetch the version"))
    }

    pub fn get_url(&self, arch: Arch) -> Result<String> {
        let version = self.get_url_version()?;

        match arch {
            Arch::X86_64 => Ok(format!(
                "https://download.freebsd.org/ftp/snapshots/VM-IMAGES/{version}/amd64/Latest/FreeBSD-{version}-amd64-BASIC-CLOUDINIT-zfs.qcow2.xz"
            )),
            Arch::Aarch64 => Ok(format!(
                "https://download.freebsd.org/ftp/snapshots/VM-IMAGES/{version}/aarch64/Latest/FreeBSD-{version}-arm64-aarch64-BASIC-CLOUDINIT-zfs.qcow2.xz"
            )),
            Arch::Riscv64 => Ok(format!(
                "https://download.freebsd.org/ftp/snapshots/VM-IMAGES/{version}/riscv64/Latest/FreeBSD-{version}-riscv-riscv64-zfs.qcow2.xz"
            )),
        }
    }

    pub fn get_version_number(&self) -> &'static str {
        match self {
            FreebsdRelease::V14 => "14",
            FreebsdRelease::V15 => "15",
            FreebsdRelease::V16 => "16",
        }
    }
}
