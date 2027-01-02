//! Bounded file operations for the lyrics worker.
use super::{Lyrics, MAX_OFFSET};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const LIMIT: u64 = 1024 * 1024;
const HEADER: &str = "Hibiki LRC adjustment v1\n";

pub struct Document {
    pub lyrics: Lyrics,
    pub path: PathBuf,
    pub adjustment: i64,
    pub saved: i64,
}

fn read(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("Select a regular file"));
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::other("File exceeds the size limit"));
    }
    Ok(bytes)
}

fn decode(bytes: &[u8]) -> Option<String> {
    if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        let (units, remainder) = bytes[2..].as_chunks::<2>();
        if !remainder.is_empty() {
            return None;
        }
        let endian = if bytes[0] == 0xff {
            u16::from_le_bytes
        } else {
            u16::from_be_bytes
        };
        let wide: Vec<_> = units.iter().copied().map(endian).collect();
        String::from_utf16(&wide).ok()
    } else {
        std::str::from_utf8(bytes).ok().map(str::to_owned)
    }
}

fn companion(path: &Path) -> PathBuf {
    let mut file = path.as_os_str().to_owned();
    file.push(".hibiki-offset");
    file.into()
}

fn saved(path: &Path) -> io::Result<Option<i64>> {
    let data = match read(path, 64) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err),
    };
    std::str::from_utf8(&data)
        .ok()
        .and_then(|text| text.strip_prefix(HEADER))
        .and_then(|n| n.trim().parse::<i64>().ok())
        .filter(|v| (-MAX_OFFSET..=MAX_OFFSET).contains(v))
        .map(Some)
        .ok_or_else(|| io::Error::other("Invalid Hibiki adjustment"))
}

pub fn load(path: PathBuf) -> Result<Document, &'static str> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("lrc"))
    {
        return Err("Choose a local .lrc file");
    }
    let bytes = read(&path, LIMIT).map_err(|_| "Cannot read LRC · Check access and 1 MiB limit")?;
    let text = decode(&bytes)
        .filter(|s| !s.contains('\0'))
        .ok_or("Use UTF-8 or UTF-16 with a BOM")?;
    let lyrics = Lyrics::parse(&text)?;
    let adjustment = saved(&companion(&path))
        .map_err(|_| "Check the .hibiki-offset file")?
        .unwrap_or(0);
    Ok(Document {
        lyrics,
        path,
        adjustment,
        saved: adjustment,
    })
}

pub fn save(source: &Path, ms: i64) -> io::Result<()> {
    if !(-MAX_OFFSET..=MAX_OFFSET).contains(&ms) {
        return Err(io::Error::other("Invalid adjustment"));
    }
    let path = companion(source);
    // Reject unrecognized companion files. Never open the LRC for writing.
    let existing = saved(&path)?.is_some();
    let output = if existing {
        path.with_extension(format!("{}.tmp", std::process::id()))
    } else {
        path.clone()
    };
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&output)?;
    let result = (|| {
        writeln!(file, "{HEADER}{ms}")?;
        file.sync_all()?;
        drop(file);
        if existing {
            fs::rename(&output, &path)?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&output);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf16_only_with_a_bom_and_whole_units() {
        let text = "[00:00.10]響";
        let le: Vec<_> = std::iter::once(0xfeff)
            .chain(text.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(decode(&le).as_deref(), Some(text));
        assert_eq!(decode(&[0xfe, 0xff, 0, 65]).as_deref(), Some("A"));
        assert!(decode(&le[..le.len() - 1]).is_none());
        assert!(decode(&[0x80]).is_none());
    }

    #[test]
    fn corrections_are_per_file_and_originals_are_immutable() {
        let dir = std::env::temp_dir().join(format!("hibiki-lrc-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let one = dir.join("one.LRC");
        let two = dir.join("two.lrc");
        let source = "[offset:20]\n[00:00.50]one";
        for path in [&one, &two] {
            fs::write(path, source).unwrap();
        }
        assert_eq!(load(one.clone()).unwrap().adjustment, 0);
        save(&one, -150).unwrap();
        assert_eq!(load(one.clone()).unwrap().saved, -150);
        assert_eq!(load(two.clone()).unwrap().saved, 0);
        save(&one, 50).unwrap();
        let restored = load(one.clone()).unwrap();
        assert_eq!(restored.lyrics.at(430, restored.adjustment).current, "one");
        assert_eq!(fs::read_to_string(&one).unwrap(), source);
        fs::write(companion(&two), "unrelated").unwrap();
        assert!(save(&two, 0).is_err());
        assert_eq!(fs::read_to_string(companion(&two)).unwrap(), "unrelated");
        fs::write(&one, vec![0; LIMIT as usize + 1]).unwrap();
        assert!(load(one.clone()).is_err());
        for path in [one, two] {
            fs::remove_file(companion(&path)).unwrap();
            fs::remove_file(path).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }
}
