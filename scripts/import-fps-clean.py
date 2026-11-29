#!/usr/bin/env python3
"""
Clean HUSTOJ FPS 1.1/1.2 XML Importer for HGOJ.
- Converts legacy HTML + pre-rendered KaTeX spans and <span class="md"> wrappers into pure Markdown + LaTeX
- Filters out problems without testdata, interactive/file-IO-only problems, or broken external <img> tags
- Idempotent (skips already imported titles)
- Uses official HGOJ Admin API (auto-computes testdata_sha256 for decoupled HTTP-cached judges)

Usage:
  API_URL=http://127.0.0.1:18080 COMPOSE_PROJECT_NAME=hgoj-demo \
    python3 scripts/import-fps-clean.py <file1.xml|zip> [file2.xml|zip ...]
"""

import html
import json
import os
import re
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
import xml.etree.ElementTree as ET
import zipfile
from html.parser import HTMLParser

BASE_URL = os.environ.get("API_URL", "http://127.0.0.1:18080").rstrip("/")
PROJECT = os.environ.get("COMPOSE_PROJECT_NAME", "hgoj-demo")
ADMIN_USER = os.environ.get("INIT_ADMIN_USERNAME", "admin")
ADMIN_PASS = os.environ.get("INIT_ADMIN_PASSWORD", "AdminPassword123")
TOGGLE_DOCKER_CAPTCHA = os.environ.get("TOGGLE_DOCKER_CAPTCHA", "auto")
MAX_SINGLE_TEST_BYTES = 30 * 1024 * 1024
MAX_ZIP_BYTES = 60 * 1024 * 1024


_MATH_SYMBOLS = {
    "times": "×", "le": "≤", "leq": "≤", "ge": "≥", "geq": "≥", "ne": "≠", "neq": "≠",
    "forall": "∀", "exists": "∃", "in": "∈", "notin": "∉", "sum": "∑", "prod": "∏",
    "sigma": "σ", "pi": "π", "mu": "μ", "lambda": "λ", "alpha": "α", "beta": "β",
    "gamma": "γ", "delta": "δ", "theta": "θ", "omega": "ω", "cdot": "·", "pm": "±",
    "mp": "∓", "infty": "∞", "rightarrow": "→", "leftarrow": "←", "to": "→",
    "sqrt": "√", "ldots": "…", "dots": "…", "cdots": "⋯", "%": "%", "{": "{", "}": "}",
    "_": "_", "&": "&", " ": " ",
}


def _normalize_math_text(s: str) -> str:
    """Normalize rendered MathML text / LaTeX to compare whether they describe the same formula."""
    s = html.unescape(s)

    def replace_command(match: re.Match) -> str:
        return _MATH_SYMBOLS.get(match.group(1), "")

    s = re.sub(r'\\([a-zA-Z]+)', replace_command, s)
    s = s.replace("−", "-")
    s = re.sub(r'[\s{}_^\\]', '', s)
    return s


def _balanced_latex(s: str) -> bool:
    depth = 0
    i = 0
    while i < len(s):
        c = s[i]
        if c == '\\':
            i += 2
            continue
        if c == '{':
            depth += 1
        elif c == '}':
            if depth == 0:
                return False
            depth -= 1
        i += 1
    return depth == 0


