#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const ID: &str = "co.ninjutso.Configurator";
const BINARIES: [&str; 3] = ["ninjutso-cli", "ninjutso-gui", "ninjutso-tray"];

struct Fixture {
    directory: PathBuf,
    build: PathBuf,
    bin: PathBuf,
    data: PathBuf,
    config: PathBuf,
}

impl Fixture {
    fn new(bin_name: &str) -> Self {
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let directory = std::env::temp_dir().join(format!(
            "ninjutso install {} {} {}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            SERIAL.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&directory).unwrap();
        let fixture = Self {
            build: directory.join("build output"),
            bin: directory.join(bin_name),
            data: directory.join("xdg data"),
            config: directory.join("xdg config"),
            directory,
        };
        fs::create_dir(&fixture.build).unwrap();
        fs::copy(
            env!("CARGO_BIN_EXE_ninjutso-cli"),
            fixture.build.join("ninjutso-cli"),
        )
        .unwrap();
        for binary in ["ninjutso-gui", "ninjutso-tray"] {
            let marker = fixture.directory.join(format!("{binary}-launched"));
            let quoted = marker.to_str().unwrap().replace('\'', "'\"'\"'");
            let path = fixture.build.join(binary);
            fs::write(
                &path,
                format!("#!/bin/sh\nprintf 'launched\\n' > '{quoted}'\n"),
            )
            .unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        fixture
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new("bash")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("install-desktop"))
            .args(args)
            .env("NINJUTSO_BUILD_DIR", &self.build)
            .env("NINJUTSO_BIN_DIR", &self.bin)
            .env("XDG_DATA_HOME", &self.data)
            .env("XDG_CONFIG_HOME", &self.config)
            .output()
            .unwrap()
    }

    fn success(&self, args: &[&str]) {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "installer {args:?}: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn desktop(&self) -> PathBuf {
        self.data.join(format!("applications/{ID}.desktop"))
    }
    fn icon(&self) -> PathBuf {
        self.data
            .join(format!("icons/hicolor/scalable/apps/{ID}.svg"))
    }
    fn autostart(&self) -> PathBuf {
        self.config.join(format!("autostart/{ID}.Tray.desktop"))
    }

    fn installed(&self) {
        for binary in BINARIES {
            let installed = self.bin.join(binary);
            assert_eq!(
                fs::read(&installed).unwrap(),
                fs::read(self.build.join(binary)).unwrap()
            );
            assert_ne!(
                fs::metadata(installed).unwrap().permissions().mode() & 0o111,
                0
            );
        }
        let output = Command::new(self.bin.join("ninjutso-cli"))
            .arg("--help")
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).contains("status"));
        assert_eq!(
            fs::read(self.icon()).unwrap(),
            fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("{ID}.svg"))).unwrap()
        );
        validate(&self.desktop());
    }

    fn old_autostart(&self, exec: &str) {
        let path = self.autostart();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            path,
            format!("[Desktop Entry]\nType=Application\nName=Ninjutso Battery Tray\nExec={exec}\n"),
        )
        .unwrap();
    }

    fn expected_poll(&self, minutes: &str) {
        let text = fs::read_to_string(self.autostart()).unwrap();
        let exec = text.lines().find(|line| line.starts_with("Exec=")).unwrap();
        assert!(
            exec.ends_with(&format!(" --poll {minutes}")),
            "incorrect autostart interval: {exec}"
        );
        assert!(exec.starts_with("Exec=\""), "unquoted tray path: {exec}");
        assert!(!exec.contains("/old checkout/"));
        validate(&self.autostart());
    }

    fn snapshot(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn visit(path: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
            if !path.exists() {
                return;
            }
            files.insert(path.to_owned(), Vec::new());
            for item in fs::read_dir(path).unwrap() {
                let path = item.unwrap().path();
                if path.is_dir() {
                    visit(&path, files);
                } else {
                    files.insert(path.clone(), fs::read(path).unwrap());
                }
            }
        }
        let mut files = BTreeMap::new();
        for path in [&self.bin, &self.data, &self.config] {
            visit(path, &mut files);
        }
        files
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.directory).unwrap();
    }
}

