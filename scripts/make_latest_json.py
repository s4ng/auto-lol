"""자동 업데이트용 latest.json을 만든다. 앱은 최신 GitHub 릴리스에 올린 이 파일을 읽는다.

사용: python scripts/make_latest_json.py [릴리스 노트 파일]
`pnpm tauri build`(서명 키 환경 변수 필요, AGENTS.md "릴리스 순서" 참고) 뒤에 실행한다.
결과: src-tauri/target/release/bundle/nsis/latest.json
"""

import json
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = "s4ng/auto-lol"

version = json.loads((ROOT / "src-tauri/tauri.conf.json").read_text(encoding="utf-8"))["version"]
bundle = ROOT / "src-tauri/target/release/bundle/nsis"
installer = f"Auto LoL_{version}_x64-setup.exe"
sig_path = bundle / f"{installer}.sig"
if not sig_path.exists():
    sys.exit(f"서명 파일이 없습니다: {sig_path}\n서명 키 환경 변수를 넣고 다시 빌드하세요.")

notes = Path(sys.argv[1]).read_text(encoding="utf-8").strip() if len(sys.argv) > 1 else ""
# GitHub는 올린 파일 이름의 공백을 '.'으로 바꾼다.
asset = installer.replace(" ", ".")
latest = {
    "version": version,
    "notes": notes,
    "pub_date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {
        "windows-x86_64": {
            "signature": sig_path.read_text(encoding="utf-8").strip(),
            "url": f"https://github.com/{REPO}/releases/download/v{version}/{asset}",
        }
    },
}
out = bundle / "latest.json"
out.write_text(json.dumps(latest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
print(out)
