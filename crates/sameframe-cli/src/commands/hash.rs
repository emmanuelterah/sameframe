use anyhow::bail;
use sameframe_image::io::{exr, pfm};

use crate::cli::HashArgs;

pub(crate) fn run(a: &HashArgs) -> anyhow::Result<()> {
    let policy = super::policy(a.policy);
    let ext = a
        .file
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let groups = match ext.as_deref() {
        Some("exr") => exr::read_groups(&a.file)?,
        Some("pfm") => std::iter::once(("default".to_owned(), pfm::read(&a.file)?)).collect(),
        _ => bail!("unsupported file type (expected .exr or .pfm)"),
    };
    for (name, aov) in groups {
        println!(
            "{}  {name}  {}x{}x{}",
            aov.digest(policy),
            aov.width,
            aov.height,
            aov.channels
        );
    }
    Ok(())
}
