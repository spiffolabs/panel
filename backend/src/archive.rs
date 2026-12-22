use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Component, Path};

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ArchiveError {
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    #[error("unsafe archive entry: {0}")]
    Unsafe(String),
    #[error("unsupported compression: {0}")]
    Compression(String),
}

/// Create an uncompressed tar of `src` stored under `prefix`.
pub fn create_dir_tar(src: &Path, prefix: &str, dest: &Path) -> Result<(), ArchiveError> {
    if !src.is_dir() {
        return Err(ArchiveError::Unsafe(format!(
            "source directory does not exist: {}",
            src.display()
        )));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = File::create(dest)?;
    let mut builder = tar::Builder::new(file);
    builder.follow_symlinks(false);
    builder.append_dir_all(prefix, src)?;
    builder.finish()?;
    Ok(())
}

/// Extract a tar into `dest`, only accepting regular files/directories below
/// `required_prefix` (usually "Zomboid"). Symlinks and links are ignored.
pub fn extract_tar_safe(
    tar_path: &Path,
    dest: &Path,
    required_prefix: Option<&str>,
) -> Result<usize, ArchiveError> {
    std::fs::create_dir_all(dest)?;
    let file = File::open(tar_path)?;
    let mut archive = tar::Archive::new(file);
    let mut count = 0usize;
    let mut total = 0u64;
    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.to_path_buf();
        validate_relative(&path, required_prefix)?;
        let entry_type = entry.header().entry_type();
        if !(entry_type.is_file() || entry_type.is_dir()) {
            return Err(ArchiveError::Unsafe(format!(
                "links and special files are not allowed in backups: {}",
                path.display()
            )));
        }
        total = total.saturating_add(entry.size());
        if total > 100 * 1024 * 1024 * 1024 {
            return Err(ArchiveError::Unsafe("archive is too large".to_string()));
        }
        if entry_type.is_dir() {
            std::fs::create_dir_all(dest.join(&path))?;
        } else if entry_type.is_file() {
            entry.unpack_in(dest)?;
            count += 1;
        }
        if count > 500_000 {
            return Err(ArchiveError::Unsafe(
                "too many files in archive".to_string(),
            ));
        }
    }
    Ok(count)
}

/// Check every entry of a tar before importing it.
pub fn validate_tar(tar_path: &Path, required_prefix: Option<&str>) -> Result<(), ArchiveError> {
    let file = File::open(tar_path)?;
    let mut archive = tar::Archive::new(file);
    for entry in archive.entries()? {
        let entry = entry?;
        let path = entry.path()?.to_path_buf();
        validate_relative(&path, required_prefix)?;
        let entry_type = entry.header().entry_type();
        if !(entry_type.is_file() || entry_type.is_dir()) {
            return Err(ArchiveError::Unsafe(format!(
                "links and special files are not allowed in backups: {}",
                path.display()
            )));
        }
    }
    Ok(())
}

fn validate_relative(path: &Path, required_prefix: Option<&str>) -> Result<(), ArchiveError> {
    if path.as_os_str().is_empty() {
        return Err(ArchiveError::Unsafe("empty path".to_string()));
    }
    let mut first: Option<String> = None;
    for component in path.components() {
        match component {
            Component::Normal(part) => {
                if first.is_none() {
                    first = Some(part.to_string_lossy().to_string());
                }
            }
            _ => {
                return Err(ArchiveError::Unsafe(format!(
                    "path traversal in archive: {}",
                    path.display()
                )))
            }
        }
    }
    if let Some(prefix) = required_prefix {
        match first {
            Some(name) if name == prefix => {}
            _ => {
                return Err(ArchiveError::Unsafe(format!(
                    "archive entry outside {prefix}/: {}",
                    path.display()
                )))
            }
        }
    }
    Ok(())
}

