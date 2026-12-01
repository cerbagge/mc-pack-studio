//! 새 버전 확인과 자동 업데이트. GitHub 릴리즈의 최신 버전을 보고, 사용자가 고르면
//! 릴리즈 zip 에서 mc-pack-studio.exe 를 꺼내 지금 실행 파일과 바꾼 뒤 다시 실행한다.
//! 실행 중인 exe 는 지울 수 없지만 이름은 바꿀 수 있으므로, <exe>.old 로 옮겨 두고 다음 실행 때 지운다.

use serde_json::Value;
use std::io::Read;
use std::path::PathBuf;

const LATEST_URL: &str = "https://api.github.com/repos/cerbagge/mc-pack-studio/releases/latest";

#[derive(Clone, Debug)]
pub struct Release {
    /// "2.1.0"
    pub version: String,
    /// windows-x64 zip 내려받기 주소
    pub zip_url: String,
    /// 릴리즈 페이지 주소
    pub page: String,
}

/// "v2.10.1" → (2, 10, 1)
fn parse(v: &str) -> Option<(u32, u32, u32)> {
    let mut it = v.trim().trim_start_matches('v').split('.').map(|s| s.parse::<u32>().ok());
    Some((it.next()??, it.next().flatten().unwrap_or(0), it.next().flatten().unwrap_or(0)))
}

/// tag 가 current 보다 새 버전인지
pub fn is_newer(tag: &str, current: &str) -> bool {
    matches!((parse(tag), parse(current)), (Some(a), Some(b)) if a > b)
}

/// GitHub API 의 최신 릴리즈 응답에서 필요한 값만 꺼낸다
pub fn parse_release(v: &Value) -> Option<Release> {
    let tag = v["tag_name"].as_str()?;
    let zip_url = v["assets"].as_array()?.iter().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with("-windows-x64.zip")))?["browser_download_url"].as_str()?.to_string();
    Some(Release { version: tag.trim_start_matches('v').to_string(), zip_url, page: v["html_url"].as_str().unwrap_or_default().to_string() })
}

fn get(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    ureq::get(url)
        .header("User-Agent", "mc-pack-studio")
        .call()
        .map_err(|e| format!("연결 실패: {e}"))?
        .into_body()
        .into_with_config()
        .limit(limit)
        .reader()
        .read_to_end(&mut buf)
        .map_err(|e| format!("받기 실패: {e}"))?;
    Ok(buf)
}

/// 지금 버전보다 새 릴리즈가 있으면 돌려준다 (백그라운드 스레드에서 부른다)
pub fn check() -> Result<Option<Release>, String> {
    let bytes = get(LATEST_URL, 4 * 1024 * 1024)?;
    let v: Value = serde_json::from_slice(&bytes).map_err(|e| format!("릴리즈 정보 해석 실패: {e}"))?;
    let rel = parse_release(&v).ok_or("릴리즈에서 Windows 용 zip 을 찾지 못했습니다.")?;
    Ok(is_newer(&rel.version, env!("CARGO_PKG_VERSION")).then_some(rel))
}

fn old_path(exe: &std::path::Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".old");
    PathBuf::from(s)
}

/// zip 에서 실행 파일(mc-pack-studio.exe)을 꺼낸다
fn exe_from_zip(zip: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| format!("zip 형식 오류: {e}"))?;
    let name = z.file_names().filter_map(|n| n.ok().map(|n| n.to_string())).find(|n| n.rsplit('/').next() == Some("mc-pack-studio.exe")).ok_or("zip 안에 mc-pack-studio.exe 가 없습니다.")?;
    let mut f = z.by_name(&name).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    // Windows 실행 파일은 "MZ" 로 시작한다
    if buf.len() < 1024 * 1024 || !buf.starts_with(b"MZ") {
        return Err("zip 안의 실행 파일이 올바르지 않습니다.".into());
    }
    Ok(buf)
}

/// 새 버전을 받아 지금 실행 파일과 바꾼다. 성공하면 바뀐 실행 파일 경로를 돌려준다.
pub fn install(rel: &Release) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("실행 파일 위치를 알 수 없습니다: {e}"))?;
    let zip = get(&rel.zip_url, 200 * 1024 * 1024)?;
    let new_exe = exe_from_zip(&zip)?;
    let old = old_path(&exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(|e| format!("지금 실행 파일을 옮기지 못했습니다 (폴더 쓰기 권한 확인): {e}"))?;
    if let Err(e) = std::fs::write(&exe, &new_exe) {
        // 실패하면 원래 파일을 되돌려 놓는다
        let _ = std::fs::rename(&old, &exe);
        return Err(format!("새 실행 파일을 쓰지 못했습니다: {e}"));
    }
    Ok(exe)
}

/// 지난 업데이트에서 남은 <exe>.old 를 지운다
pub fn cleanup() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(old_path(&exe));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn version_compare() {
        assert!(is_newer("v2.1.0", "2.0.0"));
        assert!(is_newer("v2.10.0", "2.9.9"));
        assert!(is_newer("3", "2.9.9"));
        assert!(!is_newer("v2.0.0", "2.0.0"));
        assert!(!is_newer("v1.9.0", "2.0.0"));
        assert!(!is_newer("nightly", "2.0.0"));
    }

    #[test]
    fn picks_windows_zip() {
        let v = json!({
            "tag_name": "v2.1.0",
            "html_url": "https://github.com/cerbagge/mc-pack-studio/releases/tag/v2.1.0",
            "assets": [
                {"name": "notes.txt", "browser_download_url": "https://x/notes.txt"},
                {"name": "mc-pack-studio-v2.1.0-windows-x64.zip", "browser_download_url": "https://x/a.zip"}
            ]
        });
        let r = parse_release(&v).unwrap();
        assert_eq!(r.version, "2.1.0");
        assert_eq!(r.zip_url, "https://x/a.zip");
        assert!(parse_release(&json!({"tag_name": "v2.1.0", "assets": []})).is_none());
    }

    /// 실제 GitHub 릴리즈로 확인한다: cargo test real_latest_release -- --ignored
    #[test]
    #[ignore]
    fn real_latest_release() {
        let v: Value = serde_json::from_slice(&get(LATEST_URL, 4 * 1024 * 1024).unwrap()).unwrap();
        let rel = parse_release(&v).unwrap();
        let exe = exe_from_zip(&get(&rel.zip_url, 200 * 1024 * 1024).unwrap()).unwrap();
        println!("v{} exe {} bytes", rel.version, exe.len());
    }

    #[test]
    fn rejects_zip_without_exe() {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            w.start_file("readme.txt", zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut w, b"hi").unwrap();
            w.finish().unwrap();
        }
        assert!(exe_from_zip(buf.get_ref()).is_err());
    }
}
