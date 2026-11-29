#!/usr/bin/env python3
"""
HGOJ Multi-Replica Contest Stress Test
Simulates realistic high-frequency contest traffic:
  1. 24 contestants submitting mixed C++/Python solutions (AC/WA/CE/TLE/RE) into an active contest
  2. 32 concurrent readers hammering contest scoreboard, contest submissions, status page, problems,
     SPA index, stats overview, and admin judge overview simultaneously
  3. Live SSE streams concurrently observing judging results across multiple API replicas
  4. Distributed Redis rate-limiter verification across multi-replica API (10/min -> 429)
  5. Full post-storm consistency checks (100% finished, 0 stuck, 0 5xx, verdict accuracy, cache hit rate)
"""

import concurrent.futures
import http.client
import json
import os
import random
import statistics
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
import zipfile
from collections import Counter, defaultdict

BASE_URL = os.environ.get("API_URL", "http://127.0.0.1:18080").rstrip("/")
PROJECT = os.environ.get("COMPOSE_PROJECT_NAME", "hgoj-demo")
CONTESTANT_COUNT = int(os.environ.get("STRESS_CONTESTANTS", "24"))
SUBS_PER_CONTESTANT = int(os.environ.get("STRESS_SUBS_PER_USER", "6"))  # 24 * 6 = 144 real submissions
READER_WORKERS = int(os.environ.get("STRESS_READERS", "32"))
MIN_STRESS_SECS = int(os.environ.get("STRESS_DURATION_SECS", "25"))


class SessionClient:
    def __init__(self, base_url: str):
        self.base_url = base_url
        self.cookie_jar = urllib.request.HTTPCookieProcessor()
        self.opener = urllib.request.build_opener(self.cookie_jar)
        self.csrf = ""

    def request(self, method: str, path: str, json_body=None, raw_body=None, content_type=None, timeout=20):
        url = f"{self.base_url}{path}"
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
        req = urllib.request.Request(url, data=data, headers=headers, method=method)
        t0 = time.perf_counter()
        try:
            with self.opener.open(req, timeout=timeout) as resp:
                body = resp.read()
                dt_ms = (time.perf_counter() - t0) * 1000.0
                return resp.status, body, dt_ms
        except urllib.error.HTTPError as e:
            body = e.read()
            dt_ms = (time.perf_counter() - t0) * 1000.0
            return e.code, body, dt_ms
        except Exception as e:
            dt_ms = (time.perf_counter() - t0) * 1000.0
            return 0, str(e).encode("utf-8"), dt_ms

    def get_json(self, path: str):
        st, body, dt = self.request("GET", path)
        return st, (json.loads(body) if body and st > 0 else None), dt

    def post_json(self, path: str, payload):
        st, body, dt = self.request("POST", path, json_body=payload)
        parsed = None
        if body:
            try:
                parsed = json.loads(body)
            except Exception:
                parsed = body.decode("utf-8", errors="replace")
        return st, parsed, dt

    def put_json(self, path: str, payload):
        st, body, dt = self.request("PUT", path, json_body=payload)
        parsed = None
        if body:
            try:
                parsed = json.loads(body)
            except Exception:
                parsed = body.decode("utf-8", errors="replace")
        return st, parsed, dt

    def init_csrf(self):
        st, data, _ = self.get_json("/api/v1/auth/me")
        assert st == 200 and data, f"auth/me failed: {st}"
        self.csrf = data["csrf_token"]

    def login(self, identifier: str, password: str):
        self.init_csrf()
        st, data, _ = self.post_json("/api/v1/auth/login", {"identifier": identifier, "password": password})
        assert st == 200 and data, f"login failed for {identifier}: {st} {data}"
        self.csrf = data["csrf_token"]

    def register(self, username: str, password: str):
        self.init_csrf()
        st, data, _ = self.post_json(
            "/api/v1/auth/register",
            {
                "username": username,
                "email": f"{username}@stress.local",
                "nickname": username,
                "password": password,
            },
        )
        assert st == 201 and data, f"register failed for {username}: {st} {data}"
        self.csrf = data["csrf_token"]

    def upload_zip(self, path: str, zip_bytes: bytes, filename="data.zip"):
        boundary = "----HgojStressBoundary7MA4YWxkTrZu0gW"
        parts = [
            f"--{boundary}\r\n".encode(),
            f'Content-Disposition: form-data; name="file"; filename="{filename}"\r\n'.encode(),
            b"Content-Type: application/zip\r\n\r\n",
            zip_bytes,
            f"\r\n--{boundary}--\r\n".encode(),
        ]
        body = b"".join(parts)
        return self.request("POST", path, raw_body=body, content_type=f"multipart/form-data; boundary={boundary}")

    def cookie_header(self) -> str:
        pairs = []
        for c in self.cookie_jar.cookiejar:
            pairs.append(f"{c.name}={c.value}")
        return "; ".join(pairs)


