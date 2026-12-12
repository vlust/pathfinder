//! Images attached to a library definition, independent of its part number.
//! The public address names the source file and the exported component.
use crate::comments::Refused;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{fs, io::Write, path::Path};

#[derive(serde::Deserialize)]
pub struct Upload {
    file: String,
    name: String,
    filename: String,
    data: String,
}

fn safe(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\', ':'])
        && !name.chars().any(char::is_control)
}

fn format(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("png", "image/png"))
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some(("jpg", "image/jpeg"))
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some(("webp", "image/webp"))
    } else {
        None
    }
}

pub fn attach(root: &Path, upload: Upload) -> Result<String, Refused> {
    let Upload {
        file,
        name,
        filename,
        data,
    } = upload;
    if !file.split('/').all(safe) || !safe(&name) || !safe(&filename) {
        return Err(Refused::new(400, "Invalid picture or component name"));
    }
    let bytes = STANDARD
        .decode(data)
        .map_err(|_| Refused::new(400, "Invalid picture data"))?;
    if bytes.len() > 8 << 20 {
        return Err(Refused::new(413, "Pictures must be 8 MiB or smaller"));
    }
    let (ext, _) =
        format(&bytes).ok_or_else(|| Refused::new(415, "Choose a PNG, JPEG or WebP picture"))?;
    let catalogue = pf_build::database::read_library(&pf_build::database::path(root), root)
        .map_err(|e| Refused::new(503, e.to_string()))?;
    if !catalogue
        .library
        .files
        .iter()
        .any(|f| f.path == file && f.defines.iter().any(|d| d.name == name))
    {
        return Err(Refused::new(404, "Unknown library entry"));
    }
    let mut folder = root.to_owned();
    for segment in pf_build::database::picture_directory(&file, &name).iter() {
        folder.push(segment);
        match fs::create_dir(&folder) {
            Ok(()) => {}
            Err(e)
                if e.kind() == std::io::ErrorKind::AlreadyExists
                    && fs::symlink_metadata(&folder)?.is_dir() => {}
            Err(e) => return Err(e.into()),
        }
    }
    let stem = filename
        .rsplit_once('.')
        .map_or(filename.as_str(), |(stem, _)| stem);
    for n in 1..=999 {
        let leaf = if n == 1 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem}-{n}.{ext}")
        };
        let path = folder.join(&leaf);
        let mut output = match fs::File::create_new(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        };
        if let Err(e) = output.write_all(&bytes) {
            let _ = fs::remove_file(path);
            return Err(e.into());
        }
        return Ok(format!("pictures/{file}/{name}/{leaf}"));
    }
    Err(Refused::new(409, "Choose a different picture name"))
}

pub fn read(root: &Path, names: &[String]) -> Option<(&'static str, Vec<u8>)> {
    if names.len() < 3
        || !names.iter().all(|n| safe(n))
        || !pf_build::database::is_picture(Path::new(names.last()?))
    {
        return None;
    }
    let mut path = root.to_owned();
    let (leaf, rest) = names.split_last()?;
    let (component, source) = rest.split_last()?;
    let directory = pf_build::database::picture_directory(&source.join("/"), component);
    for name in directory.join(leaf).iter() {
        path.push(name);
        if path.is_symlink() {
            return None;
        }
    }
    if !path.is_file() {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    Some((format(&bytes)?.1, bytes))
}
