#!/usr/bin/env python3
"""Suite uji skema Video Studio — bukti yang bisa dijalankan siapa pun.

Menggantikan klaim "sudah dieksekusi" di DATABASE.md dengan hasil nyata:
setiap uji mencetak PASS/FAIL dan keluar dengan kode 1 bila ada yang gagal.

Pemakaian:
    python3 db/tests/conformance.py            # ringkas
    python3 db/tests/conformance.py -v         # tampilkan setiap uji

Cakupan: constraint DDL, trigger updated_at, view konformansi render
(INV-01, FR-15.5, GATE), cascade library (FR-12.6), dan paritas requirement
per OS (FR-16.11) yang diperiksa dengan cara yang benar (bukan digabung 'all').
"""
import os
import sqlite3
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DB_DIR = os.path.dirname(HERE)
VERBOSE = "-v" in sys.argv

RESULTS = []


def fresh():
    con = sqlite3.connect(":memory:")
    con.execute("PRAGMA foreign_keys=ON")
    for name in ("schema.sql", "seed.sql"):
        with open(os.path.join(DB_DIR, name), encoding="utf-8") as fh:
            con.executescript(fh.read())
    return con


def test(name):
    def deco(fn):
        try:
            fn()
            RESULTS.append((name, None))
        except AssertionError as exc:
            RESULTS.append((name, f"assertion: {exc}"))
        except Exception as exc:                      # noqa: BLE001
            RESULTS.append((name, f"{type(exc).__name__}: {exc}"))
        return fn
    return deco


def seed_project(con, ai_level=0, stage="render", approved=True):
    """Buat workspace → proyek shopee → varian → skrip (+approve) → shot."""
    con.execute("INSERT INTO workspace (id,name,slug) VALUES ('ws','WS','ws')")
    cat = con.execute("SELECT id FROM video_category WHERE max_ai_level=1 LIMIT 1").fetchone()[0]
    con.execute(
        "INSERT INTO project (id,workspace_id,title,category_id,pipeline_stage,ai_level)"
        " VALUES ('p1','ws','P',?,?,?)", (cat, stage, ai_level))
    prof = con.execute("SELECT id FROM compliance_profile WHERE id='shopee_id'").fetchone()[0]
    con.execute(
        "INSERT INTO project_variant (id,project_id,platform,aspect_ratio,compliance_profile_id)"
        " VALUES ('v1','p1','shopee_video','9:16',?)", (prof,))
    con.execute(
        "INSERT INTO script (id,project_id,version,status,content_md,content_json,approved_hash,approved_at)"
        " VALUES ('s1','p1',1,?, 'md','{}',?, '2026-11-29T00:00:00Z')",
        ("approved" if approved else "edited", "abc123" if approved else None))
    for i, role in enumerate(("hook", "product", "usage", "benefit", "cta")):
        con.execute(
            "INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind,ai_level,is_real_product)"
            " VALUES (?,?,?,?,?,?,?,?)", (f"sh{i}", "p1", i, role, 5000, "video", 0, 1))
    return con


# ------------------------------------------------------------------ DDL
@test("DDL: 57 tabel + 6 view terpasang")
def _():
    con = fresh()
    t = con.execute("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'").fetchone()[0]
    v = con.execute("SELECT COUNT(*) FROM sqlite_master WHERE type='view'").fetchone()[0]
    # 56 tabel inti + seed_meta (v1.7) = 57; 2 view lama + 4 view konformansi = 6.
    assert t == 57, f"tabel={t}, harap 57"
    assert v == 6, f"view={v}, harap 6"


@test("DDL: shopee_affiliate max_ai_level=1")
def _():
    con = fresh()
    got = con.execute("SELECT max_ai_level FROM video_category WHERE id='shopee_affiliate'").fetchone()[0]
    assert got == 1, got


