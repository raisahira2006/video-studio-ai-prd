---
name: eng3d-brief
description: Menentukan satu mekanisme untuk video 3D penjelas dan membangun tabel fakta bersumber yang menjadi satu-satunya izin bagi angka di layar.
license: MIT
metadata:
  version: 1.0.0
  applies-to: [explainer3d, explainer2d]
  stage: script
---

# Brief 3D

## Aturan

1. **Satu mekanisme.** "Cara kerja turbo + cara merawat turbo" = dua video.
2. **Tabel fakta dulu, script kemudian.** Setiap angka di layar harus punya baris di tabel ini.
3. Sumber wajib bersifat bisa diperiksa: dokumen resmi, institusi, media teknis, atau pembuatnya sendiri. Untuk topik tanpa sumber institusi, konfirmasi angka di **lebih dari satu** sumber.
4. Angka dari video referensi adalah **petunjuk**, bukan sumber.
5. Tandai `doubtful` bila ragu; yang `rejected` tidak boleh muncul di layar.

## Output

```json
{"mechanism":"bagaimana mesin mencapai 1000 hp","language":"id-ID","durationTargetS":66,
 "factTable":[{"id":"f1","claim":"tenaga maksimum","value":"1038","unit":"hp",
               "sourceUrl":"https://…","sourceDate":"2026-11-01","sourceType":"technical_media","status":"checked"}],
 "limits":["dyno pihak ketiga","bahan bakar tertentu"]}
```

`limits[]` penting: menyebut apa yang **tidak** dibuktikan mencegah klaim berlebih.
