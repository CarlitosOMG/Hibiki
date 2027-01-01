//! Window placement uses signed physical coordinates on the Windows virtual desktop.
mod display;

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, SyncSender},
    },
    thread,
    time::Duration,
};

use winit::{dpi::PhysicalPosition, window::Window};

type Position = PhysicalPosition<i32>;

fn parse(text: &str) -> Option<Position> {
    let mut fields = text.split_whitespace();
    let x = fields.next()?.parse().ok()?;
    let y = fields.next()?.parse().ok()?;
    fields.next().is_none().then_some(Position::new(x, y))
}

fn write(path: &Path, point: Position) -> io::Result<()> {
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&temporary, format!("{} {}\n", point.x, point.y))?;
    fs::rename(temporary, path)
}

#[derive(Default)]
pub(super) struct Placement {
    last: Option<Position>,
    suspended: bool,
    writer: Option<Writer>,
}

struct Writer {
    latest: Arc<Mutex<Position>>,
    signal: SyncSender<()>,
    job: thread::JoinHandle<()>,
}

impl Placement {
    pub fn load() -> Self {
        let Some(root) = env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
        else {
            return Self::default();
        };
        let dir = root.join("Hibiki");
        let path = dir.join("player-position.txt");
        let last = fs::metadata(&path)
            .ok()
            .filter(|meta| meta.is_file() && meta.len() <= 64)
            .and_then(|_| fs::read_to_string(&path).ok())
            .and_then(|text| parse(&text));
        let latest = Arc::new(Mutex::new(Position::default()));
        let pending = latest.clone();
        let (signal, rx) = mpsc::sync_channel(1);
        let writer = thread::Builder::new()
            .name("placement".into())
            .spawn(move || {
                while rx.recv().is_ok() {
                    // A burst needs one pending wake. Disconnect flushes the last point.
                    while rx.recv_timeout(Duration::from_millis(350)).is_ok() {}
                    let point = *pending.lock().unwrap_or_else(|err| err.into_inner());
                    if let Err(error) = fs::create_dir_all(&dir).and_then(|()| write(&path, point))
                    {
                        eprintln!("Could not save player position: {error}");
                    }
                }
            });
        Self {
            last,
            suspended: false,
            writer: writer
                .map(|job| Writer {
                    latest,
                    signal,
                    job,
                })
                .ok(),
        }
    }

    pub fn restore(&mut self, window: &Window) -> io::Result<()> {
        display::install(window, self.last)?;
        self.remember(window);
        Ok(())
    }

    pub fn resized(&mut self, window: &Window) {
        // A topology change can arrive while Windows owns the minimized or maximized rect.
        let suspended = window.is_minimized() == Some(true) || window.is_maximized();
        if std::mem::replace(&mut self.suspended, suspended) && !suspended {
            display::recover(window);
            self.remember(window);
        }
    }

    pub fn remember(&mut self, window: &Window) {
        if window.is_minimized() == Some(true) || window.is_maximized() {
            return;
        }
        if let Ok(point) = window.outer_position()
            && self.last != Some(point)
        {
            self.last = Some(point);
            if let Some(writer) = &self.writer {
                *writer.latest.lock().unwrap_or_else(|err| err.into_inner()) = point;
                let _ = writer.signal.try_send(());
            }
        }
    }
}

impl Drop for Placement {
    fn drop(&mut self) {
        if let Some(writer) = self.writer.take() {
            drop(writer.signal);
            let _ = writer.job.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accept_signed_coordinates_and_reject_corrupt_records() {
        assert_eq!(parse("-1890 35\n"), Some(Position::new(-1890, 35)));
        for invalid in ["", "0", "1 two", "1 2 3", "2147483648 0", "-1.2 3"] {
            assert_eq!(parse(invalid), None);
        }
    }
}
