"""LCU 이벤트 기록(JSONL)에서 개인 식별 정보를 지워 테스트 fixture로 만든다.

사용: python scripts/anonymize_events.py <입력.jsonl> <출력.jsonl>
"""
import json
import sys

STRIP = {
    "gameName": "", "tagLine": "", "puuid": "", "summonerId": 0,
    "obfuscatedPuuid": "", "obfuscatedSummonerId": 0, "playerAlias": "",
    "internalName": "", "gameId": 0,
}
DROP = {"chatDetails"}


def scrub(v):
    if isinstance(v, dict):
        return {k: (STRIP[k] if k in STRIP else scrub(x)) for k, x in v.items() if k not in DROP}
    if isinstance(v, list):
        return [scrub(x) for x in v]
    return v


def main(src, dst):
    t0 = None
    with open(src, encoding="utf-8") as f, open(dst, "w", encoding="utf-8", newline="\n") as out:
        for line in f:
            e = json.loads(line)
            t0 = e["ts"] if t0 is None else t0
            e["ts"] -= t0  # 상대 시간(ms)
            out.write(json.dumps(scrub(e), ensure_ascii=False, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
