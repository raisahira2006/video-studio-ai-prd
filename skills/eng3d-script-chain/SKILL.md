---
name: eng3d-script-chain
description: Menulis script video 3D penjelas sebagai rantai keputusan (masalah, keputusan, masalah baru) di mana setiap langkah memperbaiki masalah langkah sebelumnya, bukan daftar fakta. Gunakan untuk kategori 3D Explainer.
license: MIT
metadata:
  version: 1.0.0
  applies-to: [explainer3d, explainer2d]
  stage: script
---

# Script Chain (satu keputusan desain per beat)

Daftar fakta membosankan dan sulit digambar. Rantai keputusan **wajib** digambar karena setiap langkah adalah satu perubahan visual.

## Struktur

```
masalah awal
  → keputusan A  →  masalah baru A'
     → keputusan B  →  masalah baru B'
        → …  → hasil akhir → kembali ke hook
```

Contoh pola (bukan isi orang lain): *tidak ada saluran → gali lubang → limbah meresap → segel → tidak ada yang keluar → pipa keluar → padatan ikut → sekat → …*

## Aturan keras

1. Setiap beat `decision` **wajib** punya `newProblem` (kecuali beat terakhir sebelum hasil). Validator menolak rantai yang putus.
2. `newProblem` beat N harus sama (atau secara logis sama) dengan `problem` beat N+1.
3. Satu baris script = satu perubahan di layar; pecah di koma, bukan di tengah frasa.
4. Jumlah beat mengikuti durasi: **4–6 detik per keputusan** untuk 60–75 detik (12–18 beat).
5. Angka ditulis sebagai kata; angka digit hanya untuk overlay grafis dan **wajib** punya `fact_claim`.
6. Hook 0–3 detik: tunjukkan **masalah**, bukan salam. Penutup kembali ke hook (callback).

## Output

```json
{"durationTargetS":66,"language":"id-ID",
 "beats":[
  {"i":1,"role":"hook","problem":"limbah dibuang, tidak ada saluran","decision":null,"newProblem":null,
   "line":"Di rumahmu tidak ada saluran pembuangan?"},
  {"i":2,"role":"decision","problem":null,"decision":"gali lubang dan alirkan","newProblem":"limbah meresap ke tanah",
   "line":"Mulai dari lubang. Alirkan pipa toilet ke dalamnya."}
 ],
 "wordBudget":178,"callback":"Di akhir: kembali ke hook dengan satu kalimat"}
```

## Validasi (dijalankan otomatis)

| Cek | Gagal bila |
|---|---|
| Rantai tersambung | ada `decision` tanpa `newProblem` sebelum hasil |
| Durasi | jumlah kata di luar ±10% budget |
| Angka | ada digit di `line` tanpa `fact_claim` |
| Hook | baris pertama > 12 kata atau memuat sapaan |
| Callback | baris terakhir tidak merujuk hook |

## Referensi

- `references/chain-patterns.md`
- `references/word-budget.md`