pub fn compress_file(src: &Path, dest: &Path, compression: &str) -> Result<(), ArchiveError> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let result = (|| -> Result<(), ArchiveError> {
        let mut input = File::open(src)?;
        match compression {
            "zstd" => {
                let output = File::create(dest)?;
                let mut encoder = zstd::stream::write::Encoder::new(output, 3)?;
                io::copy(&mut input, &mut encoder)?;
                encoder.finish()?;
            }
            "gzip" => {
                let output = File::create(dest)?;
                let mut encoder = GzEncoder::new(output, Compression::default());
                io::copy(&mut input, &mut encoder)?;
                encoder.finish()?;
            }
            other => {
                return Err(ArchiveError::Compression(other.to_string()));
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    result
}

pub fn decompress_file(src: &Path, dest: &Path, compression: &str) -> Result<(), ArchiveError> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let result = (|| -> Result<(), ArchiveError> {
        let input = File::open(src)?;
        match compression {
            "zstd" => {
                let mut decoder = zstd::stream::read::Decoder::new(input)?;
                write_reader(&mut decoder, dest)?;
            }
            "gzip" => {
                let mut decoder = GzDecoder::new(input);
                write_reader(&mut decoder, dest)?;
            }
            other => {
                return Err(ArchiveError::Compression(other.to_string()));
            }
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    result
}

fn write_reader(reader: &mut impl Read, dest: &Path) -> Result<(), ArchiveError> {
    let mut output = File::create(dest)?;
    io::copy(reader, &mut output)?;
    output.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tar_roundtrip_rejects_traversal() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("Zomboid");
        std::fs::create_dir_all(src.join("Server")).unwrap();
        std::fs::write(src.join("Server/test.ini"), "Public=true\n").unwrap();
        let tar_path = tmp.path().join("world.tar");
        create_dir_tar(&src, "Zomboid", &tar_path).unwrap();
        let out = tmp.path().join("out");
        let count = extract_tar_safe(&tar_path, &out, Some("Zomboid")).unwrap();
        assert_eq!(count, 1);
        assert_eq!(
            std::fs::read_to_string(out.join("Zomboid/Server/test.ini")).unwrap(),
            "Public=true\n"
        );

        assert!(validate_relative(Path::new("../escape.txt"), Some("Zomboid")).is_err());
        assert!(validate_relative(Path::new("Zomboid/../../escape"), None).is_err());
        assert!(validate_relative(Path::new("Zomboid/ok.txt"), Some("Zomboid")).is_ok());
        assert!(validate_relative(Path::new("Other/ok.txt"), Some("Zomboid")).is_err());

        let foreign = tmp.path().join("foreign.tar");
        let file = File::create(&foreign).unwrap();
        let mut builder = tar::Builder::new(file);
        let mut header = tar::Header::new_gnu();
        header.set_size(1);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "Other/file.txt", &b"x"[..])
            .unwrap();
        builder.finish().unwrap();
        assert!(validate_tar(&foreign, Some("Zomboid")).is_err());

        let symlink = tmp.path().join("symlink.tar");
        let file = File::create(&symlink).unwrap();
        let mut builder = tar::Builder::new(file);
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_size(0);
        header.set_mode(0o777);
        header.set_link_name("Zomboid/target").unwrap();
        header.set_cksum();
        builder
            .append_data(&mut header, "Zomboid/link", std::io::empty())
            .unwrap();
        builder.finish().unwrap();
        assert!(validate_tar(&symlink, Some("Zomboid")).is_err());
    }

    #[test]
    fn compression_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("a.txt");
        std::fs::write(&src, b"hello spiffo").unwrap();
        for compression in ["zstd", "gzip"] {
            let packed = tmp.path().join(format!("a.{compression}"));
            let round = tmp.path().join(format!("round.{compression}"));
            compress_file(&src, &packed, compression).unwrap();
            decompress_file(&packed, &round, compression).unwrap();
            assert_eq!(std::fs::read(&round).unwrap(), b"hello spiffo");
        }
    }
}
