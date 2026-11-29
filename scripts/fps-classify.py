#!/usr/bin/env python3
"""Classify FreeProblemSet imports with difficulty levels and algorithm tags.

Data sources:
  - data/fps-problems.csv   (id, source, title, statement_md) exported from HGOJ
  - data/cf-problems.json   (https://codeforces.com/api/problemset.problems)

The script matches Codeforces problems by normalized title, maps official CF tags
to HGOJ tags, and falls back to keyword rules for LibreOJ/CSP/manual entries.
It emits a CSV report and an idempotent SQL file that can be applied with psql.
"""
import argparse
import collections
import csv
import difflib
import html
import json
import re
import statistics
import sys

# ---------------------------------------------------------------------------
# New tags to create (slug, name, group, color, sort_order)
# ---------------------------------------------------------------------------
NEW_TAGS = [
    ("constructive", "构造", "基础算法", "#f59e0b", 90),
    ("data-structures", "数据结构综合", "数据结构", "#3b82f6", 90),
    ("tree-structure", "树结构", "数据结构", "#3b82f6", 91),
    ("balanced-tree", "平衡树", "数据结构", "#3b82f6", 92),
    ("bitmask", "位运算/状压", "数学与数论", "#8b5cf6", 90),
    ("combinatorics", "组合数学", "数学与数论", "#8b5cf6", 91),
    ("probability", "概率与期望", "数学与数论", "#8b5cf6", 92),
    ("game-theory", "博弈论", "数学与数论", "#8b5cf6", 93),
    ("fft", "FFT/NTT", "数学与数论", "#8b5cf6", 94),
    ("network-flow", "网络流", "图论", "#22c55e", 90),
    ("graph-matching", "图匹配", "图论", "#22c55e", 91),
    ("2-sat", "2-SAT", "图论", "#22c55e", 92),
    ("string-structures", "字符串结构", "字符串与几何", "#ef4444", 90),
    ("meet-in-the-middle", "折半搜索", "搜索", "#06b6d4", 90),
    ("ternary-search", "三分", "基础算法", "#f59e0b", 91),
    ("expression-parsing", "表达式解析", "基础算法", "#f59e0b", 92),
    ("interactive", "交互题", "其他", "#64748b", 90),
    ("comprehensive", "综合", "其他", "#64748b", 91),
]

CF_TAG_MAP = {
    "implementation": "simulation",
    "brute force": "enumeration",
    "constructive algorithms": "constructive",
    "greedy": "greedy",
    "math": "math",
    "dp": "dp",
    "data structures": "data-structures",
    "sortings": "sorting",
    "strings": "string",
    "binary search": "binary-search",
    "dfs and similar": "dfs",
    "graphs": "graph",
    "combinatorics": "combinatorics",
    "trees": "tree-structure",
    "number theory": "number-theory",
    "two pointers": "two-pointers",
    "bitmasks": "bitmask",
    "dsu": "dsu",
    "games": "game-theory",
    "shortest paths": "shortest-path",
    "geometry": "geometry",
    "hashing": "hash-table",
    "divide and conquer": "divide-and-conquer",
    "matrices": "matrix",
    "probabilities": "probability",
    "string suffix structures": "string-structures",
    "flows": "network-flow",
    "expression parsing": "expression-parsing",
    "fft": "fft",
    "graph matchings": "graph-matching",
    "meet-in-the-middle": "meet-in-the-middle",
    "interactive": "interactive",
    "ternary search": "ternary-search",
    "2-sat": "2-sat",
    "schedules": "greedy",
    "special": None,
}

# Manual classifications for CSP-S 2024, YBT examples and the two one-off problems.
OVERRIDES = {
    34: (100, ["simulation", "math"]),
    35: (200, ["greedy", "sorting"]),
    36: (200, ["greedy", "simulation"]),
    37: (300, ["greedy", "sorting"]),
    38: (200, ["greedy", "sorting", "heap"]),
    39: (100, ["simulation", "math"]),
    2131: (200, ["sorting", "two-pointers", "greedy"]),
    2132: (300, ["binary-search", "math", "sorting"]),
    2133: (400, ["dp", "combinatorics"]),
    2134: (400, ["tree-structure", "segment-tree"]),
    2135: (200, ["simulation"]),
}

