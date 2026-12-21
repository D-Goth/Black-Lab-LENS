use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::SystemTime;

use crate::OutputError;
use crate::ffmpeg::{REPLAY_SEGMENT_S, command};

// [OUT-73]
pub fn replay_parts(dir: &Path, seconds: u32) -> Result<Vec<PathBuf>, OutputError> {
    let mut parts: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .map_err(|e| OutputError::Ffmpeg(format!("replay : {e}")))?
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with("replay") && name.ends_with(".ts")
        })
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            if meta.len() == 0 {
                return None;
            }
            Some((meta.modified().ok()?, e.path()))
        })
        .collect();
    parts.sort();
    let wanted = seconds.div_ceil(REPLAY_SEGMENT_S) as usize + 1;
    let skip = parts.len().saturating_sub(wanted);
    Ok(parts.into_iter().skip(skip).map(|(_, p)| p).collect())
}

pub fn concat_list(parts: &[PathBuf]) -> String {
    parts
        .iter()
        .map(|p| {
            let path = p
                .to_string_lossy()
                .replace('\\', "/")
                .replace('\'', "'\\''");
            format!("file '{path}'\n")
        })
        .collect()
}

// [OUT-74]
pub fn save_replay(
    ffmpeg: &Path,
    dir: &Path,
    seconds: u32,
    out: &Path,
) -> Result<PathBuf, OutputError> {
    let parts = replay_parts(dir, seconds)?;
    if parts.is_empty() {
        return Err(OutputError::Ffmpeg(
            "le replay est encore vide, attendez quelques secondes".to_owned(),
        ));
    }
    let list = dir.join("liste.txt");
    std::fs::write(&list, concat_list(&parts))
        .map_err(|e| OutputError::Ffmpeg(format!("replay : {e}")))?;
    let status = command(ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
        ])
        .arg(&list)
        .args(["-map", "0", "-c", "copy", "-f", "matroska"])
        .arg(out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| OutputError::Ffmpeg(e.to_string()))?;
    let _ = std::fs::remove_file(&list);
    if status.success() {
        Ok(out.to_path_buf())
    } else {
        Err(OutputError::Ffmpeg(
            "assemblage du replay impossible".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn morceaux_les_plus_recents() {
        let dir = std::env::temp_dir().join(format!("lens-replay-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..8 {
            std::fs::write(dir.join(format!("replay{i:03}.ts")), b"x").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        std::fs::write(dir.join("replay008.ts"), b"").unwrap();
        std::fs::write(dir.join("autre.txt"), b"x").unwrap();
        let parts = replay_parts(&dir, 6).unwrap();
        let names: Vec<String> = parts
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            [
                "replay004.ts",
                "replay005.ts",
                "replay006.ts",
                "replay007.ts"
            ]
        );
        assert_eq!(
            concat_list(&[PathBuf::from("/a/l'x.ts")]),
            "file '/a/l'\\''x.ts'\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
