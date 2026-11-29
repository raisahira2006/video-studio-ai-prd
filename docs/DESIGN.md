# DESIGN.md — Prinsip Desain & Komponen
**Versi:** 1.1 · Turunan dari [FSD.md](FSD.md) · Arah visual: profesional, gelap, netral (mendahulukan pratinjau video)

## 1. Prinsip

1. **Video adalah bintang.** Latar gelap, chrome minimal, warna aksen hanya pada aksi.
2. **Alur linear, tanpa jalan pintas.** Guard (approve script, compliance) terlihat sebagai langkah, bukan dialog tersembunyi.
3. **Transparan soal uang & aturan.** Harga dan temuan platform tampil di dekat tombol aksi.
4. **Satu sistem.** Kanban, wizard, editor memakai komponen dan state yang sama.
5. **Aksesibel.** Kontras AA, fokus keyboard terlihat, target sentuh ≥ 40 px.

## 2. Token

```css
/* warna */
--bg-0: #0b0d10;   /* kanvas */
--bg-1: #12161b;   /* panel */
--bg-2: #1a2028;   /* kartu */
--line: #262d36;
--fg-0: #e8edf4;
--fg-1: #a6b3c4;
--fg-2: #6d7b8c;
--accent: #5b9dff;        /* aksi utama */
--accent-2: #22c55e;      /* selesai / lolos */
--warn: #f5b544;
--danger: #ef4444;
--affil: #ee4d2d;         /* penanda konteks Shopee saja, bukan klaim merek */

/* tipografi */
--font-ui: Inter, system-ui, sans-serif;
--font-mono: "JetBrains Mono", ui-monospace, monospace;
--fs-12/14/16/20/28/40;
--lh: 1.5;

/* radius & ruang */
--r-sm: 6px; --r-md: 10px; --r-lg: 16px;
--sp-1..8: 4/8/12/16/24/32/48/64px;
```

## 3. Komponen inti

| Komponen | Perilaku | State |
|---|---|---|
| `StepRail` | stepper wizard vertikal | active, done, blocked (ikon kunci + alasan) |
| `ComplianceBadge` | ringkasan per varian | pass (hijau), warn (kuning), fail (merah) + jumlah |
| `FindingCard` | satu temuan aturan | severity, pesan, tangkapan "Perbaiki", sumber + tanggal |
| `CostPill` | estimasi biaya | confidence: high/med/low |
| `ShotCard` | shot list | pending, generating (shimmer), ready, failed |
| `QualityGateButton` | tombol render | disabled dengan tooltip alasan (approval/kepatuhan) |
| `ProviderRow` | settings provider | ok, failed, locked |
| `ChecklistItem` | checklist posting | unchecked, checked (+bukti) |

## 4. Layar kunci (wireframe teks)

**S-08 Script Editor**
```
┌ Shots (kiri) ┬ Script (tengah)                    ┬ Panel kanan ──┐
│ 1 Hook       │ Hook: "..."                          │ Durasi est 42s │
│ 2 Product    │ VO  [__________]  Visual [________]  │ Biaya $0.84    │
│ 3 Usage      │ ...                                   │ [Generate][Approve]│
└──────────────┴──────────────────────────────────────┴────────────────┘
```

**S-12 Compliance Panel**
```
Varian: [Shopee Video ▾] [TikTok] [Instagram] [YouTube]
Ruleset: compliance-ruleset@2026.11 (berlaku 6 Nov 2026) · umur 23 hari
✖ SH-02  AI Level 2 mematikan komisi Shopee     → [Turunkan AI Level]
✖ SH-03  Wajib shot produk + penggunaan + manfaat → [Buka shot]
⚠ SH-09  Video mirip proyek lain                → [Lihat]
```

## 5. Motion

- Transisi 120–180 ms; easing standar.
- Progress render menampilkan unit aktif ("TTS shot 3/6"), bukan spinner buta.
- Animasi dibatalkan saat `prefers-reduced-motion`.

## 6. Aksesibilitas

- Semua status punya label teks (bukan hanya warna).
- Tombol berikon punya `aria-label`.
- Fokus terlihat 2 px `--accent`.
- Tabel & grid bisa dinavigasi keyboard; drag kanban punya alternatif "pindahkan ke…".

## 7. Responsif desktop

- Breakpoint: ≥ 1440 (3 kolom), 1024–1439 (2 kolom), < 1024 (kolom tunggal, panel jadi drawer).
- Minimum jendela: 1024 × 640.