# Keyword rules for LibreOJ / fallback text (Chinese + English).
KEYWORD_RULES = [
    ("network-flow", ["网络流", "最大流", "最小割", "费用流", "上下界", "增广路", "network flow", "max flow", "min cut"]),
    ("shortest-path", ["最短路", "dijkstra", "spfa", "floyd", "shortest path"]),
    ("mst", ["最小生成树", "kruskal", "prim", "minimum spanning tree"]),
    ("topo-sort", ["拓扑排序", "拓扑序", "topological"]),
    ("segment-tree", ["线段树", "李超树", "树套树", "segment tree"]),
    ("fenwick-tree", ["树状数组", "binary indexed tree", "fenwick"]),
    ("balanced-tree", ["平衡树", "splay", "treap", "替罪羊", "文艺平衡树"]),
    ("dsu", ["并查集", "disjoint set", "union find"]),
    ("tree-structure", ["树形", "子树", "叶子节点", "lca", "最近公共祖先", "树的直径", "点分治", "树链剖分", "有根树", "无根树", "binary tree"]),
    ("monotonic-stack", ["单调栈", "monotonic stack"]),
    ("monotonic-queue", ["单调队列", "monotonic queue"]),
    ("heap", ["优先队列", "priority queue"]),
    ("bitmask", ["状压", "状态压缩", "二进制", "异或", "位运算", "线性基", "数位", "bitmask", "xor"]),
    ("dp", ["动态规划", "状态转移", "dynamic programming"]),
    ("knapsack", ["背包", "knapsack"]),
    ("interval-dp", ["区间 dp", "区间dp", "interval dp"]),
    ("sequence-dp", ["最长上升子序列", "最长公共子序列", "lis", "lcs"]),
    ("divide-and-conquer", ["分治", "cdq", "divide and conquer"]),
    ("two-pointers", ["双指针", "two pointers"]),
    ("binary-search", ["二分", "binary search"]),
    ("greedy", ["贪心", "greedy"]),
    ("prefix-sum", ["前缀和", "prefix sum"]),
    ("difference", ["差分", "difference array"]),
    ("sorting", ["排序", "sorting"]),
    ("simulation", ["模拟", "simulation"]),
    ("enumeration", ["枚举", "暴力", "brute force"]),
    ("high-precision", ["高精度", "big integer"]),
    ("number-theory", ["数论", "质数", "素数", "约数", "除数", "整除", "同余", "逆元", "欧拉函数", "莫比乌斯", "反演", "原根", "number theory", "prime", "modulo"]),
    ("prime-sieve", ["筛法", "线性筛", "埃氏筛", "欧拉筛", "sieve"]),
    ("fast-pow", ["快速幂", "fast power"]),
    ("matrix", ["矩阵", "matrix"]),
    ("combinatorics", ["组合数", "组合", "排列", "计数", "容斥", "二项式", "斯特林", "卡特兰", "生成函数", "combinatorics", "permutation", "combination"]),
    ("probability", ["概率", "期望", "probability", "expected value"]),
    ("game-theory", ["博弈", "sg 函数", "sg函数", "nim", "game theory"]),
    ("geometry", ["几何", "凸包", "向量", "叉积", "圆心", "多边形", "geometry", "convex hull"]),
    ("string", ["字符串", "子串", "回文", "trie", "字典树", "string", "substring", "palindrome"]),
    ("kmp", ["kmp", "border", "前缀函数"]),
    ("string-structures", ["后缀数组", "后缀自动机", "ac 自动机", "ac自动机", "回文自动机", "后缀树", "suffix array", "suffix automaton"]),
    ("fft", ["fft", "ntt", "多项式乘法"]),
    ("constructive", ["构造", "constructive"]),
    ("interactive", ["交互", "interactive"]),
    ("meet-in-the-middle", ["折半", "meet in the middle"]),
    ("ternary-search", ["三分", "ternary search"]),
    ("math", ["数学", "公式", "方程", "mathematics", "formula"]),
]

ADVANCED_TAGS = {
    "network-flow", "segment-tree", "balanced-tree", "fft", "string-structures",
    "geometry", "probability", "game-theory", "2-sat", "meet-in-the-middle",
    "bitmask", "matrix", "combinatorics", "graph-matching", "tree-structure",
}
BASIC_TAGS = {"simulation", "enumeration", "sorting", "math", "string", "greedy"}

