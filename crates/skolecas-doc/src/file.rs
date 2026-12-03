//! Filformatet `.skcas`: en zip-fil med `document.json`, `README.txt` og eventuelt
//! `thumbnail.png`.

use std::borrow::Cow;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;
use zip::result::ZipError;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::limits::{self, MAX_DOCUMENT_BYTES, MAX_FILE_BYTES};
use crate::{DocError, Document, FormatVersion};

/// Filendelsen, uten punktum.
pub const FILE_EXTENSION: &str = "skcas";

const DOCUMENT_ENTRY: &str = "document.json";
const THUMBNAIL_ENTRY: &str = "thumbnail.png";
const README_ENTRY: &str = "README.txt";

/// Største forhåndsvisningsbilde.
const MAX_THUMBNAIL_BYTES: u64 = 4 * 1024 * 1024;
/// Midlertidige filer eldre enn dette er etterlatt av en skriving som ble avbrutt.
const STALE_TEMP: Duration = Duration::from_secs(60 * 60);
/// Navnet på de midlertidige filene begynner og slutter slik.
const TEMP_PREFIX: &str = ".skcas-";
const TEMP_SUFFIX: &str = ".tmp";
/// Lengste kjede av symbolske lenker som følges.
const MAX_LINKS: usize = 40;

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
    limits::check_counts(document)?;
    // Filen merkes med formatet den faktisk skrives i, også om den kom fra en nyere underversjon.
    let mut document = Cow::Borrowed(document);
    if document.format != FormatVersion::CURRENT {
        document.to_mut().format = FormatVersion::CURRENT;
    }
    let json = serde_json::to_vec(document.as_ref())?;
    limits::check_json(&json)?;
    if thumbnail.is_some_and(|png| png.len() as u64 > MAX_THUMBNAIL_BYTES) {
        return Err(DocError::TooLarge("forhåndsvisningsbildet".to_owned()));
    }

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
    let bytes = zip.finish().map_err(archive_error)?.into_inner();
    check_file_size(bytes.len() as u64)?;
    Ok(bytes)
}

