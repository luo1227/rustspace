use super::*;
use rustspace_inventory::files::{catalog, project};

pub const KINDS: [&str; 10] = [
    "all", "target", "media", "build", "image", "video", "audio", "archive", "output", "other",
];

pub fn list(
    dir: &Path,
    relative: &str,
    kind: &str,
    offset: Option<usize>,
    query: &str,
) -> Result<Value> {
    if !KINDS.contains(&kind) {
        return Err(Error::other("Unknown file kind"));
    }
    let root = project(dir, Path::new(relative))?;
    let catalog = catalog(&Config::read()?, &root, &Progress::default())?;
    let q = query.trim().to_lowercase();
    let mut files = Vec::new();
    let mut count = 0usize;
    let mut bytes = 0u64;
    for row in catalog.entries.iter().filter(|e| e.matches(kind, &q)) {
        count += 1;
        bytes += row.bytes;
        if offset.is_some_and(|start| count <= start || files.len() == PAGE) {
            continue;
        }
        let removable = row.advice.removable();
        files.push(json!({"name":row.path.file_name().unwrap().to_string_lossy(),"path":row.path.to_string_lossy(),
            "kind":row.kind.key(),"in_target":row.path.starts_with("target"),"bytes":row.bytes,"advice":row.advice.message(),
            "removable":removable,"file_id":removable.then(||row.id())}));
    }
    let end = offset.unwrap_or_default().saturating_add(files.len());
    Ok(
        json!({"project":relative,"file_count":count,"logical_bytes":bytes,"read_errors":catalog.errors,
        "next_offset":(end<count).then_some(end),"files":files}),
    )
}

pub fn delete(dir: &Path, relative: &str, path: &str, id: &str) -> Result<Value> {
    let root = project(dir, Path::new(relative))?;
    fs::create_dir_all(data())?;
    let _guard = lock(&data().join("instance.lock"))?;
    let mut c = Config::read()?;
    let bytes = rustspace_cleanup::single::delete(&c, &root, Path::new(path), id)?;
    c.record(format!("Deleted one file · {path} · {}", size(bytes)));
    Ok(
        json!({"deleted":true,"project":relative,"path":path,"bytes":bytes,"history_saved":c.save().is_ok()}),
    )
}