HARD_CONTESTS = ["NOI", "WC", "CTSC", "集训队", "THUWC", "THUSC", "APIO", "JOI 2016/2017 决赛", "清华集训", "雅礼集训", "长乐集训", "山东一轮集训"]
PROVINCIAL = ["SDOI", "SHOI", "HNOI", "ZJOI", "JSOI", "CQOI", "TJOI", "HEOI", "HAOI", "BJOI", "FJOI", "SNOI", "JXOI", "AHOI", "SCOI", "GDOI", "SXOI", "省选"]
ROUNDS = ["LibreOJ β Round", "LibreOJ Round", "CodePlus", "美团 CodeM", "网络流 24 题", "LibreOJ NOIP Round"]
NOIP = ["NOIP", "CSP", "提高组", "普及组"]


def norm_title(s: str) -> str:
    s = html.unescape(s or "").lower()
    s = re.sub(r"[^a-z0-9\u4e00-\u9fff]+", " ", s)
    return " ".join(s.split())


def load_cf(path: str):
    problems = json.load(open(path, encoding="utf-8"))["result"]["problems"]
    by_name = collections.defaultdict(list)
    for p in problems:
        if p.get("contestId", 0) <= 2833:
            by_name[norm_title(p["name"])].append(p)
    return by_name


def match_cf(by_name, title: str):
    key = norm_title(title)
    exact = by_name.get(key)
    if exact:
        return sorted(exact, key=lambda p: (p["contestId"], p["index"]))[0], "exact"
    # Prefix matches for truncated titles such as "USB vs" (CF: "USB vs. PS/2").
    prefix = []
    for name, ps in by_name.items():
        if name.startswith(key + " ") and len(key) >= 8:
            prefix.extend(ps)
    prefix = sorted({(p["contestId"], p["index"]): p for p in prefix}.values(), key=lambda p: (p["contestId"], p["index"]))
    if len(prefix) == 1:
        return prefix[0], "prefix"
    # Typo-tolerant fallback for scraped titles (e.g. "Interestring graph and Apples").
    if len(key) >= 10:
        close = []
        for name, ps in by_name.items():
            ratio = difflib.SequenceMatcher(None, key, name).ratio()
            if ratio >= 0.9:
                close.extend(ps)
        close = sorted({(p["contestId"], p["index"]): p for p in close}.values(), key=lambda p: (p["contestId"], p["index"]))
        if len(close) == 1:
            return close[0], "fuzzy"
    return None, "none"


def difficulty_from_rating(rating):
    if not rating:
        return None
    if rating < 1200:
        return 100
    if rating < 1600:
        return 200
    if rating < 2200:
        return 300
    return 400


def cf_tags(p):
    out = []
    for t in p.get("tags", []):
        mapped = CF_TAG_MAP.get(t)
        if mapped and mapped not in out:
            out.append(mapped)
    return out


def keyword_tags(text: str):
    low = text.lower()
    out = []
    for slug, words in KEYWORD_RULES:
        for w in words:
            if w in low:
                out.append(slug)
                break
    return out


def loj_difficulty(title: str, tags):
    if re.match(r"^#1\.", title) or "a + b" in title.lower():
        return 100
    adv = ADVANCED_TAGS.intersection(tags)
    if any(k in title for k in HARD_CONTESTS):
        return 400 if adv else 300
    if any(k in title for k in PROVINCIAL):
        return 400 if len(adv) >= 2 or "network-flow" in tags else 300
    if any(k in title for k in ROUNDS):
        return 400 if {"network-flow", "fft", "string-structures", "balanced-tree"} & set(tags) else 300
    if any(k in title for k in NOIP):
        return 300 if adv else 200
    if adv:
        return 400 if len(adv) >= 2 else 300
    return 300


