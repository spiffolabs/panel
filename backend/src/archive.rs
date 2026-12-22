use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Component, Path};

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use thiserror::Error;

/// Upper bounds for archive expansion. Restore validates and extracts untrusted
/// archives, so both streaming decompression and tar validation enforce the
/// same limits before touching a live world.
pub const MAX_ARCHIVE_BYTES: u64 = 100 * 1024 * 1024 * 1024;
pub const MAX_ARCHIVE_ENTRIES: usize = 500_000;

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
    append_safe_dir(&mut builder, src, Path::new(prefix))?;
    builder.finish()?;
    Ok(())
}

/// Recursively archive only regular files and directories. Restore validation
/// rejects links and special files, and live PZ servers create a named pipe
/// (`.console.fifo`) in the data directory, plus optional runtime symlinks.
/// Those entries are transient and must not break or poison backups.
fn append_safe_dir<W: Write>(
    builder: &mut tar::Builder<W>,
    src: &Path,
    dest: &Path,
) -> Result<(), ArchiveError> {
    builder.append_dir(dest, src)?;
    let mut entries = std::fs::read_dir(src)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let file_type = entry.file_type()?;
        let archive_path = dest.join(entry.file_name());
        if file_type.is_dir() {
            append_safe_dir(builder, &entry.path(), &archive_path)?;
        } else if file_type.is_file() {
            builder.append_path_with_name(entry.path(), archive_path)?;
        }
    }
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
        if total > MAX_ARCHIVE_BYTES {
            return Err(ArchiveError::Unsafe("archive is too large".to_string()));
        }
        if entry_type.is_dir() {
            std::fs::create_dir_all(dest.join(&path))?;
        } else if entry_type.is_file() {
            entry.unpack_in(dest)?;
            count += 1;
        }
        if count > MAX_ARCHIVE_ENTRIES {
            return Err(ArchiveError::Unsafe(
                "too many files in archive".to_string(),
            ));
        }
    }
    Ok(count)
}

