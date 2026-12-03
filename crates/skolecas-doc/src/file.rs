//! Filformatet `.skcas`: en zip-fil med `document.json`, `README.txt` og eventuelt
//! `thumbnail.png`.

use std::borrow::Cow;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::{DocError, Document, FormatVersion};

/// Filendelsen, uten punktum.
pub const FILE_EXTENSION: &str = "skcas";

const DOCUMENT_ENTRY: &str = "document.json";
const THUMBNAIL_ENTRY: &str = "thumbnail.png";
const README_ENTRY: &str = "README.txt";

/// Vern mot filer som pakkes ut til urimelige størrelser.
const MAX_ENTRY_BYTES: u64 = 256 * 1024 * 1024;

const README: &str = "\
Dette er et dokument fra SkoleCAS, et matematikkprogram for skolen.

Filen er et vanlig zip-arkiv:
  document.json  innholdet i dokumentet (objekter, CAS-rader, regneark og innstillinger)
  thumbnail.png  forhåndsvisning (finnes ikke alltid)

Åpne filen i SkoleCAS for å arbeide videre med den.
";

fn archive_error(error: impl std::fmt::Display) -> DocError {
    DocError::Archive(error.to_string())
}

/// Pakk dokumentet som innholdet i en `.skcas`-fil.
pub fn to_bytes(document: &Document) -> Result<Vec<u8>, DocError> {
    to_bytes_with_thumbnail(document, None)
}

/// Som [`to_bytes`], med et forhåndsvisningsbilde i PNG-format.
pub fn to_bytes_with_thumbnail(
    document: &Document,
    thumbnail: Option<&[u8]>,
) -> Result<Vec<u8>, DocError> {
    check_finite(document)?;
    // Filen merkes med formatet den faktisk skrives i, også om den kom fra en nyere underversjon.
    let mut document = Cow::Borrowed(document);
    if document.format != FormatVersion::CURRENT {
        document.to_mut().format = FormatVersion::CURRENT;
    }
    let json = serde_json::to_vec(document.as_ref())?;

    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, options: SimpleFileOptions, data: &[u8]| {
        zip.start_file(name, options).map_err(archive_error)?;
        zip.write_all(data).map_err(archive_error)
    };
    add(README_ENTRY, options, README.as_bytes())?;
    add(DOCUMENT_ENTRY, options, &json)?;
    if let Some(png) = thumbnail {
        // PNG er allerede komprimert.
        let stored = options.compression_method(CompressionMethod::Stored);
        add(THUMBNAIL_ENTRY, stored, png)?;
    }
    Ok(zip.finish().map_err(archive_error)?.into_inner())
}

/// JSON har ikke NaN eller uendelig; de ville blitt til `null` og gitt en fil som ikke kan åpnes.
fn check_finite(document: &Document) -> Result<(), DocError> {
    for object in &document.objects {
        let style = &object.style;
        if ![style.thickness, style.point_size, style.fill_opacity].iter().all(|v| v.is_finite()) {
            return Err(DocError::Invalid(format!(
                "objektet «{}» har en stilverdi som ikke er et endelig tall",
                object.name
            )));
        }
    }
    let views = &document.views;
    let camera = views.view3d.camera;
    let mut numbers = vec![camera.azimuth, camera.elevation, camera.distance];
    numbers.extend(camera.target);
    for view in [&views.graphics, &views.graphics2] {
        let v = view.viewport;
        numbers.extend([v.xmin, v.xmax, v.ymin, v.ymax, view.ratio]);
    }
    numbers.extend(document.layout.panels.iter().map(|p| p.size));
    if numbers.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(DocError::Invalid("en visning har en verdi som ikke er et endelig tall".to_owned()))
    }
}

/// Les en oppføring i arkivet; `None` når den ikke finnes.
fn read_entry(bytes: &[u8], name: &str) -> Result<Option<Vec<u8>>, DocError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(archive_error)?;
    let entry = match archive.by_name(name) {
        Ok(entry) => entry,
        Err(ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(archive_error(error)),
    };
    let mut data = Vec::new();
    entry.take(MAX_ENTRY_BYTES + 1).read_to_end(&mut data).map_err(archive_error)?;
    if data.len() as u64 > MAX_ENTRY_BYTES {
        return Err(DocError::Invalid(format!("{name} er for stor")));
    }
    Ok(Some(data))
}

