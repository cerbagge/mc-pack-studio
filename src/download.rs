//! 설치되지 않은 버전의 클라이언트 jar 를 Mojang 공식 서버에서 내려받는다.
//! 버전 목록: piston-meta.mojang.com 의 version_manifest_v2.json (런처가 받아 둔 파일이 있으면 그것을 쓴다)
//! 받은 jar 는 버전 정보에 적힌 크기와 SHA-1 로 확인한 뒤 앱 전용 폴더에 둔다.

use serde_json::Value;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
/// 리소스팩을 지원하는 가장 오래된 정식 버전
const OLDEST: &str = "1.6.1";

/// 내려받은 jar 를 두는 폴더: %LOCALAPPDATA%\mc-pack-studio\versions
pub fn cache_dir() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("mc-pack-studio").join("versions"))
}

fn local_manifests() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(mc) = crate::pack::minecraft_dir() {
        v.push(mc.join("versions").join("version_manifest_v2.json"));
    }
    if let Some(c) = cache_dir() {
        v.push(c.join("version_manifest_v2.json"));
    }
    v
}

/// 버전 목록에서 정식 출시 버전만 (최신순, 1.6.1 까지): (id, 버전 정보 url)
pub fn parse_releases(manifest: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for v in manifest["versions"].as_array().into_iter().flatten() {
        if v["type"] != "release" {
            continue;
        }
        let (Some(id), Some(url)) = (v["id"].as_str(), v["url"].as_str()) else { continue };
        out.push((id.to_string(), url.to_string()));
        if id == OLDEST {
            break;
        }
    }
    out
}

/// 이미 받아 둔 버전 목록 파일을 읽는다 (없으면 빈 목록)
pub fn local_releases() -> Vec<(String, String)> {
    local_manifests()
        .iter()
        .filter_map(|p| std::fs::read(p).ok())
        .filter_map(|b| serde_json::from_slice::<Value>(&b).ok())
        .map(|m| parse_releases(&m))
        .find(|r| !r.is_empty())
        .unwrap_or_default()
}

/// 버전 목록 파일을 서버에서 받아 앱 폴더에 저장한다 (백그라운드 스레드에서 부른다)
pub fn fetch_releases() -> Result<Vec<(String, String)>, String> {
    let bytes = get(MANIFEST_URL)?;
    let m: Value = serde_json::from_slice(&bytes).map_err(|e| format!("버전 목록 해석 실패: {e}"))?;
    if let Some(dir) = cache_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("version_manifest_v2.json"), &bytes);
    }
    Ok(parse_releases(&m))
}

fn get(url: &str) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    ureq::get(url)
        .call()
        .map_err(|e| format!("연결 실패: {e}"))?
        .into_body()
        .into_with_config()
        .limit(64 * 1024 * 1024)
        .reader()
        .read_to_end(&mut buf)
        .map_err(|e| format!("받기 실패: {e}"))?;
    Ok(buf)
}

/// 진행 상황 (UI 가 매 프레임 읽는다)
#[derive(Clone, Debug)]
pub enum State {
    Running { id: String, done: u64, total: u64 },
    Done { id: String, path: PathBuf },
    Failed { id: String, err: String },
}

pub type Shared = Arc<Mutex<Option<State>>>;

/// 버전 정보 JSON 에서 클라이언트 jar 주소·SHA-1·크기를 꺼낸다
pub fn client_info(meta: &Value) -> Option<(String, String, u64)> {
    let c = &meta["downloads"]["client"];
    Some((c["url"].as_str()?.to_string(), c["sha1"].as_str()?.to_string(), c["size"].as_u64()?))
}

/// 백그라운드로 내려받기를 시작한다
pub fn start(id: String, url: String, shared: Shared) {
    *shared.lock().unwrap() = Some(State::Running { id: id.clone(), done: 0, total: 0 });
    std::thread::spawn(move || {
        let end = match run(&id, &url, &shared) {
            Ok(path) => State::Done { id, path },
            Err(err) => State::Failed { id, err },
        };
        *shared.lock().unwrap() = Some(end);
    });
}

fn run(id: &str, url: &str, shared: &Shared) -> Result<PathBuf, String> {
    let meta: Value = serde_json::from_slice(&get(url)?).map_err(|e| format!("버전 정보 해석 실패: {e}"))?;
    let (jar_url, sha1, size) = client_info(&meta).ok_or("버전 정보에 클라이언트 jar 주소가 없습니다")?;
    let dir = cache_dir().ok_or("앱 폴더를 찾지 못했습니다")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("폴더 생성 실패: {e}"))?;
    let part = dir.join(format!("{id}.jar.part"));
    let mut file = std::fs::File::create(&part).map_err(|e| format!("파일 생성 실패: {e}"))?;
    let mut reader = ureq::get(&jar_url).call().map_err(|e| format!("연결 실패: {e}"))?.into_body().into_reader();
    let mut hash = sha1_smol::Sha1::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("받기 실패: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| format!("저장 실패: {e}"))?;
        hash.update(&buf[..n]);
        done += n as u64;
        *shared.lock().unwrap() = Some(State::Running { id: id.to_string(), done, total: size });
    }
    drop(file);
    if done != size || hash.digest().to_string() != sha1 {
        let _ = std::fs::remove_file(&part);
        return Err("받은 파일이 손상되었습니다 (크기 또는 SHA-1 불일치). 다시 시도하십시오.".into());
    }
    let jar = dir.join(format!("{id}.jar"));
    std::fs::rename(&part, &jar).map_err(|e| format!("파일 이름 바꾸기 실패: {e}"))?;
    Ok(jar)
}

/// 버전 id 를 정렬용 숫자로: "1.20.1" → (1, 20, 1), "fabric-loader-0.16.14-1.20.1" → (1, 20, 1)
pub fn sort_key(id: &str) -> (u32, u32, u32) {
    id.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter(|s| s.contains('.'))
        .map(|s| s.split('.').filter_map(|n| n.parse().ok()).collect::<Vec<u32>>())
        .filter(|g| g.len() >= 2 && (g[0] == 1 || g[0] >= 20))
        .last()
        .map(|g| (g[0], g[1], *g.get(2).unwrap_or(&0)))
        .unwrap_or((0, 0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn releases_only_until_oldest() {
        let m = json!({"versions": [
            {"id": "26.4-snapshot-6", "type": "snapshot", "url": "s"},
            {"id": "26.3", "type": "release", "url": "a"},
            {"id": "1.6.1", "type": "release", "url": "b"},
            {"id": "1.5.2", "type": "release", "url": "c"},
        ]});
        assert_eq!(parse_releases(&m), vec![("26.3".to_string(), "a".to_string()), ("1.6.1".to_string(), "b".to_string())]);
    }

    #[test]
    fn client_info_and_sort() {
        let meta = json!({"downloads": {"client": {"url": "https://x/client.jar", "sha1": "ab", "size": 10}}});
        assert_eq!(client_info(&meta), Some(("https://x/client.jar".into(), "ab".into(), 10)));
        assert_eq!(sort_key("fabric-loader-0.16.14-1.20.1"), (1, 20, 1));
        assert!(sort_key("26.1") > sort_key("1.21.5"));
        assert!(sort_key("1.20.1") > sort_key("1.8.9"));
    }
}