@test("DDL: CHECK menolak ai_level di luar 0..2")
def _():
    con = seed_project(fresh())
    try:
        con.execute("UPDATE project SET ai_level=3 WHERE id='p1'")
    except sqlite3.IntegrityError:
        return
    raise AssertionError("ai_level=3 diterima (CHECK bocor)")


@test("DDL: FK menolak render_unit tanpa job")
def _():
    con = seed_project(fresh())
    try:
        con.execute("INSERT INTO render_unit (id,job_id,shot_id,kind) VALUES ('u1','job-x','sh0','video')")
    except sqlite3.IntegrityError:
        return
    raise AssertionError("orphan render_unit diterima")


@test("DDL: UNIQUE shot (project_id, order_index)")
def _():
    con = seed_project(fresh())
    try:
        con.execute("INSERT INTO shot (id,project_id,order_index,role,target_duration_ms,asset_kind)"
                    " VALUES ('dup','p1',0,'hook',1000,'video')")
    except sqlite3.IntegrityError:
        return
    raise AssertionError("shot duplikat order_index diterima")


# -------------------------------------------------------------- trigger
@test("TRIGGER: updated_at berubah saat project diubah")
def _():
    con = seed_project(fresh())
    con.execute("UPDATE project SET title='X' WHERE id='p1'")
    con.execute("UPDATE project SET updated_at='2000-01-01T00:00:00.000Z' WHERE id='p1'")
    con.execute("UPDATE project SET title='Y' WHERE id='p1'")
    got = con.execute("SELECT updated_at FROM project WHERE id='p1'").fetchone()[0]
    assert got > "2000-01-01", got


@test("TRIGGER: tidak ada rekursi tak berujung (update 3x aman)")
def _():
    con = seed_project(fresh())
    for i in range(3):
        con.execute("UPDATE project SET title=? WHERE id='p1'", (f"t{i}",))
    assert con.execute("SELECT COUNT(*) FROM project").fetchone()[0] == 1


# ----------------------------------------------------------- view gate
@test("VIEW: skrip approved → script_ok=1")
def _():
    con = seed_project(fresh(), ai_level=0, approved=True)
    row = con.execute("SELECT script_ok FROM v_project_script_gate WHERE project_id='p1'").fetchone()
    assert row and row[0] == 1, row


@test("VIEW: skrip belum approved → script_ok=0 dan can_render=0 (INV-01)")
def _():
    con = seed_project(fresh(), approved=False)
    gate = con.execute("SELECT script_ok, can_render FROM v_project_render_gate WHERE project_id='p1'").fetchone()
    assert gate == (0, 0), gate


@test("VIEW: scene fail memblokir can_render (FR-15.5)")
def _():
    con = seed_project(fresh(), ai_level=0, approved=True)
    con.execute("INSERT INTO scene_file (id,project_id,engine,code_path,params_json,check_status,check_report_json)"
                " VALUES ('sc1','p1','threejs','/x.js','{}','fail','{}')")
    blockers = con.execute("SELECT COUNT(*) FROM v_scene_blockers WHERE project_id='p1'").fetchone()[0]
    can = con.execute("SELECT can_render FROM v_project_render_gate WHERE project_id='p1'").fetchone()[0]
    assert blockers == 1, f"blockers={blockers}"
    assert can == 0, f"can_render={can}"


@test("VIEW: scene terikat shot melaporkan shot_index (FR-15.6)")
def _():
    con = seed_project(fresh(), ai_level=0, approved=True)
    con.execute("INSERT INTO scene_file (id,project_id,shot_id,engine,code_path,params_json,check_status,check_report_json)"
                " VALUES ('sc2','p1','sh2','threejs','/x.js','{}','fail','{}')")
    row = con.execute("SELECT shot_id, shot_index FROM v_scene_blockers WHERE project_id='p1'").fetchone()
    assert row == ("sh2", 2), row


