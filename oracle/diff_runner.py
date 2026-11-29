#!/usr/bin/env python3
import json
import subprocess
import sys
import time

PG_URL = "postgres://hgoj:hgoj@oracle-pg:5432/hgoj"


def psql(sql: str) -> str:
    return subprocess.check_output(["psql", PG_URL, "-q", "-tA", "-c", sql], text=True).strip()


def mysql(sql: str) -> str:
    return subprocess.check_output(
        ["mysql", "--skip-ssl", "-h", "oracle-mysql", "-uroot", "-poracle", "-N", "-B", "jol", "-e", sql],
        text=True,
    ).strip()


def main() -> int:
    # Seed user in PostgreSQL
    psql(
        "INSERT INTO users (username, email, password_hash, nickname, role) "
        "VALUES ('oracle', 'oracle@local', 'x', 'Oracle', 'admin') "
        "ON CONFLICT DO NOTHING;"
    )

    # Seed 4 identical problems in both MySQL (C oracle) and PostgreSQL (Rust judge)
    probs = [
        (1, "ab", 1000, 65536, False),
        (2, "pair", 1000, 65536, False),
        (3, "ab_tight_mem", 2000, 32768, False),
        (4, "spj_float", 1000, 65536, True),
    ]
    prob_map = {}
    for pid, key, t_ms, m_kb, spj in probs:
        prob_map[key] = pid
        mysql(
            f"INSERT INTO problem (problem_id, title, time_limit, memory_limit, spj) "
            f"VALUES ({pid}, '{key}', {t_ms // 1000}, {m_kb // 1024}, '{1 if spj else 0}');"
        )
        psql(
            f"INSERT INTO problems (title, time_limit_ms, memory_limit_kb, is_special_judge) "
            f"VALUES ('{key}', {t_ms}, {m_kb}, {str(spj).lower()});"
        )

    c_map = {
        4: "accepted",
        5: "presentation_error",
        6: "wrong_answer",
        7: "time_limit_exceeded",
        8: "memory_limit_exceeded",
        9: "output_limit_exceeded",
        10: "runtime_error",
        11: "compile_error",
    }

    with open("/repo/oracle/corpus.json", encoding="utf-8") as f:
        corpus = json.load(f)

    rows = []
    matched = 0
    for idx, case in enumerate(corpus, start=1):
        pid = prob_map[case["problem"]]
        lang = case["language_id"]
        src = case["source"]
        src_my = src.replace("\\", "\\\\").replace("'", "\\'").replace("\n", "\\n")
        src_pg = src.replace("'", "''")

        # Run legacy C judge_client synchronously
        mysql(
            f"INSERT INTO solution (solution_id, problem_id, user_id, result, language, code_length) "
            f"VALUES ({idx}, {pid}, 'oracle', 0, {lang}, {len(src)});"
        )
        mysql(f"INSERT INTO source_code (solution_id, source) VALUES ({idx}, '{src_my}');")
        subprocess.run(
            ["/usr/local/bin/judge_client", str(idx), "0", "/home/judge"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        )
        c_line = mysql(f"SELECT result, time, memory FROM solution WHERE solution_id={idx};").split("\t")
        c_res = c_map.get(int(c_line[0]), f"code_{c_line[0]}")
        c_time, c_mem = int(c_line[1]), int(c_line[2])

        # Submit to PostgreSQL and wait for Rust hgoj-judge
        sid = int(
            psql(
                f"INSERT INTO submissions (user_id, problem_id, language_id, status, code_length) "
                f"VALUES (1, {pid}, {lang}, 'queued', {len(src)}) RETURNING id;"
            )
        )
        psql(f"INSERT INTO submission_sources (submission_id, source) VALUES ({sid}, '{src_pg}');")
        psql("SELECT pg_notify('new_submission', '1');")

        r_res, r_time, r_mem = "timeout", 0, 0
        for _ in range(100):
            out = psql(
                f"SELECT status, COALESCE(result::text, ''), COALESCE(time_ms, 0), COALESCE(memory_kb, 0) "
                f"FROM submissions WHERE id={sid};"
            )
            st, res, tm, mem = out.split("|")
            if st in ("finished", "failed"):
                r_res, r_time, r_mem = res, int(tm), int(mem)
                break
            time.sleep(0.2)

        ok = c_res == r_res == case["expected"]
        if ok:
            matched += 1
        rows.append(
            (
                case["name"],
                case["expected"],
                c_res,
                r_res,
                f"{c_time}ms / {r_time}ms",
                f"{c_mem}KB / {r_mem}KB",
                "PASS" if ok else "DIFF",
            )
        )

    print("\n| Case | Expected | C Oracle | Rust Judge | Time (C / Rust) | Mem (C / Rust) | Status |")
    print("| --- | --- | --- | --- | --- | --- | --- |")
    for r in rows:
        print(f"| {r[0]} | {r[1]} | {r[2]} | {r[3]} | {r[4]} | {r[5]} | {r[6]} |")

    rate = (matched / len(rows)) * 100.0
    print(f"\nAgreement: {matched}/{len(rows)} ({rate:.1f}%)")
    return 0 if matched == len(rows) else 1


if __name__ == "__main__":
    sys.exit(main())