fn validate(path: &Path) {
    let result = Command::new("desktop-file-validate")
        .arg(path)
        .output()
        .expect("desktop-file-validate is required for installer tests");
    assert!(
        result.status.success(),
        "invalid desktop file {}: {}{}",
        path.display(),
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn install_enable_disable_and_uninstall_only_owned_files() {
    let fixture = Fixture::new("user bin");
    fixture.success(&[]);
    fixture.installed();
    assert!(!fixture.autostart().exists());
    let exec = fs::read_to_string(fixture.desktop()).unwrap();
    assert!(exec
        .lines()
        .any(|line| line == format!("Exec=\"{}\"", fixture.bin.join("ninjutso-gui").display())));
    let sentinels = [
        fixture.bin.join("unrelated-tool"),
        fixture.desktop().with_file_name("unrelated.desktop"),
        fixture.icon().with_file_name("unrelated.svg"),
        fixture.autostart().with_file_name("unrelated.desktop"),
    ];
    for path in &sentinels {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "keep me").unwrap();
    }
    fixture.success(&["--autostart"]);
    fixture.expected_poll("10");
    for minutes in ["1", "1440", "27"] {
        fixture.success(&["--autostart", minutes]);
        fixture.expected_poll(minutes);
    }
    let mut before = fixture.snapshot();
    before.remove(&fixture.autostart());
    fixture.success(&["--no-autostart"]);
    assert_eq!(
        fixture.snapshot(),
        before,
        "disabling autostart changed other installed files"
    );
    fixture.success(&["--autostart", "13"]);
    fixture.success(&["--uninstall"]);
    for binary in BINARIES {
        assert!(!fixture.bin.join(binary).exists());
    }
    for path in [fixture.desktop(), fixture.icon(), fixture.autostart()] {
        assert!(!path.exists());
    }
    for path in sentinels {
        assert_eq!(fs::read_to_string(path).unwrap(), "keep me");
    }
    fixture.success(&["--uninstall"]);
}

#[test]
fn reinstall_rewrites_autostart_and_preserves_only_valid_poll_values() {
    let fixture = Fixture::new("user bin");
    for (old, expected) in [
        ("23", "23"),
        ("1", "1"),
        ("1440", "1440"),
        ("0", "10"),
        ("-1", "10"),
        ("1.5", "10"),
        ("1441", "10"),
        ("invalid", "10"),
    ] {
        fixture.old_autostart(&format!("\"/old checkout/ninjutso-tray\" --poll {old}"));
        fixture.success(&[]);
        fixture.expected_poll(expected);
    }
    fixture.old_autostart("\"/old checkout/ninjutso-tray\"");
    fixture.success(&[]);
    fixture.expected_poll("10");
}

#[test]
fn invalid_arguments_and_missing_builds_fail_before_mutation() {
    let fixture = Fixture::new("user bin");
    let invalid: &[&[&str]] = &[
        &["--unknown"],
        &["unexpected"],
        &["--uninstall", "extra"],
        &["--no-autostart", "extra"],
        &["--autostart", "10", "extra"],
        &["--autostart", "0"],
        &["--autostart", "-1"],
        &["--autostart", "1.5"],
        &["--autostart", "1441"],
        &["--autostart", ""],
        &["--autostart", "1e1"],
        &["--autostart", "0x10"],
        &["--autostart", "+10"],
        &["--autostart", " 10 "],
        &["--autostart", "999999999999999999999999999"],
    ];
    for args in invalid {
        let result = fixture.run(args);
        assert!(
            !result.status.success(),
            "accepted invalid arguments: {args:?}"
        );
        assert!(
            fixture.snapshot().is_empty(),
            "invalid arguments mutated destination: {args:?}"
        );
    }
    fixture.success(&["--autostart", "19"]);
    let installed = fixture.snapshot();
    for args in invalid {
        assert!(
            !fixture.run(args).status.success(),
            "accepted invalid arguments: {args:?}"
        );
        assert_eq!(
            fixture.snapshot(),
            installed,
            "invalid arguments changed existing installation: {args:?}"
        );
    }
    for binary in BINARIES {
        let path = fixture.build.join(binary);
        let hidden = path.with_extension("missing");
        fs::rename(&path, &hidden).unwrap();
        for args in [&[][..], &["--autostart", "20"][..]] {
            assert!(
                !fixture.run(args).status.success(),
                "accepted missing build: {binary}"
            );
            assert_eq!(
                fixture.snapshot(),
                installed,
                "missing build changed installation: {binary}"
            );
        }
        fs::rename(hidden, path).unwrap();
    }
}

#[test]
fn desktop_exec_round_trips_reserved_characters() {
    let fixture = Fixture::new("bin with \"quotes\" $dollar \\slash `backtick`");
    fixture.success(&["--autostart", "17"]);
    fixture.installed();
    fixture.expected_poll("17");
    for (desktop, binary) in [
        (fixture.desktop(), "ninjutso-gui"),
        (fixture.autostart(), "ninjutso-tray"),
    ] {
        // GLib's own launcher, so the escaping is judged by a real reader.
        let launched = Command::new("gio")
            .arg("launch")
            .arg(&desktop)
            .output()
            .expect("the gio command ships with GLib");
        assert!(
            launched.status.success(),
            "GLib rejected {}: {}",
            fs::read_to_string(&desktop).unwrap(),
            String::from_utf8_lossy(&launched.stderr)
        );
        let marker = fixture.directory.join(format!("{binary}-launched"));
        let deadline = Instant::now() + Duration::from_secs(3);
        while !marker.exists() {
            assert!(
                Instant::now() < deadline,
                "desktop entry launched wrong path: {}",
                desktop.display()
            );
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(fs::read_to_string(marker).unwrap(), "launched\n");
    }
}

#[test]
fn help_prints_usage_and_installs_nothing() {
    let fixture = Fixture::new("user bin");
    for flag in ["--help", "-h"] {
        let output = fixture.run(&[flag]);
        assert!(output.status.success());
        assert!(String::from_utf8_lossy(&output.stdout).starts_with("Usage: install-desktop"));
        assert!(fixture.snapshot().is_empty());
    }
}

#[test]
fn percent_in_binary_directory_is_rejected_before_mutation() {
    let fixture = Fixture::new("bin %percent");
    for args in [&[][..], &["--autostart", "17"][..]] {
        let output = fixture.run(args);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("cannot contain %"));
        assert!(fixture.snapshot().is_empty());
    }
}