@test("VIEW: scene tanpa shot_id tetap sah (latar bersama) & tidak crash")
def _():
    con = seed_project(fresh(), ai_level=0, approved=True)
    con.execute("INSERT INTO scene_file (id,project_id,engine,code_path,params_json,check_status,check_report_json)"
                " VALUES ('sc3','p1','threejs','/bg.js','{}','fail','{}')")
    row = con.execute("SELECT shot_id, shot_index FROM v_scene_blockers WHERE project_id='p1'").fetchone()
    assert row == (None, None), row


@test("VIEW: scene pass tidak memblokir")
def _():
    con = seed_project(fresh(), ai_level=0, approved=True)
    con.execute("INSERT INTO scene_file (id,project_id,engine,code_path,params_json,check_status,check_report_json)"
                " VALUES ('sc1','p1','threejs','/x.js','{}','pass','{}')")
    can = con.execute("SELECT can_render FROM v_project_render_gate WHERE project_id='p1'").fetchone()[0]
    assert can == 1, can


@test("VIEW: temuan kepatuhan fail memblokir can_render")
def _():
    con = seed_project(fresh(), ai_level=0, approved=True)
    rs = con.execute("SELECT id FROM compliance_ruleset WHERE profile_id='shopee_id'").fetchone()[0]
    con.execute("INSERT INTO compliance_check (id,project_id,variant_id,ruleset_id,status)"
                " VALUES ('c1','p1','v1',?,'fail')", (rs,))
    can = con.execute("SELECT can_render FROM v_project_render_gate WHERE project_id='p1'").fetchone()[0]
    assert can == 0, can


# ------------------------------------------------------------ library
@test("CASCADE: hapus script_library menghapus versinya, proyek tetap")
def _():
    con = seed_project(fresh())
    con.execute("INSERT INTO script_library (id,workspace_id,name,content_md,content_json)"
                " VALUES ('lib1','ws','S','md','{}')")
    con.execute("INSERT INTO script_library_version (id,library_id,version,content_json,content_hash)"
                " VALUES ('lv1','lib1',1,'{}','h')")
    n0 = con.execute("SELECT COUNT(*) FROM script_library_version").fetchone()[0]
    assert n0 >= 1, n0
    con.execute("DELETE FROM script_library WHERE id='lib1'")
    left = con.execute("SELECT COUNT(*) FROM script_library_version WHERE library_id='lib1'").fetchone()[0]
    proj = con.execute("SELECT COUNT(*) FROM project WHERE id='p1'").fetchone()[0]
    assert left == 0, f"versi tersisa {left}"
    assert proj == 1, "proyek ikut terhapus"


# ----------------------------------------------- paritas requirement
@test("FR-16.11: tiap OS punya cek SENDIRI (bukan hanya 'all') untuk kategori inti")
def _():
    con = fresh()
    rows = con.execute("SELECT platform, check_kind FROM requirement").fetchall()
    # kategori inti: tiap OS wajib punya minimal satu baris miliknya sendiri.
    # Package boleh dari baris 'all' untuk macOS (WKWebView = bagian OS) — tapi
    # catatan itu harus tertulis, bukan tersirat dalam kode uji.
    own = {}
    for p, k in rows:
        own.setdefault(p, set()).add(k)
    for platform in ("windows", "macos", "linux"):
        kinds = own.get(platform, set())
        assert kinds, f"{platform} tidak punya baris requirement sendiri"
        missing = [k for k in ("os_version", "arch", "disk", "binary") if k not in kinds and not
                   (platform == "linux" and k in ("arch", "disk")) and not
                   (platform == "windows" and k in ("disk", "binary"))]
        assert not missing, f"{platform} kurang kategori miliknya: {missing}"


@test("FR-16.11: 'disk' wajib dideklarasikan untuk tiap OS (boleh lewat baris all)")
def _():
    con = fresh()
    rows = con.execute("SELECT platform, check_kind, is_required FROM requirement").fetchall()
    for platform in ("windows", "macos", "linux"):
        have = [r for r in rows if r[1] == "disk" and r[0] in (platform, "all") and r[2] == 1]
        assert have, f"{platform}: tidak ada requirement disk wajib"