fn check_file_size(bytes: u64) -> Result<(), DocError> {
    if bytes > MAX_FILE_BYTES {
        return Err(DocError::TooLarge(format!("filen er over {} MiB", MAX_FILE_BYTES >> 20)));
    }
    Ok(())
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
fn read_entry(bytes: &[u8], name: &str, max: u64) -> Result<Option<Vec<u8>>, DocError> {
    check_file_size(bytes.len() as u64)?;
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(archive_error)?;
    let entry = match archive.by_name(name) {
        Ok(entry) => entry,
        Err(ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(archive_error(error)),
    };
    let mut data = Vec::new();
    // Størrelsen i arkivet kan være usann, så lesingen stoppes ved grensen.
    entry.take(max + 1).read_to_end(&mut data).map_err(archive_error)?;
    if data.len() as u64 > max {
        return Err(DocError::TooLarge(format!("{name} er over {} MiB utpakket", max >> 20)));
    }
    Ok(Some(data))
}

/// Tolk innholdet i en `.skcas`-fil.
pub fn from_bytes(bytes: &[u8]) -> Result<Document, DocError> {
    let json =
        read_entry(bytes, DOCUMENT_ENTRY, MAX_DOCUMENT_BYTES)?.ok_or(DocError::MissingDocument)?;
    limits::check_json(&json)?;
    // Formatet leses for seg. Gjeldende format tolkes rett til et dokument, uten å bygge hele
    // verditreet først.
    let head = match json.iter().find(|b| !b.is_ascii_whitespace()) {
        // Alt annet enn et objekt mangler formatet; en liste ville ellers blitt lest felt for felt.
        Some(b'{') => serde_json::from_slice::<Head>(&json)?,
        _ => {
            serde_json::from_slice::<IgnoredAny>(&json)?;
            Head { format: None }
        }
    };
    let found = format_version(head.format.as_ref())?;
    if found.major == FormatVersion::CURRENT.major {
        return Ok(serde_json::from_slice(&json)?);
    }
    let value: Value = serde_json::from_slice(&json)?;
    Ok(serde_json::from_value(migrate(value)?)?)
}

#[derive(Deserialize)]
struct Head {
    format: Option<Value>,
}

fn format_version(format: Option<&Value>) -> Result<FormatVersion, DocError> {
    let format = format.ok_or_else(|| DocError::Invalid("formatversjonen mangler".to_owned()))?;
    let found = FormatVersion::deserialize(format)
        .map_err(|_| DocError::Invalid("formatversjonen er uleselig".to_owned()))?;
    if found.major > FormatVersion::CURRENT.major {
        return Err(DocError::NewerVersion { found });
    }
    Ok(found)
}

/// Forhåndsvisningsbildet i en `.skcas`-fil, hvis det finnes.
pub fn thumbnail_from_bytes(bytes: &[u8]) -> Result<Option<Vec<u8>>, DocError> {
    read_entry(bytes, THUMBNAIL_ENTRY, MAX_THUMBNAIL_BYTES)
}

/// Løft innholdet i `document.json` til gjeldende format.
///
/// Nyere hovedversjoner avvises. Nye hovedversjoner legger til et steg her som
/// bygger om verdien fra forrige versjon.
pub fn migrate(mut value: Value) -> Result<Value, DocError> {
    let found = format_version(value.get("format"))?;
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
    let io_error = |source| DocError::Io { path: path.to_owned(), source };
    let file = File::open(path).map_err(io_error)?;
    // Størrelsen sjekkes før noe leses, og lesingen stoppes uansett ved grensen.
    check_file_size(file.metadata().map_err(io_error)?.len())?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes).map_err(io_error)?;
    check_file_size(bytes.len() as u64)?;
    Ok(bytes)
}

/// Skriv en fil slik at den enten blir helt erstattet eller stående urørt: til en midlertidig
/// fil i samme mappe, som deretter får det endelige navnet. En symbolsk lenke følges, så den
/// blir stående, og en skrivebeskyttet fil erstattes ikke.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), DocError> {
    let io_error = |source| DocError::Io { path: path.to_owned(), source };
    let target = follow_links(path).map_err(io_error)?;
    if fs::metadata(&target).is_ok_and(|m| m.is_file() && m.permissions().readonly()) {
        let message = "filen er skrivebeskyttet";
        return Err(io_error(io::Error::new(io::ErrorKind::PermissionDenied, message)));
    }
    let (temp, file) = create_temp(&target).map_err(io_error)?;
    let result = fill(file, &target, data).and_then(|()| fs::rename(&temp, &target));
    match result {
        Ok(()) => {
            sync_folder(&target);
            Ok(())
        }
        Err(error) => {
            // Den opprinnelige feilen er den som er verdt å melde.
            let _ = fs::remove_file(&temp);
            Err(io_error(error))
        }
    }
}

/// Stien en kjede av symbolske lenker ender i, også når fila ikke finnes ennå.
fn follow_links(path: &Path) -> io::Result<PathBuf> {
    let mut at = path.to_owned();
    for _ in 0..MAX_LINKS {
        if !fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
            return Ok(at);
        }
        let to = fs::read_link(&at)?;
        // En relativ lenke gjelder fra mappen den ligger i; `join` beholder en absolutt sti.
        at = at.parent().map_or_else(|| to.clone(), |folder| folder.join(&to));
    }
    Err(io::Error::other("for mange symbolske lenker etter hverandre"))
}

/// Sørg for at navnebyttet er skrevet til disken. Ikke alle filsystemer støtter det, og fila er
/// uansett på plass.
fn sync_folder(target: &Path) {
    #[cfg(unix)]
    {
        let folder = target.parent().filter(|p| !p.as_os_str().is_empty());
        if let Ok(folder) = File::open(folder.unwrap_or(Path::new("."))) {
            let _ = folder.sync_all();
        }
    }
    #[cfg(not(unix))]
    let _ = target;
}

fn create_temp(path: &Path) -> io::Result<(PathBuf, File)> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    if path.file_name().is_none() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "stien mangler filnavn"));
    }
    loop {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        // Kort navn, så lange filnavn ikke sprenger grensen i filsystemet.
        let temp =
            path.with_file_name(format!("{TEMP_PREFIX}{}-{n}{TEMP_SUFFIX}", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => return Ok((temp, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
}

/// Fjern midlertidige filer etter skrivinger som ble avbrutt. Bare til appens egen datamappe:
/// i mapper brukeren har valgt, ryddes det ikke.
pub fn remove_stale_temp_files(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let temp =
            name.to_str().is_some_and(|n| n.starts_with(TEMP_PREFIX) && n.ends_with(TEMP_SUFFIX));
        // En ny fil kan være en skriving som pågår i en annen kjøring.
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|age| age > STALE_TEMP));
        if temp && old {
            let _ = fs::remove_file(entry.path());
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
