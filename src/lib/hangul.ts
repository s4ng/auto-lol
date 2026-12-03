// 한글 초성 검색: "ㄹㅂ" → "럼블"
const CHOSEONG = "ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ";
const BASE = 0xac00;
const LAST = 0xd7a3;

export function choseong(text: string): string {
  let out = "";
  for (const ch of text) {
    const code = ch.charCodeAt(0);
    out += code >= BASE && code <= LAST ? CHOSEONG[Math.floor((code - BASE) / 588)] : ch;
  }
  return out;
}

const isChoseongOnly = (q: string) => [...q].every((c) => CHOSEONG.includes(c));

const normalize = (s: string) => s.toLowerCase().replace(/[\s'.&]/g, "");

/** 이름(한글), 초성, 영문 alias 중 하나라도 포함하면 일치. */
export function matches(query: string, name: string, alias: string): boolean {
  const q = normalize(query);
  if (!q) return true;
  const n = normalize(name);
  if (n.includes(q) || normalize(alias).includes(q)) return true;
  return isChoseongOnly(q) && choseong(n).includes(q);
}