/// Tolk innholdet i en `.skcas`-fil.
pub fn from_bytes(bytes: &[u8]) -> Result<Document, DocError> {
    let json = read_entry(bytes, DOCUMENT_ENTRY)?.ok_or(DocError::MissingDocument)?;
    let value: Value = serde_json::from_slice(&json)?;
    Ok(serde_json::from_value(migrate(value)?)?)
}

/// Forhåndsvisningsbildet i en `.skcas`-fil, hvis det finnes.
pub fn thumbnail_from_bytes(bytes: &[u8]) -> Result<Option<Vec<u8>>, DocError> {
    read_entry(bytes, THUMBNAIL_ENTRY)
}

/// Løft innholdet i `document.json` til gjeldende format.
///
/// Nyere hovedversjoner avvises. Nye hovedversjoner legger til et steg her som
/// bygger om verdien fra forrige versjon.
pub fn migrate(mut value: Value) -> Result<Value, DocError> {
    let format = value
        .get("format")
        .ok_or_else(|| DocError::Invalid("formatversjonen mangler".to_owned()))?;
    let found: FormatVersion = serde_json::from_value(format.clone())
        .map_err(|_| DocError::Invalid("formatversjonen er uleselig".to_owned()))?;
    if found.major > FormatVersion::CURRENT.major {
        return Err(DocError::NewerVersion { found });
    }
    if found.major < FormatVersion::CURRENT.major {
        // Format 0 (før utgivelse) har samme oppbygning som format 1.
        value["format"] = serde_json::to_value(FormatVersion::CURRENT)?;
    }
    Ok(value)
}

/// Lagre dokumentet. En eksisterende fil blir enten helt erstattet eller stående urørt.
pub fn save(document: &Document, path: impl AsRef<Path>) -> Result<(), DocError> {
    save_with_thumbnail(document, None, path)
}

/// Som [`save`], med et forhåndsvisningsbilde i PNG-format.
pub fn save_with_thumbnail(
    document: &Document,
    thumbnail: Option<&[u8]>,
    path: impl AsRef<Path>,
) -> Result<(), DocError> {
    write_atomic(path.as_ref(), &to_bytes_with_thumbnail(document, thumbnail)?)
}

/// Åpne en `.skcas`-fil.
pub fn load(path: impl AsRef<Path>) -> Result<Document, DocError> {
    from_bytes(&read_file(path.as_ref())?)
}

/// Les bare forhåndsvisningsbildet fra en `.skcas`-fil.
pub fn load_thumbnail(path: impl AsRef<Path>) -> Result<Option<Vec<u8>>, DocError> {
    thumbnail_from_bytes(&read_file(path.as_ref())?)
}

fn read_file(path: &Path) -> Result<Vec<u8>, DocError> {
    fs::read(path).map_err(|source| DocError::Io { path: path.to_owned(), source })
}

/// Skriv til en midlertidig fil i samme mappe og gi den deretter det endelige navnet.
pub(crate) fn write_atomic(path: &Path, data: &[u8]) -> Result<(), DocError> {
    let io_error = |source| DocError::Io { path: path.to_owned(), source };
    let (temp, file) = create_temp(path).map_err(io_error)?;
    let result = fill(file, path, data).and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        // Den opprinnelige feilen er den som er verdt å melde.
        let _ = fs::remove_file(&temp);
    }
    result.map_err(io_error)
}

fn create_temp(path: &Path) -> io::Result<(PathBuf, File)> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    if path.file_name().is_none() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "stien mangler filnavn"));
    }
    loop {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        // Kort navn, så lange filnavn ikke sprenger grensen i filsystemet.
        let temp = path.with_file_name(format!(".skcas-{}-{n}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => return Ok((temp, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
}

fn fill(mut file: File, target: &Path, data: &[u8]) -> io::Result<()> {
    // Behold rettighetene til filen som erstattes.
    if let Ok(existing) = fs::metadata(target) {
        file.set_permissions(existing.permissions())?;
    }
    file.write_all(data)?;
    file.sync_all()
}
