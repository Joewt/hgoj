#!/usr/bin/env python3
"""Refresh Markdown/LaTeX text of already imported FPS problems using the latest cleaner."""
import importlib.util
import json
import os
import sys
import urllib.error
import urllib.request
import http.cookiejar

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("fps_clean", os.path.join(HERE, "import-fps-clean.py"))
fps = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fps)

BASE = os.environ.get("API_URL", "http://127.0.0.1:8080").rstrip("/")
USER = os.environ.get("INIT_ADMIN_USERNAME", "admin")
PASS = os.environ.get("INIT_ADMIN_PASSWORD", "")

jar = http.cookiejar.CookieJar()
opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))

def req(method, path, body=None, csrf=None):
    headers = {"Origin": BASE}
    data = None
    if body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = "application/json"
    if csrf:
        headers["X-CSRF-Token"] = csrf
    r = urllib.request.Request(BASE + path, data=data, headers=headers, method=method)
    try:
        with opener.open(r, timeout=60) as resp:
            return resp.status, resp.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()

st, b = req("GET", "/api/v1/auth/me")
csrf = json.loads(b)["csrf_token"]
st, b = req("POST", "/api/v1/auth/login", {"identifier": USER, "password": PASS}, csrf)
assert st == 200, b
csrf = json.loads(b)["csrf_token"]

titles = {}
page = 1
while True:
    st, b = req("GET", f"/api/v1/admin/problems?page={page}&page_size=100")
    data = json.loads(b)
    for it in data["items"]:
        titles[it["title"].strip()] = it["id"]
    if len(data["items"]) < 100:
        break
    page += 1
print("existing problems", len(titles))

blobs = fps.load_xml_blobs(sys.argv[1:])
updated = missing = failed = 0
for pack_name, raw in blobs:
    import xml.etree.ElementTree as ET
    root = ET.fromstring(raw)
    for it in root.findall(".//item"):
        title = fps.html.unescape((it.findtext("title") or "").strip())
        pid = titles.get(title)
        if not pid:
            missing += 1
            continue
        payload = {
            "statement_md": fps.clean_fps_text(it.findtext("description") or ""),
            "input_md": fps.clean_fps_text(it.findtext("input") or ""),
            "output_md": fps.clean_fps_text(it.findtext("output") or ""),
            "hint_md": fps.clean_fps_text(it.findtext("hint") or ""),
            "sample_input": (it.findtext("sample_input") or "").strip("\r"),
            "sample_output": (it.findtext("sample_output") or "").strip("\r"),
        }
        st, b = req("PATCH", f"/api/v1/admin/problems/{pid}", payload, csrf)
        if st == 200:
            updated += 1
        else:
            failed += 1
            print("FAIL", pid, title, st, b[:200])
print(f"updated={updated} missing={missing} failed={failed}")