def extract_tex_from_katex_mathml(inner_text: str) -> str:
    """Recover original LaTeX from KaTeX's flattened mathml+annotation span text.

    LOJ and YBT put the rendered plain text directly before the original LaTeX
    inside the same ``katex-mathml`` span (e.g. ``1,21, 2`` for ``1, 2``).
    Split at the boundary where the plain prefix and the LaTeX suffix normalize
    to the same formula, preferring a boundary that starts with whitespace.
    """
    t = html.unescape(inner_text).strip()
    if not t:
        return ""
    # Duplicated compact string like "nn" or "a_ia_i".
    if len(t) >= 2 and len(t) % 2 == 0 and t[: len(t) // 2] == t[len(t) // 2 :]:
        return t[: len(t) // 2]
    candidates = []
    for split_pos in range(1, len(t)):
        prefix = t[:split_pos]
        suffix = t[split_pos:]
        # The plain-text prefix never contains LaTeX syntax.
        if not prefix or re.search(r'[\\_^{}]', prefix):
            continue
        if not _balanced_latex(suffix):
            continue
        normalized_prefix = _normalize_math_text(prefix)
        if normalized_prefix and normalized_prefix == _normalize_math_text(suffix):
            candidates.append((split_pos, suffix))
    if candidates:
        spaced = [item for item in candidates if item[1][:1].isspace()]
        pool = spaced or candidates
        _, suffix = max(pool, key=lambda item: item[0])
        return suffix.strip()
    # Fallback for older MathML dumps that separate plain text and LaTeX with a space.
    if " " in t:
        first, rest = t.split(" ", 1)
        rest = rest.strip()
        if rest:
            return rest
        return first
    return t


def replace_katex_blocks(src: str) -> str:
    """Replace <span class="katex-display"> and <span class="katex"> HTML blocks with $$...$$ / $...$."""
    # Walk nested <span> tags cleanly so regex never under- or over-matches
    out = []
    i = 0
    n = len(src)
    span_open_re = re.compile(r'<span\b([^>]*)>', re.I)

    while i < n:
        m = span_open_re.search(src, i)
        if not m:
            out.append(src[i:])
            break
        attrs = m.group(1)
        is_display = bool(re.search(r'class=["\'][^"\']*\bkatex-display\b', attrs, re.I))
        is_katex = is_display or bool(re.search(r'class=["\'][^"\']*\bkatex\b', attrs, re.I))
        if not is_katex:
            out.append(src[i : m.end()])
            i = m.end()
            continue

        out.append(src[i : m.start()])
        # Find matching closing </span>
        depth = 1
        j = m.end()
        while j < n and depth > 0:
            next_open = src.find("<span", j)
            next_close = src.find("</span>", j)
            if next_close == -1:
                j = n
                break
            if next_open != -1 and next_open < next_close:
                depth += 1
                j = next_open + 5
            else:
                depth -= 1
                j = next_close + 7

        block = src[m.start() : j]
        mm = re.search(r'<span[^>]*class=["\'][^"\']*katex-mathml[^"\']*["\'][^>]*>(.*?)</span>', block, re.S | re.I)
        if mm:
            # Strip any inner MathML tags if present, keeping annotation if found
            ann = re.search(r'<annotation[^>]*>(.*?)</annotation>', mm.group(1), re.S | re.I)
            if ann:
                tex = html.unescape(ann.group(1)).strip()
            else:
                plain = re.sub(r'<[^>]+>', '', mm.group(1))
                tex = extract_tex_from_katex_mathml(plain)
            if tex:
                # Escape HTML-significant characters inside the formula so the
                # subsequent HTML parser does not treat LaTeX such as `<p` as a tag.
                safe_tex = tex.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
                if is_display:
                    out.append(f"\n\n$$\n{safe_tex}\n$$\n\n")
                else:
                    out.append(f" ${safe_tex}$ ")
        i = j
    return "".join(out)


class HtmlToMarkdown(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.parts = []
        self.in_pre = False
        self.in_code = False
        self.in_style_or_script = False
        self.list_stack = []  # ('ul' | 'ol', counter)

    def handle_starttag(self, tag, attrs):
        t = tag.lower()
        if t in ("style", "script", "link"):
            self.in_style_or_script = True
            return
        if t in ("h1", "h2", "h3", "h4"):
            level = int(t[1])
            self.parts.append("\n\n" + "#" * level + " ")
        elif t == "p":
            self.parts.append("\n\n")
        elif t == "br":
            self.parts.append("\n")
        elif t in ("strong", "b"):
            self.parts.append("**")
        elif t in ("em", "i"):
            self.parts.append("*")
        elif t == "pre":
            self.in_pre = True
            self.parts.append("\n\n```\n")
        elif t == "code":
            if not self.in_pre:
                self.in_code = True
                self.parts.append("`")
        elif t == "ul":
            self.list_stack.append(["ul", 0])
            self.parts.append("\n")
        elif t == "ol":
            self.list_stack.append(["ol", 0])
            self.parts.append("\n")
        elif t == "li":
            if self.list_stack:
                kind, cnt = self.list_stack[-1]
                cnt += 1
                self.list_stack[-1][1] = cnt
                prefix = f"{cnt}. " if kind == "ol" else "- "
            else:
                prefix = "- "
            self.parts.append(f"\n{prefix}")
        elif t == "blockquote":
            self.parts.append("\n\n> ")
        elif t == "tr":
            self.parts.append("\n")
        elif t in ("td", "th"):
            self.parts.append(" | ")

    def handle_endtag(self, tag):
        t = tag.lower()
        if t in ("style", "script", "link"):
            self.in_style_or_script = False
            return
        if t in ("h1", "h2", "h3", "h4", "p"):
            self.parts.append("\n\n")
        elif t in ("strong", "b"):
            self.parts.append("**")
        elif t in ("em", "i"):
            self.parts.append("*")
        elif t == "pre":
            self.in_pre = False
            self.parts.append("\n```\n\n")
        elif t == "code":
            if not self.in_pre:
                self.in_code = False
                self.parts.append("`")
        elif t in ("ul", "ol"):
            if self.list_stack:
                self.list_stack.pop()
            self.parts.append("\n\n")

    def handle_data(self, data):
        if self.in_style_or_script:
            return
        self.parts.append(data)

    def get_markdown(self) -> str:
        text = "".join(self.parts)
        text = re.sub(r'[ \t]+\n', '\n', text)
        text = re.sub(r'\n{3,}', '\n\n', text)
        return text.strip()


def clean_fps_text(raw: str) -> str:
    if not raw:
        return ""
    s = html.unescape(raw).strip()
    if not s:
        return ""

    # Fast path for HUSTOJ markdown wrappers (<span class="md">...</span>)
    md_wrap = re.match(r'^<span\s+class=["\'][^"\']*\bmd\b[^"\']*["\'][^>]*>([\s\S]*?)</span>$', s, re.I)
    if md_wrap:
        inner = html.unescape(md_wrap.group(1)).strip()
        # Clean stray inline HTML breaks if any
        inner = re.sub(r'<br\s*/?>', '\n', inner, flags=re.I)
        return re.sub(r'\n{3,}', '\n\n', inner).strip()

    # If it looks like HTML, first recover KaTeX formulas then convert HTML -> Markdown
    if re.search(r'<(div|p|span|br|ul|ol|li|pre|code|table|strong|em|link|h[1-6])\b', s, re.I):
        s = re.sub(r'<link[^>]*>', '', s, flags=re.I)
        s = replace_katex_blocks(s)
        parser = HtmlToMarkdown()
        parser.feed(s)
        s = parser.get_markdown()
        # Clean extra spaces around inline $...$
        s = re.sub(r' {2,}', ' ', s)
        return s.strip()

    return s


def parse_limit_ms(elem) -> int:
    if elem is None or not (elem.text or "").strip():
        return 1000
    unit = (elem.attrib.get("unit") or "s").strip().lower()
    try:
        val = float(elem.text.strip())
    except ValueError:
        return 1000
    ms = val if unit == "ms" else val * 1000.0
    return max(100, min(300_000, int(round(ms))))


def parse_limit_kb(elem) -> int:
    if elem is None or not (elem.text or "").strip():
        return 131072
    unit = (elem.attrib.get("unit") or "mb").strip().lower()
    try:
        val = float(elem.text.strip())
    except ValueError:
        return 131072
    kb = val if unit == "kb" else val * 1024.0
    return max(1024, min(1_048_576, int(round(kb))))


class AdminClient:
    def __init__(self, base_url: str):
        self.base_url = base_url
        self.jar = urllib.request.HTTPCookieProcessor()
        self.opener = urllib.request.build_opener(self.jar)
        self.csrf = ""

    def request(self, method: str, path: str, json_body=None, raw_body=None, content_type=None):
        headers = {"Origin": self.base_url}
        if self.csrf and method not in ("GET", "HEAD", "OPTIONS"):
            headers["X-CSRF-Token"] = self.csrf
        data = None
        if json_body is not None:
            data = json.dumps(json_body).encode("utf-8")
            headers["Content-Type"] = "application/json"
        elif raw_body is not None:
            data = raw_body
            if content_type:
                headers["Content-Type"] = content_type
        req = urllib.request.Request(f"{self.base_url}{path}", data=data, headers=headers, method=method)
        try:
            with self.opener.open(req, timeout=60) as resp:
                return resp.status, resp.read()
        except urllib.error.HTTPError as e:
            return e.code, e.read()

    def login(self):
        st, body = self.request("GET", "/api/v1/auth/me")
        assert st == 200, f"auth/me failed: {st}"
        self.csrf = json.loads(body)["csrf_token"]
        st, body = self.request("POST", "/api/v1/auth/login", {"identifier": ADMIN_USER, "password": ADMIN_PASS})
        assert st == 200, f"admin login failed: {st} {body}"
        self.csrf = json.loads(body)["csrf_token"]

    def upload_multipart(self, path: str, filename: str, content: bytes, mime: str):
        boundary = "----HgojFpsImportBoundary314159"
        parts = [
            f"--{boundary}\r\n".encode(),
            f'Content-Disposition: form-data; name="file"; filename="{filename}"\r\n'.encode(),
            f"Content-Type: {mime}\r\n\r\n".encode(),
            content,
            f"\r\n--{boundary}--\r\n".encode(),
        ]
        return self.request("POST", path, raw_body=b"".join(parts), content_type=f"multipart/form-data; boundary={boundary}")


def set_captcha(enabled: bool):
    val = "true" if enabled else "false"
    subprocess.run(
        [
            "docker", "compose", "-p", PROJECT,
            "-f", "deploy/docker-compose.yml",
            "-f", "deploy/docker-compose.demo.yml",
            "exec", "-T", "postgres",
            "psql", "-U", "hgoj", "-d", "hgoj", "-c",
            f"INSERT INTO settings (key, value) VALUES ('site.captcha_enabled', '{val}'::jsonb) "
            f"ON CONFLICT (key) DO UPDATE SET value = '{val}'::jsonb;",
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )


def load_xml_blobs(paths):
    blobs = []
    for p in paths:
        if p.lower().endswith(".zip"):
            with zipfile.ZipFile(p) as zf:
                for name in zf.namelist():
                    if name.lower().endswith(".xml") and not name.startswith("__MACOSX"):
                        blobs.append((f"{os.path.basename(p)}/{name}", zf.read(name)))
        else:
            with open(p, "rb") as f:
                blobs.append((os.path.basename(p), f.read()))
    return blobs


def infer_pack_source(pack_name: str, item_source: str) -> str:
    cleaned = clean_fps_text(item_source)
    if cleaned and len(cleaned) <= 80:
        return cleaned
    lower = pack_name.lower()
    if "csp" in lower:
        return "CSP-S 2024 提高级"
    if "ybt" in lower or "一本通" in pack_name:
        return "信息学奥赛一本通"
    if "loj" in lower:
        return "LibreOJ 开源题库"
    return "FreeProblemSet 开源题库"


def should_toggle_local_captcha() -> bool:
    if TOGGLE_DOCKER_CAPTCHA == "0":
        return False
    if TOGGLE_DOCKER_CAPTCHA == "1":
        return True
    return "127.0.0.1" in BASE_URL or "localhost" in BASE_URL


def main():
    if len(sys.argv) < 2:
        print("Usage: python3 scripts/import-fps-clean.py <pack1.xml|zip> [...]")
        sys.exit(1)

    dry_run = "--dry-run" in sys.argv
    files = [a for a in sys.argv[1:] if a != "--dry-run"]
    blobs = load_xml_blobs(files)

    if dry_run:
        for pack_name, data in blobs:
            tree = ET.fromstring(data)
            for it in tree.findall(".//item")[:2]:
                title = html.unescape((it.findtext("title") or "").strip())
                desc = clean_fps_text(it.findtext("description") or "")
                print(f"=== [{pack_name}] {title} ===\n{desc[:450]}\n")
        return

    toggled = should_toggle_local_captcha()
    if toggled:
        set_captcha(False)
    try:
        client = AdminClient(BASE_URL)
        client.login()

        # Load existing titles across all pages for deduplication
        existing_titles = set()
        page = 1
        while True:
            st, body = client.request("GET", f"/api/v1/admin/problems?page={page}&page_size=100")
            assert st == 200, f"list problems failed: {st}"
            data = json.loads(body)
            items = data["items"]
            for it in items:
                existing_titles.add(it["title"].strip())
            if len(items) < 100:
                break
            page += 1

        total_imported = 0
        total_skipped_dup = 0
        total_skipped_filter = 0
        total_failed = 0

        for pack_name, raw_xml in blobs:
            print(f"\n==> Processing {pack_name} ({len(raw_xml) / 1024 / 1024:.2f} MB)...")
            tree = ET.fromstring(raw_xml)
            items = tree.findall(".//item")
            pack_imported = 0

            for it in items:
                title = html.unescape((it.findtext("title") or "").strip())
                if not title:
                    total_skipped_filter += 1
                    continue
                if title in existing_titles:
                    total_skipped_dup += 1
                    continue

                raw_desc = html.unescape(it.findtext("description") or "")
                ins = [(e.text or "") for e in it.findall("test_input")]
                outs = [(e.text or "") for e in it.findall("test_output")]
                pair_count = min(len(ins), len(outs))

                # Filter out empty testdata, external broken images, interactive/file-IO-only tasks
                if pair_count == 0:
                    total_skipped_filter += 1
                    continue
                if "<img" in raw_desc.lower():
                    total_skipped_filter += 1
                    continue
                if any(k in raw_desc for k in ("交互题", "文件输入输出", "提交答案")):
                    total_skipped_filter += 1
                    continue

                # Build compressed ZIP of valid-size testcases
                valid_pairs = []
                for idx in range(pair_count):
                    ib = ins[idx].encode("utf-8")
                    ob = outs[idx].encode("utf-8")
                    if len(ib) <= MAX_SINGLE_TEST_BYTES and len(ob) <= MAX_SINGLE_TEST_BYTES:
                        valid_pairs.append((ib, ob))
                if not valid_pairs:
                    total_skipped_filter += 1
                    continue

                with tempfile.SpooledTemporaryFile() as sp:
                    with zipfile.ZipFile(sp, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
                        for idx, (ib, ob) in enumerate(valid_pairs, start=1):
                            zf.writestr(f"{idx:02d}.in", ib)
                            zf.writestr(f"{idx:02d}.out", ob)
                    sp.seek(0)
                    zip_bytes = sp.read()

                if len(zip_bytes) > MAX_ZIP_BYTES:
                    print(f"   [Skip] '{title}': zip {len(zip_bytes)/1024/1024:.1f}MB exceeds 60MB limit")
                    total_skipped_filter += 1
                    continue

                spj_el = it.find("spj")
                spj_code = (spj_el.text or "").strip() if spj_el is not None else ""
                spj_lang = (spj_el.attrib.get("language") or "C++") if spj_el is not None else ""
                has_spj = bool(spj_code)

                desc_md = clean_fps_text(it.findtext("description") or "")
                inp_md = clean_fps_text(it.findtext("input") or "")
                out_md = clean_fps_text(it.findtext("output") or "")
                hint_md = clean_fps_text(it.findtext("hint") or "")
                sample_in = (it.findtext("sample_input") or "").strip("\r")
                sample_out = (it.findtext("sample_output") or "").strip("\r")
                source = infer_pack_source(pack_name, it.findtext("source") or "")

                st, body = client.request("POST", "/api/v1/admin/problems", {
                    "title": title,
                    "statement_md": desc_md,
                    "input_md": inp_md,
                    "output_md": out_md,
                    "sample_input": sample_in,
                    "sample_output": sample_out,
                    "hint_md": hint_md,
                    "source": source,
                    "time_limit_ms": parse_limit_ms(it.find("time_limit")),
                    "memory_limit_kb": parse_limit_kb(it.find("memory_limit")),
                    "is_special_judge": has_spj,
                    "is_visible": True,
                })
                if st != 201:
                    print(f"   [Fail] create '{title}': HTTP {st} {body[:200]}")
                    total_failed += 1
                    continue

                pid = json.loads(body)["id"]
                st, td_body = client.upload_multipart(
                    f"/api/v1/admin/problems/{pid}/testdata",
                    f"problem_{pid}.zip",
                    zip_bytes,
                    "application/zip",
                )
                if st != 200:
                    print(f"   [Fail] testdata #{pid} '{title}': HTTP {st} {td_body[:200]}")
                    client.request("DELETE", f"/api/v1/admin/problems/{pid}")
                    total_failed += 1
                    continue

                if has_spj:
                    ext = "c" if spj_lang.lower() == "c" else "cc"
                    st_spj, spj_body = client.upload_multipart(
                        f"/api/v1/admin/problems/{pid}/spj",
                        f"spj.{ext}",
                        spj_code.encode("utf-8"),
                        "text/plain",
                    )
                    if st_spj != 200 or not json.loads(spj_body).get("compiled"):
                        # If legacy SPJ failed to compile, turn off is_special_judge flag only if standard outputs exist,
                        # or hide so users don't hit internal_error
                        client.request("PATCH", f"/api/v1/admin/problems/{pid}", {"is_visible": False})
                        print(f"   [Warn] #{pid} '{title}' SPJ compile failed -> marked hidden")

                existing_titles.add(title)
                pack_imported += 1
                total_imported += 1
                if pack_imported <= 5 or pack_imported % 25 == 0:
                    print(f"   Imported #{pid:<3} {title} ({len(valid_pairs)} cases)")

            print(f"   Pack summary: imported {pack_imported} problems from {pack_name}")

        print(
            f"\n✅ Open-source FPS import complete! "
            f"imported={total_imported}, skipped_dup={total_skipped_dup}, "
            f"skipped_filtered={total_skipped_filter}, failed={total_failed}"
        )
    finally:
        if toggled:
            set_captcha(True)


if __name__ == "__main__":
    main()