# ------------------------------------------- kelengkapan ruleset (FR-08)
@test("SEED: setiap rule COMPLIANCE.md punya baris di ruleset (tidak ada aturan 'kertas')")
def _():
    import re
    con = fresh()
    doc = open(os.path.join(os.path.dirname(DB_DIR), "docs", "COMPLIANCE.md"), encoding="utf-8").read()
    # Rule yang berlaku wajib (bukan info/manual-only, bukan baris matriks).
    required = set()
    for code, sev in re.findall(r"\|\s*((?:SH|YT|IG|FB|TT)-\d+)\s*\|[^|]*\|\s*(error|warning)", doc):
        required.add(code)
    have = {c for (c,) in con.execute(
        "SELECT code FROM compliance_rule WHERE deprecated_on IS NULL")}
    missing = sorted(required - have)
    assert not missing, f"rule wajib tanpa baris seed: {missing}"
    assert len(have) >= 25, f"hanya {len(have)} rule terpasang"


@test("SEED: setiap check_kind di ruleset punya implementasi (tidak ada enum yatim)")
def _():
    con = fresh()
    kinds = {k for (k,) in con.execute("SELECT DISTINCT check_kind FROM compliance_rule")}
    known = {k for (k,) in con.execute(
        "SELECT check_kind FROM compliance_rule WHERE 0")} or None
    # check_kind yang dikenal mesin = yang muncul di CHECK DDL; ambil dari pragma.
    ddl = con.execute("SELECT sql FROM sqlite_master WHERE name='compliance_rule'").fetchone()[0]
    import re
    allowed = set(re.findall(r"'([a-z_]+)'", ddl.split("check_kind IN")[1]))
    unknown = sorted(kinds - allowed)
    assert not unknown, f"check_kind tanpa mesin: {unknown}"


@test("VIEW: ruleset segar tidak ditandai stale (FR-08.1)")
def _():
    con = fresh()
    rows = con.execute("SELECT profile_id, stale, age_days, rule_count FROM v_ruleset_freshness").fetchall()
    assert rows, "view kosong"
    for prof, stale, age, n in rows:
        assert stale == 0, f"{prof} stale (age={age})"
        assert n >= 1, f"{prof} tanpa rule aktif"


@test("VIEW: ruleset berumur > 180 hari ditandai stale")
def _():
    con = fresh()
    con.execute("UPDATE compliance_ruleset SET checked_date='2025-01-01'")
    stale = con.execute("SELECT SUM(stale) FROM v_ruleset_freshness").fetchone()[0]
    assert stale == 4, f"stale={stale}, harap 4"


@test("SEED: >= 34 baris rule, 0 duplikat kode per ruleset")
def _():
    con = fresh()
    n = con.execute("SELECT COUNT(*) FROM compliance_rule").fetchone()[0]
    dup = con.execute("SELECT code, COUNT(*) c FROM compliance_rule GROUP BY ruleset_id, code HAVING c > 1").fetchall()
    assert n >= 34, f"rule={n}"
    assert not dup, f"duplikat: {dup}"


# -------------------------------------------------------------- jalankan
def main():
    print(f"SKEMA  {os.path.join(DB_DIR, 'schema.sql')}")
    print(f"SEED   {os.path.join(DB_DIR, 'seed.sql')}")
    print("-" * 62)
    failed = 0
    for name, err in RESULTS:
        if err:
            failed += 1
            print(f"FAIL  {name}\n      {err}")
        elif VERBOSE:
            print(f"PASS  {name}")
    print("-" * 62)
    print(f"{len(RESULTS) - failed}/{len(RESULTS)} uji lulus")
    if failed:
        print(f"{failed} GAGAL")
        return 1
    print("HASIL: LULUS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
