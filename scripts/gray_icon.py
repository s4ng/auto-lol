"""assets/icon.svg에서 회색 트레이 아이콘 원본(assets/icon-gray.svg)을 만든다.

사용: python scripts/gray_icon.py
그다음 Edge 헤드리스로 PNG를 렌더링한다 (AGENTS.md "아이콘" 참고).
"""

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FILTER = """  <defs>
    <filter id="gray" color-interpolation-filters="sRGB">
      <feColorMatrix type="saturate" values="0"/>
      <feComponentTransfer>
        <feFuncR type="linear" slope="0.8" intercept="0.06"/>
        <feFuncG type="linear" slope="0.8" intercept="0.06"/>
        <feFuncB type="linear" slope="0.8" intercept="0.06"/>
      </feComponentTransfer>
    </filter>
  </defs>
"""

src = (ROOT / "assets/icon.svg").read_text(encoding="utf-8")
open_tag = re.search(r"<svg[^>]*>\n", src)
assert open_tag, "svg 시작 태그를 찾지 못함"
head, body = src[: open_tag.end()], src[open_tag.end() :]
body = body.replace("</svg>", "")
out = (
    head
    + "  <!-- scripts/gray_icon.py가 icon.svg에서 만든 파일. 직접 고치지 않는다. -->\n"
    + FILTER
    + '  <g filter="url(#gray)">\n'
    + body
    + "  </g>\n</svg>\n"
)
(ROOT / "assets/icon-gray.svg").write_text(out, encoding="utf-8", newline="\n")
print("assets/icon-gray.svg 생성")
