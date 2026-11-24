// exe 파일에 앱 아이콘을 넣는다 (탐색기·시작 메뉴·검색 결과에 보이는 아이콘)
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "마크 팩 스튜디오");
        res.set("FileDescription", "마크 팩 스튜디오");
        res.compile().expect("아이콘 리소스 컴파일 실패");
    }
}