def make_zip(files: dict) -> bytes:
    with tempfile.SpooledTemporaryFile() as sp:
        with zipfile.ZipFile(sp, "w", zipfile.ZIP_DEFLATED) as zf:
            for name, content in files.items():
                zf.writestr(name, content)
        sp.seek(0)
        return sp.read()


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


def pct(vals, p):
    if not vals:
        return 0.0
    s = sorted(vals)
    idx = min(len(s) - 1, max(0, int(round((p / 100.0) * (len(s) - 1)))))
    return s[idx]


def consume_sse_submission(base_url: str, cookie: str, sub_id: int, timeout: float = 45.0):
    parsed = urllib.parse.urlparse(base_url)
    conn = http.client.HTTPConnection(parsed.hostname, parsed.port or 80, timeout=timeout)
    t0 = time.perf_counter()
    progress_events = 0
    finished_ev = None
    try:
        conn.request("GET", f"/api/v1/submissions/{sub_id}/events", headers={"Cookie": cookie})
        resp = conn.getresponse()
        if resp.status != 200:
            return False, progress_events, None, (time.perf_counter() - t0) * 1000.0
        cur_event = ""
        while True:
            raw_line = resp.readline()
            if not raw_line:
                break
            line = raw_line.decode("utf-8", errors="replace").strip()
            if line.startswith("event:"):
                cur_event = line[6:].strip()
            elif line.startswith("data:"):
                payload = line[5:].strip()
                if cur_event == "progress":
                    progress_events += 1
                elif cur_event == "finished":
                    finished_ev = json.loads(payload)
                    break
        return finished_ev is not None, progress_events, finished_ev, (time.perf_counter() - t0) * 1000.0
    except Exception:
        return False, progress_events, None, (time.perf_counter() - t0) * 1000.0
    finally:
        conn.close()


# Problem solutions with deterministic expected verdicts
CPP_AB_AC = '#include <iostream>\nint main(){long long a,b; if(std::cin>>a>>b) std::cout<<(a+b)<<"\\n";}\n'
CPP_AB_WA = '#include <iostream>\nint main(){long long a,b; if(std::cin>>a>>b) std::cout<<(a+b+1)<<"\\n";}\n'
CPP_CE = 'int main( { broken_syntax\n'
CPP_RE = 'int main(){ int *p = nullptr; *p = 1; return 0; }\n'
CPP_TLE = 'int main(){ volatile unsigned long long x=0; while(1) x++; }\n'
PY_AB_AC = 'a, b = map(int, input().split())\nprint(a + b)\n'
PY_SUM_AC = 'n = int(input())\nprint(sum(map(int, input().split())))\n'
CPP_SUM_AC = '#include <iostream>\nint main(){int n; std::cin>>n; long long s=0,x; for(int i=0;i<n;i++){std::cin>>x; s+=x;} std::cout<<s<<"\\n";}\n'
CPP_SUM_WA = '#include <iostream>\nint main(){int n; std::cin>>n; std::cout<<0<<"\\n";}\n'


