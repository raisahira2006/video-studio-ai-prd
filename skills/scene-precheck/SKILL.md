---
name: scene-precheck
description: Memeriksa scene animasi/3D tanpa merender untuk menemukan cacat yang tidak terlihat di still (lompatan kamera, objek kembali, kilatan 1-2 frame, angka tanpa sumber) sebelum biaya render keluar.
license: MIT
metadata:
  version: 1.0.0
  applies-to: [explainer3d, explainer2d]
  stage: render-precheck
---

# Scene Precheck (tanpa render)

Render 3D mahal; memperbaiki setelah render biayanya berlipat. Skill ini adalah **gerbang** sebelum render: gagal cek = tidak boleh render.

## Pemeriksaan (target < 60 detik)

| # | Cek | Severity |
|---|---|---|
| 1 | Lompatan kamera per frame di atas ambang (mis. langkah posisi > 3× median lokal) | error |
| 2 | Objek muncul kembali setelah `vanish` / tidak pernah hilang sampai akhir | error |
| 3 | Objek tampil <0,4 s tetapi durasi pop/hide lebih panjang (objek "balik") | error |
| 4 | Kilatan/flash yang puncaknya hanya 1–2 frame | warning + detik puncak |
| 5 | Angka di layar tanpa baris `fact_claim` | error |
| 6 | Teks lebih dari 7 kata di layar 9:16 | warning |
| 7 | `time_binding` menunjuk kata yang tidak ada di baris | error |
| 8 | Tabrakan sederhana bila `constraints[]` didefinisikan (mis. bagian tidak boleh melewati bagian lain) | error |

## Output

```json
{"status":"fail","elapsedMs":21400,
 "errors":[{"check":5,"shot":3,"detail":"angka 1038 tanpa fact_claim id"}],
 "warnings":[{"check":4,"shot":7,"peakS":41.2,"detail":"kilatan 1 frame"}]}
```

## Aturan

- **Status `pending` → `pass`** harus tercatat di `scene_file.check_status` sebelum `render.start`.
- Perbaiki dulu di spec (`motion_spec`), baru regenerate scene; jangan menambal kode hasil generasi secara manual tanpa memperbarui spec.
- Kilatan wajib diperiksa pada **frame puncak**, bukan frame "kira-kira" (still pada detik acak sering menangkap fase redup).
- Motion strip 5–7 frame berurutan di setiap pergantian objek — cacat 1–2 frame tidak terlihat di still.

## Referensi

- `references/scene-defect-catalog.md`