/// Rewrite a tar keeping only regular files and directories. Docker's
/// `GET /containers/:id/archive` streams special files (such as PZ's
/// `.console.fifo`) and symlinks verbatim; filter them out before validation.
pub fn sanitize_tar(
    src: &Path,
    dest: &Path,
    required_prefix: Option<&str>,
) -> Result<(), ArchiveError> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let input = File::open(src)?;
    let output = File::create(dest)?;
    let result = (|| -> Result<(), ArchiveError> {
        let mut archive = tar::Archive::new(input);
        let mut builder = tar::Builder::new(output);
        builder.follow_symlinks(false);
        for entry in archive.entries()? {
            let mut entry = entry?;
            let path = entry.path()?.to_path_buf();
            validate_relative(&path, required_prefix)?;
            let entry_type = entry.header().entry_type();
            if !(entry_type.is_file() || entry_type.is_dir()) {
                continue;
            }
            let mode =
                entry
                    .header()
                    .mode()
                    .unwrap_or(if entry_type.is_dir() { 0o755 } else { 0o644 });
            let mtime = entry.header().mtime().unwrap_or(0);
            let uid = entry.header().uid().unwrap_or(0);
            let gid = entry.header().gid().unwrap_or(0);
            let size = entry.size();
            let mut header = tar::Header::new_gnu();
            header.set_size(if entry_type.is_dir() { 0 } else { size });
            header.set_mode(mode);
            header.set_mtime(mtime);
            header.set_uid(uid);
            header.set_gid(gid);
            header.set_entry_type(if entry_type.is_dir() {
                tar::EntryType::Directory
            } else {
                tar::EntryType::Regular
            });
            header.set_cksum();
            if entry_type.is_dir() {
                builder.append_data(&mut header, &path, std::io::empty())?;
            } else {
                builder.append_data(&mut header, &path, &mut entry)?;
            }
        }
        builder.finish()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    result
}

/// Check every entry of a tar before importing it.
pub fn validate_tar(tar_path: &Path, required_prefix: Option<&str>) -> Result<(), ArchiveError> {
    let file = File::open(tar_path)?;
    let mut archive = tar::Archive::new(file);
    let mut count = 0usize;
    let mut total = 0u64;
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
        total = total.saturating_add(entry.size());
        if total > MAX_ARCHIVE_BYTES {
            return Err(ArchiveError::Unsafe("archive is too large".to_string()));
        }
        count += 1;
        if count > MAX_ARCHIVE_ENTRIES {
            return Err(ArchiveError::Unsafe(
                "too many files in archive".to_string(),
            ));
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
    decompress_file_limited(src, dest, compression, MAX_ARCHIVE_BYTES, MAX_ARCHIVE_BYTES)
}

fn decompress_file_limited(
    src: &Path,
    dest: &Path,
    compression: &str,
    max_compressed_bytes: u64,
    max_uncompressed_bytes: u64,
) -> Result<(), ArchiveError> {
    let source_len = std::fs::metadata(src)?.len();
    if source_len > max_compressed_bytes {
        return Err(ArchiveError::Unsafe(format!(
            "compressed archive exceeds {max_compressed_bytes} byte limit"
        )));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let result = (|| -> Result<(), ArchiveError> {
        let input = File::open(src)?;
        match compression {
            "zstd" => {
                let mut decoder = zstd::stream::read::Decoder::new(input)?;
                write_reader_limited(&mut decoder, dest, max_uncompressed_bytes)?;
            }
            "gzip" => {
                let mut decoder = GzDecoder::new(input);
                write_reader_limited(&mut decoder, dest, max_uncompressed_bytes)?;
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

fn write_reader_limited(
    reader: &mut impl Read,
    dest: &Path,
    max_bytes: u64,
) -> Result<(), ArchiveError> {
    let mut output = File::create(dest)?;
    let mut buffer = [0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        total = total.saturating_add(read as u64);
        if total > max_bytes {
            return Err(ArchiveError::Unsafe(format!(
                "decompressed archive exceeds {max_bytes} byte limit"
            )));
        }
        output.write_all(&buffer[..read])?;
    }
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
    #[cfg(unix)]
    fn backup_skips_pipes_sockets_and_symlinks() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("Zomboid");
        std::fs::create_dir_all(src.join("Saves")).unwrap();
        std::fs::write(src.join("Saves/world.bin"), b"world").unwrap();
        let outside = tmp.path().join("outside.txt");
        std::fs::write(&outside, b"secret").unwrap();
        std::os::unix::fs::symlink(&outside, src.join("link")).unwrap();
        let _socket = std::os::unix::net::UnixListener::bind(src.join(".console.fifo")).unwrap();
        let tar_path = tmp.path().join("world.tar");
        create_dir_tar(&src, "Zomboid", &tar_path).unwrap();
        validate_tar(&tar_path, Some("Zomboid")).unwrap();
        let out = tmp.path().join("out");
        extract_tar_safe(&tar_path, &out, Some("Zomboid")).unwrap();
        assert!(out.join("Zomboid/Saves/world.bin").is_file());
        assert!(!out.join("Zomboid/link").exists());
        assert!(!out.join("Zomboid/.console.fifo").exists());
    }

    #[test]
    fn sanitize_tar_drops_special_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let raw = tmp.path().join("raw.tar");
        {
            let file = File::create(&raw).unwrap();
            let mut builder = tar::Builder::new(file);
            let mut file_header = tar::Header::new_gnu();
            file_header.set_size(5);
            file_header.set_mode(0o640);
            file_header.set_uid(10001);
            file_header.set_gid(10001);
            file_header.set_entry_type(tar::EntryType::Regular);
            file_header.set_cksum();
            builder
                .append_data(&mut file_header, "Zomboid/Saves/world.bin", &b"world"[..])
                .unwrap();
            let mut fifo_header = tar::Header::new_gnu();
            fifo_header.set_size(0);
            fifo_header.set_mode(0o600);
            fifo_header.set_entry_type(tar::EntryType::Fifo);
            fifo_header.set_cksum();
            builder
                .append_data(&mut fifo_header, "Zomboid/.console.fifo", std::io::empty())
                .unwrap();
            let mut link_header = tar::Header::new_gnu();
            link_header.set_size(0);
            link_header.set_mode(0o777);
            link_header.set_entry_type(tar::EntryType::Symlink);
            link_header.set_link_name("/etc/passwd").unwrap();
            link_header.set_cksum();
            builder
                .append_data(&mut link_header, "Zomboid/link", std::io::empty())
                .unwrap();
            builder.finish().unwrap();
        }
        assert!(validate_tar(&raw, Some("Zomboid")).is_err());
        let clean = tmp.path().join("clean.tar");
        sanitize_tar(&raw, &clean, Some("Zomboid")).unwrap();
        validate_tar(&clean, Some("Zomboid")).unwrap();
        {
            let mut clean_tar = tar::Archive::new(File::open(&clean).unwrap());
            let entry = clean_tar.entries().unwrap().next().unwrap().unwrap();
            assert_eq!(entry.header().uid().unwrap(), 10001);
            assert_eq!(entry.header().gid().unwrap(), 10001);
        }
        let out = tmp.path().join("out");
        extract_tar_safe(&clean, &out, Some("Zomboid")).unwrap();
        assert_eq!(
            std::fs::read(out.join("Zomboid/Saves/world.bin")).unwrap(),
            b"world"
        );
        assert!(!out.join("Zomboid/.console.fifo").exists());
        assert!(!out.join("Zomboid/link").exists());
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

    #[test]
    fn decompression_stops_oversized_streams_and_cleans_up() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("bomb.txt");
        // Highly compressible payload: compressed tiny, expands past a small cap.
        std::fs::write(&src, vec![b'A'; 1024 * 1024]).unwrap();
        let packed = tmp.path().join("bomb.gz");
        compress_file(&src, &packed, "gzip").unwrap();
        let round = tmp.path().join("round.tar");
        let err = decompress_file_limited(&packed, &round, "gzip", MAX_ARCHIVE_BYTES, 4096)
            .expect_err("expansion cap must fail");
        assert!(
            err.to_string().contains("decompressed archive exceeds"),
            "{err}"
        );
        assert!(!round.exists(), "partial output must be removed");

        // Compressed input cap is checked before opening the output.
        let err = decompress_file_limited(&packed, &round, "gzip", 16, MAX_ARCHIVE_BYTES)
            .expect_err("compressed cap must fail");
        assert!(
            err.to_string().contains("compressed archive exceeds"),
            "{err}"
        );
        assert!(!round.exists());
    }
}