def fallback_difficulty(tags):
    adv = ADVANCED_TAGS.intersection(tags)
    if len(adv) >= 2:
        return 400
    if adv:
        return 300
    if tags and set(tags) <= BASIC_TAGS:
        return 200
    return 300


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--problems", default="data/fps-problems.csv")
    ap.add_argument("--cf", default="data/cf-problems.json")
    ap.add_argument("--out", default="data/fps-classification.csv")
    ap.add_argument("--sql", default="data/fps-classification.sql")
    args = ap.parse_args()

    by_name = load_cf(args.cf)
    rows = []
    with open(args.problems, newline="", encoding="utf-8") as f:
        for pid, source, title, statement in csv.reader(f):
            rows.append((int(pid), source, title, statement))

    results = {}
    stats = collections.Counter()
    match_stats = collections.Counter()
    tag_counts = collections.Counter()
    diff_counts = collections.Counter()
    samples = collections.defaultdict(list)

    for pid, source, title, statement in rows:
        if pid in OVERRIDES:
            diff, tags = OVERRIDES[pid]
            stats["override"] += 1
            match_stats["override"] += 1
        elif source.startswith("LibreOJ"):
            tags = keyword_tags(title + "\n" + statement[:6000])
            if not tags:
                tags = ["comprehensive"]
            tags = tags[:6]
            diff = loj_difficulty(title, tags)
            stats["loj"] += 1
        else:
            p, how = match_cf(by_name, title)
            if p:
                match_stats[how] += 1
                diff = difficulty_from_rating(p.get("rating"))
                tags = cf_tags(p)
                if diff is None:
                    diff = fallback_difficulty(tags)
                if not tags:
                    tags = ["comprehensive"]
                tags = tags[:6]
                stats["cf"] += 1
            else:
                match_stats["fallback"] += 1
                tags = keyword_tags(title + "\n" + statement[:6000])
                if not tags:
                    tags = ["comprehensive"]
                tags = tags[:6]
                diff = fallback_difficulty(tags)
                stats["fallback"] += 1
        results[pid] = (diff, tags)
        diff_counts[diff] += 1
        for t in tags:
            tag_counts[t] += 1
        if len(samples[source]) < 3:
            samples[source].append((pid, title, diff, ",".join(tags)))

    # Write CSV report.
    with open(args.out, "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["id", "source", "title", "difficulty", "tags"])
        for pid, source, title, _ in rows:
            diff, tags = results[pid]
            w.writerow([pid, source, title, diff, " ".join(tags)])

    # Build SQL.
    tag_values = ", ".join(
        "('{}', '{}', '{}', '{}', {})".format(*t) for t in NEW_TAGS
    )
    id_diff = ", ".join(f"({pid}, {results[pid][0]})" for pid, _, _, _ in rows)
    id_tags = []
    for pid, _, _, _ in rows:
        for t in results[pid][1]:
            id_tags.append(f"({pid}, '{t}')")
    sql = [
        "-- Generated by scripts/fps-classify.py; safe to re-run.",
        "BEGIN;",
        "INSERT INTO tags (slug, name, group_name, color, sort_order) VALUES",
        tag_values,
        "ON CONFLICT (slug) DO NOTHING;",
        "",
        "UPDATE problems AS p SET difficulty = v.difficulty, updated_at = now()",
        "FROM (VALUES " + id_diff + ") AS v(id, difficulty)",
        "WHERE p.id = v.id;",
        "",
        "INSERT INTO problem_tags (problem_id, tag_id)",
        "SELECT v.id, t.id FROM (VALUES " + ", ".join(id_tags) + ") AS v(id, slug)",
        "JOIN tags t ON t.slug = v.slug",
        "ON CONFLICT DO NOTHING;",
        "",
        "UPDATE problems SET bank_id = 4, updated_at = now() WHERE id BETWEEN 34 AND 38;",
        "INSERT INTO problem_tags (problem_id, tag_id)",
        "SELECT p.id, t.id FROM problems p JOIN tags t ON t.slug = 'freeproblemset'",
        "WHERE p.id BETWEEN 34 AND 38 ON CONFLICT DO NOTHING;",
        "COMMIT;",
        "",
    ]
    open(args.sql, "w", encoding="utf-8").write("\n".join(sql))

    # Report.
    print("rows:", len(rows))
    print("match:", dict(match_stats))
    print("difficulty:", dict(sorted(diff_counts.items())))
    print("top tags:")
    for t, c in tag_counts.most_common(35):
        print(f"  {t}: {c}")
    print("samples:")
    for source, items in samples.items():
        print(" ", source)
        for x in items:
            print("   ", x)


if __name__ == "__main__":
    main()
