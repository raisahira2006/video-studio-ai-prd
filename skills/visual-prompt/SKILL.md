---
name: visual-prompt
description: Mengubah setiap shot menjadi prompt visual berskema tujuh bagian (subject, action, setting, camera, lighting, lens, style) dengan anchor konsisten antar shot. Gunakan sebelum render gambar atau video AI.
license: MIT
metadata:
  version: 1.0.0
  applies-to: [short, long, shopee_affiliate]
  stage: visual
---

# Visual Prompt

Prompt prosa bebas menghasilkan video yang tidak konsisten antar shot. Skill ini memaksa setiap shot menjadi **objek terstruktur** yang bisa diubah satu variabel tanpa merusak yang lain.

## Tujuh bagian (urutan tetap)

1. `subject` — hal spesifik di frame, bukan "orang".
2. `action` — **satu** aksi per shot.
3. `setting` — tempat + satu detail waktu.
4. `camera` — `size` (extreme close-up, close-up, medium, wide, extreme wide), `move` (static, slow push-in, pull-back, pan, tracking, orbit, crane), `angle` (eye-level, low, high, overhead, dutch).
5. `lighting` — sumber + arah + kualitas ("soft daylight from camera left").
6. `lens` — `focal` (35mm, 50mm, 85mm) + `depth` (shallow/deep).
7. `style` — grade, film look, konsistensi warna.

## Anchor (konsistensi)

Sebutkan ulang **deskripsi produk/karakter/gaya yang identik** di setiap shot pada satu proyek. Contoh anchor: `"rak bumbu lipat kayu jati, dua susun, aksen kuningan"` + `"warm neutral grade, soft daylight"`.

Tanpa anchor, shot ke-4 akan menampilkan produk yang berbeda dari shot ke-1.

## Dual-pass untuk presisi

Bila `needsPrecision` (produk detail, wajah, atau dimensi):
1. Pass 1: hasilkan **still image** dan kunci komposisi.
2. Pass 2: animasikan still sebagai referensi dengan prompt motion saja.

## Larangan

- Prompt tidak memuat harga, klaim, atau teks panjang (teks = caption).
- Tidak ada wajah mirip publik figur, anak di bawah 18 tahun, atau deepfake tanpa consent tercatat.
- Tidak menambah fitur/warna/ukuran produk (khusus kategori Shopee: `error`).

## Format output

```json
{
  "shots": [
    {
      "i": 1,
      "subject": "rak bumbu lipat kayu jati, dua susun, aksen kuningan",
      "action": "tangan membuka rak satu gerakan",
      "setting": "dapur kecil, meja kayu, pagi",
      "camera": {"size":"medium close-up","move":"slow push-in","angle":"eye-level"},
      "lighting": "soft daylight from camera left, gentle shadow",
      "lens": {"focal":"50mm","depth":"shallow"},
      "style": "warm neutral grade, natural color",
      "needsPrecision": true,
      "provider_prompt": "Medium close-up, slow push-in, eye-level of a two-tier folding wooden spice rack with brass accents, a hand opening it in one motion, small kitchen, wooden table, morning, soft daylight from camera left, 50mm shallow depth of field, warm neutral grade"
    }
  ],
  "anchor": "rak bumbu lipat kayu jati, dua susun, aksen kuningan; warm neutral grade; soft daylight"
}
```

## Referensi

- `references/camera-vocabulary.md` — daftar istilah kamera yang dikenali model.
- `references/negative-space.md` — token mana yang layak diberi bobot.
