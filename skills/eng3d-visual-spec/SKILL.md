---
name: eng3d-visual-spec
description: Mengubah tiap beat script menjadi spesifikasi visual yang bisa diperiksa (objek, kata kerja gerak, kapan muncul/hilang, angka bersumber, tag, kamera) sebelum scene 3D dibangun. Gunakan sebelum menulis scene Three.js atau Blender.
license: MIT
metadata:
  version: 1.0.0
  applies-to: [explainer3d, explainer2d]
  stage: visual
---

# Visual Spec (dari kalimat ke gerak)

Scene bukan "gambar yang bagus", tetapi **pernyataan yang bisa salah**: objek ini muncul saat kata ini, melakukan ini, menyentuh bagian ini, tanpa menembusnya.

## Kontrak per scene

```json
{
  "scene": 4,
  "sentenceId": "S04",
  "subject": "tangki septik",
  "verbs": ["segel", "isi"],
  "enter": "lantai beton tumbuh di dalam lubang",
  "exit": "noda tanah memudar",
  "numbers": [],
  "tag": "FULL",
  "camera": "static",
  "durationS": 4.2,
  "constraints": ["pipa tidak menembus dinding beton"],
  "needsBoolean": false,
  "needsRealMesh": false
}
```

## Aturan gerak

1. Objek **muncul saat namanya diucapkan**, tidak sebelumnya.
2. Sebab-akibat digambar sebagai gerak (air mengalir, level naik, dinding runtuh, panah mendorong).
3. **Pergantian bagian:** yang baru tumbuh dulu, baru yang lama hilang.
4. Objek yang tampil <0,4 s: singkatkan durasi pop/hide agar tidak "balik".
5. Satu scene = satu perubahan utama. Lebih dari itu → pecah ke beat baru.
6. `numbers[]` harus punya `fact_claim` id; kalau tidak ada angka terverifikasi → pakai `tag` tanpa angka.
7. `needsBoolean` / `needsRealMesh` menentukan **jalur render**: `false` → Three.js; `true` → Blender.

## Pemilihan jalur render

| Kondisi | Jalur |
|---|---|
| Bentuk sederhana, animasi penjelas, <15 objek | Three.js |
| Potongan boolean, mesh nyata, material kompleks, 100+ objek | Blender (butuh terpasang) |
| Campuran | Three.js untuk mayoritas, Blender untuk scene tertentu saja |

## Output

`scenes.json` + `render_plan` (`{three: n, blender: m}`), siap dipakai `scene-precheck`.

## Referensi

- `references/motion-verbs.md`
- `references/camera-and-safe-area.md`
