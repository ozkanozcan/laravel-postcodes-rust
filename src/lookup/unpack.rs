use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use crate::geonames::{PlaceRecord, parse_line};
use crate::lookup::ImportError;

/// The longest valid row is far below this (11 short fields and 180 characters of place name).
const MAX_LINE: u64 = 4096;

/// What reading a country file found.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ReadStats {
    /// Rows handed to the sink.
    pub rows: u64,
    /// Lines that were not valid rows, or belonged to another country.
    pub skipped: u64,
}

/// Read `{ISO}.txt` out of a GeoNames zip file and hand the rows to `sink` in batches of `batch` rows, without ever
/// holding more than one batch. `sink` returns `false` to stop early.
///
/// Only the entry with exactly that name is read: other entries (`readme.txt`, or a full file in a manipulated
/// archive) are ignored. The unpacked size is limited, the archive is untrusted.
pub(crate) fn read_country(
    path: &Path,
    iso: &str,
    batch: usize,
    max_unpacked: u64,
    mut sink: impl FnMut(Vec<PlaceRecord>) -> bool,
) -> Result<ReadStats, ImportError> {
    let file = File::open(path).map_err(|error| ImportError::Io(error.to_string()))?;
    let mut archive =
        zip::ZipArchive::new(BufReader::new(file)).map_err(|error| ImportError::Archive(error.to_string()))?;
    let name = format!("{iso}.txt");
    let entry = archive
        .by_name(&name)
        .map_err(|_| ImportError::Archive(format!("the archive has no {name}")))?;

    if entry.size() > max_unpacked {
        return Err(ImportError::TooLarge(max_unpacked));
    }

    let mut reader = BufReader::new(entry.take(max_unpacked.saturating_add(1)));
    let mut stats = ReadStats::default();
    let mut rows = Vec::with_capacity(batch);
    let mut buffer = Vec::new();
    let mut total = 0_u64;

    loop {
        buffer.clear();

        let read = (&mut reader)
            .take(MAX_LINE + 1)
            .read_until(b'\n', &mut buffer)
            .map_err(|error| ImportError::Archive(error.to_string()))?;

        if read == 0 {
            break;
        }

        total += read as u64;

        if total > max_unpacked {
            return Err(ImportError::TooLarge(max_unpacked));
        }

        if read as u64 > MAX_LINE && !buffer.ends_with(b"\n") {
            return Err(ImportError::LineTooLong);
        }

        let Ok(line) = std::str::from_utf8(&buffer) else {
            stats.skipped += 1;

            continue;
        };

        if line.trim().is_empty() {
            continue;
        }

        match parse_line(line) {
            Ok(record) if record.country_code == iso => {
                rows.push(record);
                stats.rows += 1;

                if rows.len() >= batch && !sink(std::mem::replace(&mut rows, Vec::with_capacity(batch))) {
                    return Ok(stats);
                }
            }
            _ => stats.skipped += 1,
        }
    }

    if !rows.is_empty() {
        sink(rows);
    }

    Ok(stats)
}
