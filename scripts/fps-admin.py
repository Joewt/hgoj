#!/usr/bin/env python3
"""Admin helper: create FPS bank/tag and assign imported problems."""
import json, os, sys, urllib.request, urllib.error, http.cookiejar

BASE = os.environ.get("API_URL", "http://127.0.0.1:8080").rstrip("/")
USER = os.environ.get("INIT_ADMIN_USERNAME", "admin")
PASS = os.environ.get("INIT_ADMIN_PASSWORD", "")
BANK_SLUG = "fps"
BANK_NAME = "开源题库"
TAG_SLUG = "freeproblemset"
TAG_NAME = "FreeProblemSet"
TAG_GROUP = "来源"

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
        with opener.open(r, timeout=120) as resp:
            return resp.status, resp.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()

st, b = req("GET", "/api/v1/auth/me")
csrf = json.loads(b)["csrf_token"]
st, b = req("POST", "/api/v1/auth/login", {"identifier": USER, "password": PASS}, csrf)
assert st == 200, b
csrf = json.loads(b)["csrf_token"]

st, b = req("GET", "/api/v1/admin/problem-banks")
banks = json.loads(b)
bank = next((x for x in banks if x["slug"] == BANK_SLUG), None)
if bank is None:
    st, b = req("POST", "/api/v1/admin/problem-banks", {
        "slug": BANK_SLUG, "name": BANK_NAME,
        "description": "来自 zhblue/freeproblemset（FreeProblemSet，LGPL-3.0 格式）的开源题目合集",
        "sort_order": 50, "is_visible": True,
    }, csrf)
    print("create bank", st, b[:200])
    assert st in (200, 201), b
    bank = json.loads(b)

st, b = req("GET", "/api/v1/admin/tags")
tags = json.loads(b)
tag = next((x for x in tags if x["slug"] == TAG_SLUG), None)
if tag is None:
    st, b = req("POST", "/api/v1/admin/tags", {
        "slug": TAG_SLUG, "name": TAG_NAME, "group_name": TAG_GROUP, "color": "blue",
    }, csrf)
    print("create tag", st, b[:200])
    assert st in (200, 201), b
    tag = json.loads(b)

print("BANK_ID", bank["id"])
print("TAG_ID", tag["id"])

if len(sys.argv) > 2 and sys.argv[1] == "assign":
    after_id = int(sys.argv[2])
    ids = []
    page = 1
    while True:
        st, b = req("GET", f"/api/v1/admin/problems?page={page}&page_size=100")
        d = json.loads(b)
        items = d["items"]
        for it in items:
            if it["id"] > after_id:
                ids.append(it["id"])
        if len(items) < 100:
            break
        page += 1
    ids = sorted(set(ids))
    print("to assign", len(ids), "ids", min(ids) if ids else None, max(ids) if ids else None)
    done = 0
    for i in range(0, len(ids), 200):
        chunk = ids[i:i+200]
        st, b = req("POST", "/api/v1/admin/problems/batch", {
            "problem_ids": chunk,
            "bank_id": bank["id"],
            "add_tag_ids": [tag["id"]],
        }, csrf)
        print("batch", i, st, b[:120])
        assert st == 200, b
        done += len(chunk)
    print("assigned", done)