def main():
    run_tag = int(time.time())
    print("=" * 72)
    print(f"  HGOJ Multi-Replica Contest Stress Test (target={BASE_URL})")
    print(f"  Contestants={CONTESTANT_COUNT}, Subs/User={SUBS_PER_CONTESTANT} "
          f"(Total={CONTESTANT_COUNT * SUBS_PER_CONTESTANT}), Readers={READER_WORKERS}")
    print("=" * 72)

    set_captcha(False)
    try:
        admin = SessionClient(BASE_URL)
        admin.login("admin", "AdminPassword123")

        # 0. Check pre-test cluster overview
        st, ov0, _ = admin.get_json("/api/v1/admin/judges/overview")
        assert st == 200 and ov0, f"overview failed: {st}"
        print(f"[Setup] Cluster online: api_replicas={ov0['api_replicas_online']}, "
              f"redis={ov0['redis_enabled']}, judges={ov0['nodes_online']}, slots={ov0['total_concurrency']}")
        assert ov0["redis_enabled"] is True
        assert ov0["api_replicas_online"] >= 2
        assert ov0["nodes_online"] >= 2

        # 1. Create 2 stress problems with 5 testcases each + active contest
        st, p1, _ = admin.post_json("/api/v1/admin/problems", {
            "title": f"Stress A+B #{run_tag}",
            "statement_md": "Output a + b.",
            "sample_input": "1 2\n",
            "sample_output": "3\n",
            "time_limit_ms": 600,
            "memory_limit_kb": 65536,
            "is_special_judge": False,
            "is_visible": True,
        })
        assert st == 201, f"create p1 failed: {st} {p1}"
        p1_id = p1["id"]
        z1 = make_zip({
            f"0{i}.in": f"{i * 100} {i * 23}\n" for i in range(1, 6)
        } | {
            f"0{i}.out": f"{i * 123}\n" for i in range(1, 6)
        })
        st, _, _ = admin.upload_zip(f"/api/v1/admin/problems/{p1_id}/testdata", z1)
        assert st == 200, f"upload z1 failed: {st}"

        st, p2, _ = admin.post_json("/api/v1/admin/problems", {
            "title": f"Stress Array Sum #{run_tag}",
            "statement_md": "Sum n integers.",
            "sample_input": "3\n1 2 3\n",
            "sample_output": "6\n",
            "time_limit_ms": 600,
            "memory_limit_kb": 65536,
            "is_special_judge": False,
            "is_visible": True,
        })
        assert st == 201, f"create p2 failed: {st} {p2}"
        p2_id = p2["id"]
        z2 = make_zip({
            f"0{i}.in": f"{i}\n" + " ".join(str(k) for k in range(1, i + 1)) + "\n" for i in range(1, 6)
        } | {
            f"0{i}.out": f"{i * (i + 1) // 2}\n" for i in range(1, 6)
        })
        st, _, _ = admin.upload_zip(f"/api/v1/admin/problems/{p2_id}/testdata", z2)
        assert st == 200, f"upload z2 failed: {st}"

        now = time.time()
        start_iso = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(now - 60))
        end_iso = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(now + 7200))
        st, contest, _ = admin.post_json("/api/v1/admin/contests", {
            "title": f"High-Load Stress Contest #{run_tag}",
            "description_md": "Automated multi-replica stress test contest.",
            "start_at": start_iso,
            "end_at": end_iso,
            "scoring_rule": "acm",
            "is_public": True,
            "is_visible": True,
        })
        assert st == 201, f"create contest failed: {st} {contest}"
        cid = contest["id"]
        st, _, _ = admin.put_json(f"/api/v1/admin/contests/{cid}/problems", {
            "problems": [
                {"problem_id": p1_id, "label": "A", "ordinal": 1},
                {"problem_id": p2_id, "label": "B", "ordinal": 2},
            ]
        })
        assert st == 200, f"set contest problems failed: {st}"

        # 2. Batch-generate 24 contestants via Admin API (bypassing register IP rate limit cleanly)
        st, gen_res, _ = admin.post_json("/api/v1/admin/users/batch-generate", {
            "prefix": f"st{run_tag % 10000}_",
            "count": CONTESTANT_COUNT + 1,  # +1 for distributed rate-limit verification
            "start_index": 1,
            "school": "StressLab",
        })
        assert st == 201 and gen_res, f"batch generate failed: {st} {gen_res}"
        creds = gen_res["users"]

        print(f"[Setup] Contest #{cid} (Problems A=#{p1_id}, B=#{p2_id}) + {len(creds)} users ready. Logging in...")

        def login_user(cred):
            c = SessionClient(BASE_URL)
            c.login(cred["username"], cred["password"])
            return cred["username"], c

        with concurrent.futures.ThreadPoolExecutor(max_workers=12) as ex:
            logged_in = list(ex.map(login_user, creds))

        rate_limit_user_name, rate_limit_client = logged_in[-1]
        contestants = logged_in[:-1]

        # 3. Verify Redis Global Distributed Rate Limiter (10 submits/min across 2 API replicas)
        print("[Check] Testing global Redis rate limit (12 rapid submits on 1 user across 2 API replicas)...")
        rl_statuses = []
        rl_sub_ids = []
        for _ in range(12):
            st, data, _ = rate_limit_client.post_json("/api/v1/submissions", {
                "problem_id": p1_id,
                "contest_id": cid,
                "language_id": 1,
                "source": CPP_AB_AC,
            })
            rl_statuses.append(st)
            if st == 201 and isinstance(data, dict):
                rl_sub_ids.append(data["id"])
        c201 = rl_statuses.count(201)
        c429 = rl_statuses.count(429)
        print(f"        Rate limit distribution: 201={c201}, 429={c429} (expected exact 10x201 + 2x429)")
        assert c201 == 10 and c429 == 2, f"Distributed rate limiter mismatch! statuses={rl_statuses}"

        # 4. Launch Concurrent Contest Storm: Submissions + Live SSE + Heavy Webpage/API Refreshes
        stop_readers = threading.Event()
        read_stats_lock = threading.Lock()
        read_latencies = defaultdict(list)
        read_statuses = defaultdict(Counter)

        write_lock = threading.Lock()
        write_latencies = []
        write_statuses = Counter()
        submitted_records = []  # (sub_id, expected_result)
        sse_results = []  # (ok, progress_cnt, dt_ms)

        read_endpoints = [
            ("GET / (SPA)", "/"),
            ("GET scoreboard", f"/api/v1/contests/{cid}/scoreboard"),
            ("GET contest_subs", f"/api/v1/contests/{cid}/submissions?page=1&page_size=20"),
            ("GET contest_detail", f"/api/v1/contests/{cid}"),
            ("GET contest_probs", f"/api/v1/contests/{cid}/problems"),
            ("GET global_status", "/api/v1/submissions?page=1&page_size=20"),
            ("GET problem_list", "/api/v1/problems?page=1&page_size=20"),
            ("GET problem_detail", f"/api/v1/problems/{p1_id}"),
            ("GET stats_overview", "/api/v1/stats/overview"),
            ("GET admin_judges", "/api/v1/admin/judges/overview"),
        ]

        # Weighted distribution mimicking real contest: heavy scoreboard + status + contest_subs refresh!
        weighted_endpoints = (
            [read_endpoints[1]] * 5 +  # scoreboard (heaviest!)
            [read_endpoints[2]] * 4 +  # contest submissions
            [read_endpoints[5]] * 3 +  # global status
            [read_endpoints[0]] * 2 +  # SPA index
            [read_endpoints[3], read_endpoints[4], read_endpoints[6], read_endpoints[7], read_endpoints[8]] +
            [read_endpoints[9]] * 2    # admin judge monitor
        )

        def reader_worker(worker_idx: int):
            # Admin cookie for admin endpoint; contestant cookie for others
            client = admin if (worker_idx % 8 == 0) else contestants[worker_idx % len(contestants)][1]
            rng = random.Random(run_tag + worker_idx)
            local_lat = defaultdict(list)
            local_st = defaultdict(Counter)
            while not stop_readers.is_set():
                label, path = rng.choice(weighted_endpoints)
                if label == "GET admin_judges" and client is not admin:
                    label, path = read_endpoints[1]  # scoreboard instead
                st, _, dt = client.request("GET", path, timeout=15)
                local_lat[label].append(dt)
                local_st[label][st] += 1
            with read_stats_lock:
                for k, v in local_lat.items():
                    read_latencies[k].extend(v)
                for k, v in local_st.items():
                    read_statuses[k].update(v)

        # Build realistic contest submission mix per contestant
        submission_plan = [
            (p1_id, 1, CPP_AB_WA, "wrong_answer"),
            (p1_id, 1, CPP_AB_AC, "accepted"),
            (p2_id, 6, PY_SUM_AC, "accepted"),
            (p2_id, 1, CPP_SUM_WA, "wrong_answer"),
            (p1_id, 1, CPP_CE, "compile_error"),
            (p2_id, 1, CPP_SUM_AC, "accepted"),
        ]
        # Sprinkle a few TLE/RE into 2 contestants so sandbox kill paths are stressed too
        extra_hard_cases = [
            (p1_id, 1, CPP_RE, "runtime_error"),
            (p1_id, 1, CPP_TLE, "time_limit_exceeded"),
            (p1_id, 6, PY_AB_AC, "accepted"),
        ]

        def contestant_worker(idx_and_pair):
            idx, (_uname, client) = idx_and_pair
            rng = random.Random(run_tag * 31 + idx)
            # Small jitter so all 24 burst intensely within first ~10s
            time.sleep(rng.uniform(0.0, 0.8))
            for step in range(SUBS_PER_CONTESTANT):
                if idx < 3 and step == 4:
                    pid, lang_id, src, expected = extra_hard_cases[idx % len(extra_hard_cases)]
                else:
                    pid, lang_id, src, expected = submission_plan[step % len(submission_plan)]
                st, data, dt = client.post_json("/api/v1/submissions", {
                    "problem_id": pid,
                    "contest_id": cid,
                    "language_id": lang_id,
                    "source": src,
                })
                with write_lock:
                    write_latencies.append(dt)
                    write_statuses[st] += 1
                if st == 201 and isinstance(data, dict):
                    sid = data["id"]
                    with write_lock:
                        submitted_records.append((sid, expected))
                    # 25% of submissions subscribe via live SSE concurrently!
                    if (idx + step) % 4 == 0:
                        ok, pcnt, fev, sse_ms = consume_sse_submission(BASE_URL, client.cookie_header(), sid)
                        with write_lock:
                            sse_results.append((ok, pcnt, fev.get("result") if fev else None, expected, sse_ms))
                time.sleep(rng.uniform(0.15, 0.55))

        print("[Storm] Starting concurrent submission burst + webpage/API refresh storm...")
        storm_t0 = time.perf_counter()

        reader_pool = concurrent.futures.ThreadPoolExecutor(max_workers=READER_WORKERS)
        reader_futures = [reader_pool.submit(reader_worker, i) for i in range(READER_WORKERS)]

        with concurrent.futures.ThreadPoolExecutor(max_workers=CONTESTANT_COUNT) as sub_pool:
            list(sub_pool.map(contestant_worker, enumerate(contestants)))

        submit_done_sec = time.perf_counter() - storm_t0
        print(f"[Storm] All {len(submitted_records)} contest submissions dispatched in {submit_done_sec:.2f}s. "
              f"Keeping refresh storm active while judges drain queue...")

        # Wait for ALL submissions (including the 10 rate-limit submissions) to finish
        all_expected = dict(submitted_records)
        for sid in rl_sub_ids:
            all_expected[sid] = "accepted"

        drain_deadline = time.time() + 180
        finished_map = {}
        while time.time() < drain_deadline:
            st, ov, _ = admin.get_json("/api/v1/admin/judges/overview")
            q_sub = ov["queue"]["queued_submissions"] if ov else -1
            j_sub = ov["queue"]["judging_submissions"] if ov else -1
            elapsed = time.perf_counter() - storm_t0
            if q_sub == 0 and j_sub == 0 and elapsed >= MIN_STRESS_SECS:
                break
            time.sleep(1.0)

        stop_readers.set()
        for f in reader_futures:
            f.result()
        reader_pool.shutdown(wait=True)
        total_storm_sec = time.perf_counter() - storm_t0

        # Fetch final verdicts for all submitted records
        print(f"[Verify] Storm finished in {total_storm_sec:.2f}s. Auditing all {len(all_expected)} submissions...")
        verdict_mismatches = []
        non_finished = []
        verdict_counts = Counter()

        def check_sub(item):
            sid, exp = item
            st, detail, _ = admin.get_json(f"/api/v1/submissions/{sid}")
            return sid, exp, st, detail

        with concurrent.futures.ThreadPoolExecutor(max_workers=16) as ex:
            for sid, exp, st, detail in ex.map(check_sub, all_expected.items()):
                if st != 200 or not detail:
                    non_finished.append((sid, f"HTTP {st}"))
                    continue
                if detail["status"] != "finished":
                    non_finished.append((sid, detail["status"]))
                else:
                    verdict_counts[detail["result"]] += 1
                    if detail["result"] != exp:
                        verdict_mismatches.append((sid, detail["result"], exp))

        # Final cluster overview & scoreboard check
        st_ov, ov_end, _ = admin.get_json("/api/v1/admin/judges/overview")
        st_sb, sb_end, _ = admin.get_json(f"/api/v1/contests/{cid}/scoreboard")
        assert st_ov == 200 and st_sb == 200

        # Print comprehensive report
        print("\n" + "=" * 72)
        print("  STRESS TEST REPORT")
        print("=" * 72)

        total_reads = sum(sum(c.values()) for c in read_statuses.values())
        read_5xx = sum(cnt for c in read_statuses.values() for code, cnt in c.items() if code == 0 or code >= 500)
        read_non200 = sum(cnt for c in read_statuses.values() for code, cnt in c.items() if code != 200)
        all_read_lats = [x for vals in read_latencies.values() for x in vals]
        read_qps = total_reads / max(total_storm_sec, 0.1)

        print(f"\n1. Webpage & API Refresh Storm ({READER_WORKERS} concurrent readers, {total_storm_sec:.1f}s):")
        print(f"   Total Requests : {total_reads} ({read_qps:.1f} req/s)")
        print(f"   HTTP 200 OK    : {total_reads - read_non200} | Non-200: {read_non200} | 5xx/Errors: {read_5xx}")
        print(f"   Overall Latency: p50={pct(all_read_lats, 50):.1f}ms | p95={pct(all_read_lats, 95):.1f}ms | "
              f"p99={pct(all_read_lats, 99):.1f}ms | max={max(all_read_lats):.1f}ms")
        print("   Per-Endpoint Breakdown:")
        for label in sorted(read_latencies.keys()):
            lats = read_latencies[label]
            sts = dict(read_statuses[label])
            print(f"     - {label:<20} n={len(lats):<5} p50={pct(lats,50):5.1f}ms  "
                  f"p95={pct(lats,95):5.1f}ms  p99={pct(lats,99):5.1f}ms  status={sts}")

        write_5xx = sum(cnt for code, cnt in write_statuses.items() if code == 0 or code >= 500)
        print(f"\n2. Contest High-Frequency Submissions ({CONTESTANT_COUNT} contestants):")
        print(f"   Submit Requests: {sum(write_statuses.values())} | Statuses: {dict(write_statuses)} | 5xx: {write_5xx}")
        print(f"   POST Latency   : p50={pct(write_latencies, 50):.1f}ms | p95={pct(write_latencies, 95):.1f}ms | "
              f"p99={pct(write_latencies, 99):.1f}ms | max={max(write_latencies):.1f}ms")
        print(f"   Judged Total   : {len(all_expected)} | Finished: {len(all_expected) - len(non_finished)} "
              f"| Stuck/Failed: {len(non_finished)} | Verdict Mismatches: {len(verdict_mismatches)}")
        print(f"   Verdict Mix    : {dict(verdict_counts)}")

        sse_ok = sum(1 for r in sse_results if r[0] and r[2] == r[3])
        sse_prog_avg = statistics.mean([r[1] for r in sse_results]) if sse_results else 0
        sse_lats = [r[4] for r in sse_results]
        print(f"\n3. Live Cross-Replica SSE Streams ({len(sse_results)} concurrent streams):")
        print(f"   Matched Finished: {sse_ok}/{len(sse_results)} | Avg Progress Events/Sub: {sse_prog_avg:.1f}")
        if sse_lats:
            print(f"   E2E Submit->SSE : p50={pct(sse_lats, 50):.0f}ms | p95={pct(sse_lats, 95):.0f}ms | max={max(sse_lats):.0f}ms")

        print(f"\n4. Judge Cluster Load Distribution & Cache Efficiency:")
        print(f"   API Replicas Online : {ov_end['api_replicas_online']} | Redis: {ov_end['redis_enabled']}")
        print(f"   Queue Remaining     : {ov_end['queue']}")
        print(f"   Rolling 5m Metrics  : {ov_end['rolling_5m']}")
        for n in ov_end["nodes"]:
            m = n["metrics"]
            hits, misses = m["cache_hits"], m["cache_misses"]
            hr = f"{(hits / (hits + misses) * 100):.1f}%" if (hits + misses) > 0 else "-"
            print(f"   - {n['node_id']} ({n['status']}, api={n['api_instance_id']}): "
                  f"completed={n['total_completed']}, failed={n['total_failed']}, "
                  f"cache_entries={m['cache_entries']}, hit_rate={hr} ({hits}H/{misses}M), "
                  f"cpu={m['cpu_pct']:.1f}%, mem={m['mem_used_mb']}MB")

        print(f"\n5. Contest Scoreboard Integrity:")
        print(f"   Ranked Contestants  : {len(sb_end['rows'])} (expected {CONTESTANT_COUNT + 1})")

        # Hard assertions
        assert read_5xx == 0, f"Detected {read_5xx} 5xx/transport errors during read storm!"
        assert read_non200 == 0, f"Detected {read_non200} non-200 responses during read storm: {dict(read_statuses)}"
        assert write_5xx == 0, f"Detected {write_5xx} 5xx/transport errors during submission storm!"
        assert len(non_finished) == 0, f"Stuck/unfinished submissions: {non_finished[:10]}"
        assert len(verdict_mismatches) == 0, f"Verdict mismatches: {verdict_mismatches[:10]}"
        assert sse_ok == len(sse_results), f"Some SSE streams missed finished event: {sse_ok}/{len(sse_results)}"
        assert len(sb_end["rows"]) == CONTESTANT_COUNT + 1, f"Scoreboard row mismatch: {len(sb_end['rows'])}"

        print("\n✅ ALL CONTEST STRESS & STABILITY ASSERTIONS PASSED WITH ZERO ERRORS!")
    finally:
        set_captcha(True)


if __name__ == "__main__":
    main()
