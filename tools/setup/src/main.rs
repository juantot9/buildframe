//! `cargo setup`: gets the OpenTUI library that `bframe` is built with into `vendor/`. It is OpenTUI's own
//! release, 14 to 17 MB, checked against the digest below. A new version needs new digests and the same
//! version in `crates/app/Cargo.toml`.

use sha2::{Digest, Sha256};
use std::path::Path;
use std::process::{Command, ExitCode};

const VERSION: &str = "0.9.19";

/// The archive for this system, and its SHA-256.
fn archive() -> Option<(&'static str, &'static str)> {
    let musl = cfg!(target_env = "musl");
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => ("darwin-arm64", "101f670350c17bce1d6c286feb1ea6cc3ca537527bb0673b08755f272bebdf7b"),
        ("macos", "x86_64") => ("darwin-x64", "5fccf3c7533cab4bf767ec4e581bac7a16d69668a495115737998c6212fc92eb"),
        ("linux", "aarch64") if musl => {
            ("linux-arm64-musl", "1d7402526c4202902f516414aa2403ddc9c2ec985e1edad9becbdca6aabf0f5e")
        }
        ("linux", "aarch64") => ("linux-arm64", "947a01c6e9766e9754fffa0b200dac11f1f0646919c6c03aa0dd65d329c238d4"),
        ("linux", "x86_64") if musl => {
            ("linux-x64-musl", "99246c5c80504d0ae65e3a8af0d41870ecf452697152ac3cc83241a5c8907297")
        }
        ("linux", "x86_64") => ("linux-x64", "0605fc5730ecfbd6a115ae339e1a149c03f6f65df0e3b47304d502f3110d90f3"),
        ("windows", "aarch64") => ("windows-arm64", "fc9c523f540d125b34532c6b1bc41c098f114856f05d9cea32b0061ec2c3ae0c"),
        ("windows", "x86_64") => ("windows-x64", "07b6d9e8dc90f798d020109f4588eb78dad4883f88020e159c0560580fa835b0"),
        _ => return None,
    })
}

fn call(program: &str, args: &[&str]) -> Result<(), String> {
    match Command::new(program).args(args).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{program} failed: {status}")),
        Err(why) => Err(format!("{program} is needed, and could not start: {why}")),
    }
}

fn unpack(zip: &str, into: &str) -> Result<(), String> {
    match std::env::consts::OS {
        // Linux's tar does not read zip files; the others' does.
        "linux" => call("unzip", &["-q", zip, "-d", into]),
        // By its path, because Git for Windows may put Linux's tar first.
        "windows" => {
            let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
            call(&format!(r"{windows}\System32\tar.exe"), &["-xf", zip, "-C", into])
        }
        _ => call("tar", &["-xf", zip, "-C", into]),
    }
}

fn setup() -> Result<(), String> {
    let said = |why: std::io::Error| why.to_string();
    let (system, digest) = archive().ok_or("OpenTUI has no library for this system.")?;
    let vendor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor");
    let (library, stamp) = (vendor.join("opentui-native"), format!("{VERSION} {system}"));
    if std::fs::read_to_string(library.join("VERSION")).is_ok_and(|known| known == stamp) {
        println!("OpenTUI {stamp} is already in vendor/opentui-native.");
        return Ok(());
    }
    // Made aside and moved into place, so half a download is never taken for the library.
    let new = vendor.join("new");
    if new.exists() {
        std::fs::remove_dir_all(&new).map_err(said)?;
    }
    std::fs::create_dir_all(new.join("library")).map_err(said)?;
    let zip = new.join("library.zip");
    let (zip_at, into) = (zip.to_string_lossy(), new.join("library"));
    let url = format!(
        "https://github.com/anomalyco/opentui/releases/download/v{VERSION}/opentui-native-v{VERSION}-{system}.zip"
    );
    println!("Getting OpenTUI {stamp}");
    call("curl", &["--fail", "--location", "--silent", "--show-error", "--retry", "3", "--output", &zip_at, &url])?;
    let found: String =
        Sha256::digest(std::fs::read(&zip).map_err(said)?).iter().map(|byte| format!("{byte:02x}")).collect();
    if found != digest {
        return Err(format!("{url} is not the file it should be: its SHA-256 is {found}, not {digest}."));
    }
    unpack(&zip_at, &into.to_string_lossy())?;
    std::fs::write(into.join("VERSION"), stamp).map_err(said)?;
    if library.exists() {
        std::fs::remove_dir_all(&library).map_err(said)?;
    }
    std::fs::rename(&into, &library).map_err(said)?;
    std::fs::remove_dir_all(&new).map_err(said)
}

fn main() -> ExitCode {
    match setup() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
