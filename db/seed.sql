-- =====================================================================
-- Seed minimal: kategori, profil kepatuhan, ruleset (Shopee/YouTube/Meta/TikTok),
-- provider/model contoh, template, musik. Bukan data user.
-- Dijalankan setelah schema.sql.
-- =====================================================================
PRAGMA foreign_keys = ON;

-- ------------------------------------------------------------- provider
INSERT INTO provider (id, kind, display_name, base_url, auth_ref) VALUES
  ('prov_openai',      'openai',            'OpenAI',        'https://api.openai.com/v1',        'keychain:video-studio/openai'),
  ('prov_anthropic',   'anthropic',         'Anthropic',     'https://api.anthropic.com',        'keychain:video-studio/anthropic'),
  ('prov_gemini',      'google',            'Google Gemini', 'https://generativelanguage.googleapis.com', 'keychain:video-studio/gemini'),
  ('prov_fal',         'fal',               'fal.ai',        'https://fal.run',                  'keychain:video-studio/fal'),
  ('prov_openrouter',  'openrouter',        'OpenRouter',    'https://openrouter.ai/api/v1',     'keychain:video-studio/openrouter'),
  ('prov_eleven',      'elevenlabs',        'ElevenLabs',    'https://api.elevenlabs.io',        'keychain:video-studio/elevenlabs'),
  ('prov_minimax',     'minimax',           'MiniMax',       'https://api.minimax.chat',         'keychain:video-studio/minimax');

-- ---------------------------------------------------------------- model
INSERT INTO model (id, provider_id, model_key, display_name, tasks_json, pricing_unit, price_json, limits_json) VALUES
  ('m_gpt_script','prov_openai','gpt-5','GPT-5 (script)','["script","research","vision"]','per_token','{"in":0.00000125,"out":0.00001}','{"max_out_tokens":32000}'),
  ('m_claude_script','prov_anthropic','claude-sonnet-4.6','Claude Sonnet 4.6','["script","research","vision"]','per_token','{"in":0.000003,"out":0.000015}','{"max_out_tokens":64000}'),
  ('m_gemini_script','prov_gemini','gemini-3.1-pro','Gemini 3.1 Pro','["script","research","vision"]','per_token','{"in":0.00000125,"out":0.00001}','{}'),
  ('m_veo_lite','prov_fal','fal-ai/veo3.1/lite','Veo 3.1 Lite','["video"]','per_second','{"720p":0.05,"1080p":0.08}','{"max_duration_s":8,"aspect_ratios":["16:9","9:16"]}'),
  ('m_kling_pro','prov_fal','fal-ai/kling-video/v3/pro','Kling 3.0 Pro','["video"]','per_second','{"720p_audio":0.168,"720p_silent":0.112}','{"max_duration_s":15}'),
  ('m_seedance_mini','prov_fal','bytedance/seedance-2.0/mini','Seedance 2.0 Mini','["video"]','per_second','{"480p":0.07,"720p":0.15}','{"max_duration_s":15}'),
  ('m_flux_img','prov_fal','fal-ai/flux-3/text-to-image','FLUX 3','["image"]','per_image','{"default":0.048}','{}'),
  ('m_eleven_flash','prov_eleven','eleven_flash_v2_5','ElevenLabs Flash v2.5','["tts"]','per_character','{"per_1m":40}','{}'),
  ('m_eleven_v4','prov_eleven','eleven_v4','ElevenLabs v4','["tts"]','per_character','{"per_1m":80}','{}'),
  ('m_minimax_turbo','prov_minimax','speech-2.8-turbo','MiniMax Speech 2.8 Turbo','["tts"]','per_character','{"per_1m":60}','{}'),
  ('m_kokoro_local','prov_openai','kokoro-82m','Kokoro 82M (lokal)','["tts"]','free','{"cost":0}','{}'),
  ('m_whisper_local','prov_openai','whisper-large-v3-turbo','Whisper (lokal)','["subtitle"]','free','{"cost":0}','{}');

-- ------------------------------------------------------- compliance set
INSERT INTO compliance_profile (id, display_name, country) VALUES
  ('short_generic','Short generic',''),
  ('long_generic','Long generic',''),
  ('shopee_id','Shopee Indonesia','ID'),
  ('youtube','YouTube',''),
  ('meta','Instagram & Facebook',''),
  ('tiktok','TikTok','');

INSERT INTO compliance_ruleset (id, profile_id, version_label, effective_date, checked_date, source_note) VALUES
  ('rs_shopee_2026_11','shopee_id','2026.11','2026-11-06','2026-11-29','Shopee Video AIGC + Creator Levelling + Affiliate T&C'),
  ('rs_youtube_2026_11','youtube','2026.11','2026-09-01','2026-11-29','YouTube Branded Content + GenAI disclosure'),
  ('rs_meta_2026_11','meta','2026.11','2026-11-01','2026-11-29','Meta Branded Content Policies'),
  ('rs_tiktok_2026_11','tiktok','2026.11','2026-10-30','2026-11-29','TikTok Branded Content + AIGC + Commercial Music');

INSERT INTO compliance_rule (ruleset_id, code, title, severity, check_kind, params_json, message, fix_hint, source_url, source_date) VALUES
  ('rs_shopee_2026_11','SH-02','AI Level 2 mematikan komisi Shopee','error','ai_level','{"max_ai_level":1}','Video berlabel AI di Shopee Video mematikan komisi Shopee (AMS tetap).','Gunakan footage produk asli; turunkan AI Level ke L0/L1.','https://seller.shopee.com.my/edu/article/27547','2026-11-01'),
  ('rs_shopee_2026_11','SH-03','Wajib shot produk + penggunaan + manfaat','error','required_shot','{"shots":["product","usage","benefit"]}','Video produk Shopee wajib menampilkan produk fisik dan mendemonstrasikan penggunaan serta manfaat.','Tambahkan shot product/usage/benefit berisi footage asli.','https://help.shopee.sg/portal/10/article/199073','2026-09-04'),
  ('rs_shopee_2026_11','SH-07','Konten harus dinamis (bukan still/GIF)','error','dynamic_content','{"min_dynamic_s":3}','Still image, slideshow, dan GIF tidak valid di Shopee Video.','Pastikan ≥3 detik konten bergerak.','https://help.shopee.sg/portal/10/article/199073','2026-09-04'),
  ('rs_shopee_2026_11','SH-08','Tanpa watermark pihak ketiga','error','asset_watermark','{"allow":false}','Asset ber-watermark pihak ketiga dilarang.','Ganti asset atau gunakan export bersih watermark.','https://help.shopee.sg/portal/10/article/199073','2026-09-04'),
  ('rs_shopee_2026_11','SH-10','Durasi Shopee Video 15–60 detik','error','duration','{"min_s":15,"max_s":60}','Durasi video di luar rentang 15–60 detik.','Sesuaikan durasi shot.','https://help.shopee.sg/portal/10/article/171649','2026-09-04'),
  ('rs_shopee_2026_11','SH-01','Label AI wajib bila konten AI','warning','disclosure','{"toggle":"Konten dihasilkan AI"}','Konten AI wajib dilabeli sebelum posting.','Aktifkan toggle Konten dihasilkan AI atau label #BuatanAI.','https://help.shopee.co.id/portal/10/article/197077','2026-08-11'),
  ('rs_shopee_2026_11','SH-04','AI tidak boleh mengubah atribut produk','error','claim_lint','{"patterns":["warna berubah","lebih besar","lebih kecil"]}','AI tidak boleh mengubah fitur, warna, ukuran, bahan, atau bentuk produk.','Gunakan foto/video produk asli.','https://help.shopee.sg/portal/10/article/201777','2026-11-06'),
  ('rs_youtube_2026_11','YT-01','Deklarasi paid promotion','error','disclosure','{"toggle":"Paid promotion"}','Konten affiliate wajib dideklarasikan sebagai branded content.','Aktifkan deklarasi di YouTube Studio.','https://support.google.com/youtube/answer/17596007','2026-09-01'),
  ('rs_youtube_2026_11','YT-02','Label AI untuk media realistis','error','ai_level','{"requires_label_at":2}','Media realistis hasil AI wajib label "AI use".','Aktifkan AI use di Studio atau ganti dengan footage asli.','https://support.google.com/youtube/answer/14328491','2026-05-01'),
  ('rs_meta_2026_11','IG-01','Paid partnership untuk affiliate link','error','disclosure','{"toggle":"Paid partnership"}','Post berisi affiliate link wajib label Paid partnership.','Aktifkan branded content tools dan tambahkan label.','https://help.instagram.com/616901995832907','2026-11-01'),
  ('rs_meta_2026_11','FB-01','Tanpa title card di 3 detik pertama','error','title_card','{"max_card_start_s":3}','Branded content dilarang menampilkan title card di 3 detik pertama.','Mulai dengan footage; geser title card setelah 3 detik.','https://business.facebook.com/policies/brandedcontent/','2026-11-01'),
  ('rs_meta_2026_11','FB-04','Shopee via Facebook harus fan page','error','account_type','{"allowed":["fan_page"]}','Konten affiliate Shopee di Facebook hanya boleh lewat fan page.','Ganti akun target ke fan page.','https://help.shopee.sg/portal/4/article/77189-Shopee-Affiliate-Program','2026-11-06'),
  ('rs_tiktok_2026_11','TT-01','Toggle komersial wajib','error','disclosure','{"toggle":"Disclose commercial content"}','Konten affiliate adalah branded content; toggle komersial wajib.','Aktifkan Disclose commercial content → Paid partnership.','https://ads.us.tiktok.com/resources/help/article/about-the-content-disclosure-setting-for-creators','2026-04-01'),
  ('rs_tiktok_2026_11','TT-05','Musik wajib CML/lisensi komersial','error','music_license','{"allowed":["cml","licensed","own"]}','Konten komersial hanya boleh memakai Commercial Music Library atau lisensi sendiri.','Pilih track ber-tag CML/lisensi komersial.','https://www.soundstripe.com/blogs/tiktok-music-licensing-rules','2026-11-01'),
  ('rs_tiktok_2026_11','TT-06','Butuh konten dinamis ≥3 detik','error','dynamic_content','{"min_dynamic_s":3}','Still frame, loop, dan slideshow berisiko ditolak.','Pastikan konten bergerak di awal.','https://ugc.live/tiktok-faceless-affiliate-policy','2026-11-22'),
  ('rs_tiktok_2026_11','TT-03','Label AI-generated untuk media realistik','error','ai_level','{"requires_label_at":2}','Media sintetis realistis wajib label AI-generated.','Aktifkan label AI-generated.','https://moras.ai/blog/tiktok-ai-content-rules','2026-11-20'),
  -- v1.7 — rule yang sudah ada di COMPLIANCE.md tapi belum punya mesin di seed.
  -- Tanpa baris ini, aturan hanya "tertulis di dokumen" dan tidak pernah dievaluasi.
  ('rs_shopee_2026_11','SH-05','Klaim hasil harus realistis','warning','claim_lint','{"patterns":["instan","100%","permanen","seketika","tanpa usaha"]}','Klaim hasil yang berlebihan (before/after tidak realistis) berisiko ditolak.','Ganti dengan klaim terukur dari fakta listing.','https://help.shopee.sg/portal/10/article/201777','2026-11-06'),
  ('rs_shopee_2026_11','SH-06','Tanpa cerita krisis/emosional fiktif','warning','claim_lint','{"patterns":["hampir kehilangan","rumah kebakaran","sakit parah","bangkrut"]}','Cerita emosional atau krisis fiktif dilarang.','Ganti dengan konteks penggunaan nyata.','https://help.shopee.sg/portal/10/article/201777','2026-11-06'),
  ('rs_shopee_2026_11','SH-09','Video orisinal, bukan repetitif antar-akun','warning','visual_duplicate','{"window_days":30,"min_similarity":0.92}','Video yang menyerupai video lain di akun/workspace berisiko dianggap repetitif.','Ubah hook, urutan shot, atau footage pembuka.','https://help.shopee.sg/portal/10/article/199073','2026-09-04'),
  ('rs_shopee_2026_11','SH-11','Produk digital/tiket/jasa tidak valid','error','product_category','{"deny":["digital","voucher","ticket","service","preorder_digital"]}','Produk digital, tiket, dan jasa tidak valid untuk video affiliate Shopee.','Pilih produk fisik yang dikirim.','https://help.shopee.sg/portal/10/article/199073','2026-09-04'),
  ('rs_shopee_2026_11','SH-12','Tanpa individu di bawah 18 tahun','error','min_age_consent','{"min_age":18,"requires_consent":true}','Menampilkan individu di bawah 18 tahun dilarang tanpa izin wali.','Ganti footage; atau lampirkan consent wali di metadata asset.','https://help.shopee.co.id/portal/10/article/197077','2026-08-11'),
  ('rs_shopee_2026_11','SH-13','Tanpa tiruan orang/figur publik','error','likeness_consent','{"allow_synthetic_face":false,"requires_consent":true}','Meniru orang atau figur publik (termasuk deepfake) dilarang tanpa izin.','Gunakan presenter milik sendiri dengan consent tercatat.','https://help.shopee.co.id/portal/10/article/197077','2026-08-11'),
  ('rs_shopee_2026_11','SH-14','Konten yang dilarang','error','product_category','{"deny":["ilegal","tembakau","judi","senjata","pornografi","kekerasan","hate"]}','Kategori produk/konten ini dilarang di Shopee Video.','Keluarkan produk tersebut dari rencana konten.','https://help.shopee.co.id/portal/4/article/71217','2026-09-04'),
  ('rs_youtube_2026_11','YT-07','Musik tunduk Content ID','error','music_content_id','{"allowed":["cml","licensed","own"]}','Musik berhak cipta tanpa lisensi berisiko klaim Content ID.','Pakai pustaka YouTube Audio Library atau track berlisensi.','https://support.google.com/youtube/answer/2797466','2026-05-01'),
  ('rs_meta_2026_11','FB-02','Kartu interstitial maksimum 3 detik','warning','title_card','{"max_card_duration_s":3}','Kartu interstitial lebih dari 3 detik melanggar branded content policy.','Pendekkan kartu judul menjadi <= 3 detik.','https://business.facebook.com/policies/brandedcontent/','2026-11-01'),
  ('rs_meta_2026_11','IG-04','Akun harus akun profesional','warning','account_type','{"allowed":["creator","business"]}','Branded content tools hanya tersedia untuk akun profesional.','Ubah tipe akun Instagram menjadi Creator/Business.','https://help.instagram.com/1372533836927082','2026-11-01'),
  ('rs_tiktok_2026_11','TT-02','Caption wajib #ad (hashtag saja tidak cukup tanpa toggle)','error','disclosure','{"toggle":"Disclose commercial content","caption_prefix":"#ad"}','Hashtag saja tidak memicu label; toggle komersial tetap wajib dan #ad di awal caption membantu.','Tambahkan #ad di awal caption DAN aktifkan toggle.','https://ugc.live/tiktok-faceless-affiliate-policy','2026-11-22'),
  ('rs_tiktok_2026_11','TT-04','Dobel pengungkapan: komersial dan AI','error','disclosure','{"requires_all":["Disclose commercial content","AI-generated"]}','Konten affiliate yang juga memakai media AI wajib dua label.','Aktifkan kedua label sebelum posting.','https://ugc.live/tiktok-faceless-affiliate-policy','2026-11-22'),
  ('rs_tiktok_2026_11','TT-08','AI tidak boleh mengubah produk','error','claim_lint','{"patterns":["warna berubah","lebih besar","lebih kecil","berbeda dari aslinya"]}','Klaim/visual yang mengubah atribut produk dilarang.','Gunakan footage produk asli.','https://moras.ai/blog/tiktok-ai-content-rules','2026-11-20'),
  ('rs_tiktok_2026_11','TT-07','AI voice/prerecorded dilarang di LIVE','error','format_live','{"allow_tts_in_live":false}','Format LIVE tidak boleh memakai suara AI atau materi prerecorded.','Gunakan format video biasa, bukan LIVE.','https://seller-us.tiktok.com/university/essay?knowledge_id=4984474064766737','2026-11-01'),
  ('rs_tiktok_2026_11','TT-09','Repost/stock footage berisiko','warning','asset_origin','{"warn_sources":["stock","repost"],"min_original_ratio":0.6}','Konten repost/stock berisiko diturunkan jangkauannya.','Pastikan >= 60% footage orisinal.','https://ugc.live/tiktok-faceless-affiliate-policy','2026-11-22'),
  ('rs_youtube_2026_11','YT-05','Tidak melabeli konten AI berisiko suspensi YPP','warning','disclosure','{"toggle":"AI use","requires_when_ai_level":2}','Tidak melabeli konten AI realistis berisiko penghapusan dan suspensi YPP.','Aktifkan AI use atau ganti dengan footage asli.','https://support.google.com/youtube/answer/14328491','2026-05-01'),
  ('rs_youtube_2026_11','YT-06','Pengungkapan affiliate idealnya verbal + deskripsi','warning','disclosure','{"toggle":"paid promotion","also_require_text":["description","verbal"]}','Pengungkapan affiliate paling kuat bila verbal DAN di deskripsi.','Tambahkan kalimat verbal di awal + baris deskripsi.','https://subforsub.org/blog/YouTube Brand Deal Disclosure: 2026 Ultimate Compliance Guide','2026-11-01'),
  ('rs_meta_2026_11','FB-03','Tanpa pre/mid/post-roll iklan di dalam video','warning','ad_slot','{"allow_in_video_ads":false}','Branded content tidak boleh memuat iklan di dalam video.','Keluarkan slot iklan dari timeline; gunakan fitur iklan platform.','https://business.facebook.com/policies/brandedcontent/','2026-11-01');

-- ------------------------------------------------------------- kategori
INSERT INTO video_category (id, display_name, aspect_ratios_json, duration_min_s, duration_max_s, scene_min, scene_max, structure_json, required_shots_json, compliance_profile, max_ai_level) VALUES
  ('short','Short','["9:16"]',15,60,4,10,'["hook","body","cta"]','["hook","cta"]','short_generic',2),
  ('long','Long','["16:9"]',180,900,20,80,'["cold_open","chapter","recap","cta"]','["hook","cta"]','long_generic',2),
  ('shopee_affiliate','Shopee Affiliate','["9:16","1:1"]',15,60,3,8,'["hook","problem","demo","benefit","cta"]','["product","usage","benefit"]','shopee_id',1);

INSERT INTO video_category (id, display_name, aspect_ratios_json, duration_min_s, duration_max_s, scene_min, scene_max, structure_json, required_shots_json, compliance_profile, max_ai_level, script_template, scene_engine, max_shot_seconds, check_profile) VALUES
  ('explainer3d','3D Explainer (mesin/sistem)','["9:16"]',55,80,10,20,'["hook","problem","decision","new_problem","result","callback"]','["hook","callback"]','short_generic',1,'explain-chain','both',8,'eng3d'),
  ('explainer2d','Explainer animasi 2D','["9:16"]',25,65,6,14,'["hook","problem","decision","result","cta"]','["hook","cta"]','short_generic',1,'explain-chain','threejs',6,NULL),
  ('comparison','Perbandingan A vs B','["9:16"]',25,65,4,10,'["test","measure","result","verdict"]','["hook","cta"]','short_generic',1,'comparison','threejs',6,NULL),
  ('teardown','Bongkar / review produk','["9:16"]',40,95,6,16,'["proof","problem","fix","result"]','["product","usage"]','shopee_id',1,'teardown','threejs',6,NULL),
  ('howto','Tutorial langkah','["9:16"]',25,95,4,20,'["promise","step","result"]','["hook","cta"]','short_generic',1,'howto','threejs',6,NULL);

-- -------------------------------------------------------------- template
INSERT INTO template (id, name, category_id, aspect_ratio, engine, manifest_json, required_slots_json, is_builtin) VALUES
  ('tpl_vertical_fast','Vertical Fast','short','9:16','html_react','{"caption":"bold","transition":"cut","safe_area":{"top":0.12,"bottom":0.18}}','["hook_visual","body_visuals","cta_visual"]',1),
  ('tpl_chaptered','Chaptered Documentary','long','16:9','remotion','{"chapters":true,"lower_third":true,"broll_period_s":6}','["cold_open","chapter_cards","recap"]',1),
  ('tpl_shopee_demo','Shopee Demo','shopee_affiliate','9:16','html_react','{"caption":"bold","title_card_after_s":3,"product_focus":true,"price_badge":true}','["product","usage","benefit","cta"]',1),
  ('tpl_shopee_unboxing','Shopee Unboxing','shopee_affiliate','9:16','html_react','{"title_card_after_s":3,"hands_only":true}','["product","usage","benefit"]',1);

-- ---------------------------------------------------------------- musik
INSERT INTO music_track (id, title, artist, license_type, license_note, commercial_ok) VALUES
  ('mtr_cml_upbeat','Upbeat Commercial 01','CML Catalog','cml','TikTok Commercial Music Library',1),
  ('mtr_rf_chill','Chill Business 02','Royalty Free Co','royalty_free','Lisensi komersial per-seat',1),
  ('mtr_unknown_sample','Unknown Sample','-','unknown','Tidak jelas',0);

-- ------------------------------------------------- library resep builtin
INSERT INTO pipeline_recipe (id, workspace_id, name, description, category_id, config_json, flow_json, is_builtin) VALUES
  ('rcp_short_30',NULL,'Short 30s · Hook-Value-CTA','Resep video pendek 9:16: hook 3 varian, 5 blok, caption 2-4 kata','short',
   '{"models":{"script":"m_gpt_script","tts":"m_eleven_flash","image":"m_flux_img"},"template":"tpl_vertical_fast","skillParams":{"shotSeconds":[2,4],"wpm":165,"captionWords":[2,4]}}',
   '[{"step":"brief","skill":"research-brief"},{"step":"hook","skill":"hook-lab"},{"step":"script","skill":"script-short"},{"step":"visual","skill":"visual-shotlist"},{"step":"prompt","skill":"visual-prompt"}]',1),
  ('rcp_long_10',NULL,'Long 10m · Chaptered','Resep 16:9: hook 30s, 5 bab, re-hook menit 2-3, timestamp','long',
   '{"models":{"script":"m_claude_script","tts":"m_eleven_v4"},"template":"tpl_chaptered","skillParams":{"wpm":155,"chapterMinutes":[2,4],"rehookAtS":180}}',
   '[{"step":"brief","skill":"research-brief"},{"step":"hook","skill":"hook-lab"},{"step":"script","skill":"script-long"},{"step":"visual","skill":"visual-shotlist"}]',1),
  ('rcp_shopee_30',NULL,'Shopee 30s · Demo produk nyata','Resep Shopee: pertanyaan pembeli, 2 demo, CTA keranjang, AI level maks 1','shopee_affiliate',
   '{"models":{"script":"m_gpt_script","tts":"m_eleven_flash"},"template":"tpl_shopee_demo","skillParams":{"maxAiLevel":1,"requiredShots":["product","usage","benefit"],"claimSource":"facts_only"}}',
   '[{"step":"brief","skill":"research-brief"},{"step":"hook","skill":"hook-lab"},{"step":"script","skill":"script-shopee"},{"step":"visual","skill":"visual-shotlist"},{"step":"lint","skill":"claim-lint"},{"step":"compliance","skill":"affiliate-compliance-map"}]',1);

INSERT INTO workspace (id, name, slug, default_locale) VALUES
  ('ws_demo','Contoh Brand','contoh-brand','id-ID');

INSERT INTO script_library (id, workspace_id, name, category_id, language, content_md, content_json, ai_level, hook_formula, est_duration_s, word_count, tags_json) VALUES
  ('slib_example_short','ws_demo','Contoh: 3 kebiasaan menyimpan kopi','short','id-ID',
   '# Contoh script short
Hook: "Kopi kamu pahit? Bukan bijinya."',
   '{"scenes":[{"i":1,"role":"hook","t":3,"vo":"Kopi kamu pahit? Bukan bijinya.","onScreen":"BUKAN BIJINYA","visual":"gelas kopi diangkat, uap terlihat"},{"i":2,"role":"body","t":12,"vo":"Tiga kebiasaan ini bikin aroma hilang.","onScreen":"3 KEBIASAAN","visual":"tiga stop-motion wadah"}]}',
   0,'curiosity_gap',30,18,'["kopi","edukasi"]');

INSERT INTO script_library_version (id, library_id, version, content_json, content_hash, note) VALUES
  ('slibv_example_short_1','slib_example_short',1,
   '{"scenes":[{"i":1,"role":"hook","t":3,"vo":"Kopi kamu pahit? Bukan bijinya."}]}','sha256:example','seed');


-- --------------------------------------------- packs: skill + resep + playbook
INSERT INTO pack (id, kind, display_name, description, origin) VALUES
  ('video-studio/hook-lab','skill','Hook Lab','3 varian hook 3 lapis','bundled'),
  ('video-studio/script-shopee','skill','Script Shopee','Struktur demo produk nyata','bundled'),
  ('video-studio/visual-prompt','skill','Visual Prompt','Prompt visual 7 bagian + anchor','bundled'),
  ('video-studio/shopee-demo-30s','recipe','Shopee 30s Demo','Resep kategori Shopee','bundled'),
  ('video-studio/tiktok-fyp','playbook','TikTok FYP','Sinyal distribusi TikTok','bundled'),
  ('video-studio/yt-shorts','playbook','YouTube Shorts','Sinyal resmi Shorts (tanpa bobot)','bundled'),
  ('video-studio/yt-long','playbook','YouTube Long','Retensi long-form','bundled'),
  ('video-studio/shopee-video','playbook','Shopee Video','Sinyal Shopee Video','bundled');

INSERT INTO pack_version (id, pack_id, version, channel, manifest_json, content_hash, confidence, effective_date, checked_date) VALUES
  ('pv_hook_lab_120','video-studio/hook-lab','1.2.0','bundled','{"task":"script","outputs":["variants[]","chosen"]}','sha256:pv_hook_lab_120','medium','2026-11-01','2026-11-29'),
  ('pv_script_shopee_110','video-studio/script-shopee','1.1.0','bundled','{"task":"script","guards":["aiLevel<=1","requiredShots"]}','sha256:pv_script_shopee_110','medium','2026-11-06','2026-11-29'),
  ('pv_visual_prompt_100','video-studio/visual-prompt','1.0.0','bundled','{"task":"image"}','sha256:pv_visual_prompt_100','high','2026-11-01','2026-11-29'),
  ('pv_shopee_demo_110','video-studio/shopee-demo-30s','1.1.0','bundled','{"category":"shopee_affiliate"}','sha256:pv_shopee_demo_110','medium','2026-11-06','2026-11-29'),
  ('pv_tiktok_2026_11','video-studio/tiktok-fyp','2026.11.1','bundled',
   '{"signals":[{"id":"completion","weight":0.35},{"id":"rewatch","weight":0.20},{"id":"save","weight":0.15},{"id":"share","weight":0.15},{"id":"comment","weight":0.10},{"id":"first_frame","weight":0.05}],"hardRules":[{"id":"hook_window","maxSec":1.2}],"softRules":[{"id":"ideal_length","minSec":45,"maxSec":90}]}',
   'sha256:pv_tiktok_2026_11','medium','2026-11-01','2026-11-29'),
  ('pv_yt_shorts_2026_11','video-studio/yt-shorts','2026.11.1','bundled',
   '{"signals":[{"id":"chose_to_view","weight":"unpublished"},{"id":"avg_view_duration","weight":"unpublished"},{"id":"avg_pct_viewed","weight":"unpublished"},{"id":"likes","weight":"unpublished"},{"id":"post_watch_survey","weight":"unpublished"}],"hardRules":[],"note":"YouTube tidak mempublikasikan bobot"}',
   'sha256:pv_yt_shorts_2026_11','high','2026-11-01','2026-11-29'),
  ('pv_yt_long_2026_11','video-studio/yt-long','2026.11.1','bundled',
   '{"hardRules":[{"id":"hook_complete_by_s","value":30},{"id":"rehook_at_s","value":[120,180]},{"id":"pattern_interrupt_max_s","value":90},{"id":"chapter_len_min","value":[120,240]}],"retentionTargets":{"1-3":60,"3-5":50,"5-10":45,"10-20":40,"20-60":35}}',
   'sha256:pv_yt_long_2026_11','medium','2026-11-01','2026-11-29'),
  ('pv_shopee_video_2026_11','video-studio/shopee-video','2026.11.1','bundled',
   '{"hardRules":[{"id":"hook_window","maxSec":3},{"id":"dynamic_min_s","value":3},{"id":"max_ai_level","value":1}],"softRules":[{"id":"cta_after_aha","value":true}],"note":"Algoritma Shopee tidak dipublikasikan; ini prior dari laporan kreator"}',
   'sha256:pv_shopee_video_2026_11','low','2026-11-01','2026-11-29');

INSERT INTO pack_source (version_id, url, source_date, source_type, community_claim) VALUES
  ('pv_tiktok_2026_11','https://github.com/sergebulaev/tiktok-skills/blob/main/references/hook-formulas.md','2026-11-01','creator_report',1),
  ('pv_tiktok_2026_11','https://www.vidau.ai/newblog/tiktok-shop-affiliate-program-2026/','2026-10-15','data_analysis',1),
  ('pv_yt_shorts_2026_11','https://support.google.com/youtube/answer/9315727','2026-11-01','official',0),
  ('pv_yt_shorts_2026_11','https://outlierkit.com/resources/youtube-shorts-algorithm/','2026-11-10','staff',0),
  ('pv_yt_long_2026_11','https://github.com/aicodedecode/awesome-muse-skills/blob/main/skills-imported/long-form-video/SKILL.md','2026-10-01','community',1),
  ('pv_yt_long_2026_11','https://allin1panel.com/testing-youtube-chapters-on-50-videos/','2026-09-20','data_analysis',0),
  ('pv_shopee_video_2026_11','https://sitemas.com/blog/strategi-shopee-video-affiliate','2026-10-05','creator_report',1);

INSERT INTO pack_install (id, pack_id, version, channel, is_pinned, auto_check) VALUES
  ('inst_hook_lab','video-studio/hook-lab','1.2.0','bundled',0,1),
  ('inst_script_shopee','video-studio/script-shopee','1.1.0','bundled',0,1),
  ('inst_visual_prompt','video-studio/visual-prompt','1.0.0','bundled',0,1),
  ('inst_shopee_demo','video-studio/shopee-demo-30s','1.1.0','bundled',0,1),
  ('inst_tiktok_fyp','video-studio/tiktok-fyp','2026.11.1','bundled',0,1),
  ('inst_yt_shorts','video-studio/yt-shorts','2026.11.1','bundled',0,1),
  ('inst_yt_long','video-studio/yt-long','2026.11.1','bundled',0,1),
  ('inst_shopee_video','video-studio/shopee-video','2026.11.1','bundled',0,1);

-- --------------------------------------------- paket 3D engineering explainer
INSERT INTO pack (id, kind, display_name, description, origin) VALUES
  ('video-studio/eng3d-brief','skill','3D Brief','Satu mekanisme + tabel fakta','bundled'),
  ('video-studio/eng3d-script-chain','skill','3D Script Chain','Rantai keputusan, setiap keputusan melahirkan masalah baru','bundled'),
  ('video-studio/eng3d-visual-spec','skill','3D Visual Spec','Spec visual per scene + aturan gerak','bundled'),
  ('video-studio/eng3d-cue-timing','skill','3D Cue Timing','Cue menempel pada kata, bukan detik','bundled'),
  ('video-studio/scene-precheck','skill','Scene Precheck','Pemeriksa scene tanpa render','bundled'),
  ('video-studio/ref-teardown','skill','Reference Teardown','Angka gaya dari video referensi + batas etika','bundled'),
  ('video-studio/recipe-explainer3d-65s','recipe','3D Explainer 65s','Resep 12-18 beat, 9:16, 60-75 s','bundled'),
  ('video-studio/explainer-retention','playbook','Explainer Retention','Hook 3 s, satu keputusan per 4-6 s','bundled');

INSERT INTO pack_version (id, pack_id, version, channel, manifest_json, content_hash, confidence, effective_date, checked_date) VALUES
  ('pv_eng3d_brief_100','video-studio/eng3d-brief','1.0.0','bundled','{"task":"script","outputs":["brief","factTable[]"]}','sha256:pv_eng3d_brief_100','medium','2026-11-29','2026-11-29'),
  ('pv_eng3d_chain_100','video-studio/eng3d-script-chain','1.0.0','bundled','{"task":"script","guards":["newProblemForEachDecision"]}','sha256:pv_eng3d_chain_100','medium','2026-11-29','2026-11-29'),
  ('pv_eng3d_vspec_100','video-studio/eng3d-visual-spec','1.0.0','bundled','{"task":"script","outputs":["scenes[] with verbs"]}','sha256:pv_eng3d_vspec_100','medium','2026-11-29','2026-11-29'),
  ('pv_eng3d_cue_100','video-studio/eng3d-cue-timing','1.0.0','bundled','{"task":"subtitle","guards":["noManualSeconds"]}','sha256:pv_eng3d_cue_100','high','2026-11-29','2026-11-29'),
  ('pv_precheck_100','video-studio/scene-precheck','1.0.0','bundled','{"task":"scene3d","guards":["numbersFromFactTable"]}','sha256:pv_precheck_100','high','2026-11-29','2026-11-29'),
  ('pv_teardown_100','video-studio/ref-teardown','1.0.0','bundled','{"task":"research","outputs":["styleNumbers","takenNotTaken"]}','sha256:pv_teardown_100','medium','2026-11-29','2026-11-29'),
  ('pv_recipe_3d_100','video-studio/recipe-explainer3d-65s','1.0.0','bundled','{"category":"explainer3d"}','sha256:pv_recipe_3d_100','medium','2026-11-29','2026-11-29'),
  ('pv_expl_ret_100','video-studio/explainer-retention','1.0.0','bundled','{"hardRules":[{"id":"hook_window","maxSec":3},{"id":"decision_every_s","minSec":4,"maxSec":6}],"softRules":[{"id":"callback_closing","value":true}]}','sha256:pv_expl_ret_100','medium','2026-11-29','2026-11-29');

INSERT INTO pack_source (version_id, url, source_date, source_type, community_claim) VALUES
  ('pv_expl_ret_100','https://github.com/davidalfasunarna/3d-engineering-video-claude-skills','2026-11-23','data_analysis',0),
  ('pv_teardown_100','https://github.com/davidalfasunarna/3d-engineering-video-claude-skills','2026-11-23','data_analysis',0);

INSERT INTO pack_install (id, pack_id, version, channel, is_pinned, auto_check) VALUES
  ('inst_eng3d_brief','video-studio/eng3d-brief','1.0.0','bundled',0,1),
  ('inst_eng3d_chain','video-studio/eng3d-script-chain','1.0.0','bundled',0,1),
  ('inst_eng3d_vspec','video-studio/eng3d-visual-spec','1.0.0','bundled',0,1),
  ('inst_eng3d_cue','video-studio/eng3d-cue-timing','1.0.0','bundled',0,1),
  ('inst_precheck','video-studio/scene-precheck','1.0.0','bundled',0,1),
  ('inst_teardown','video-studio/ref-teardown','1.0.0','bundled',0,1),
  ('inst_recipe_3d','video-studio/recipe-explainer3d-65s','1.0.0','bundled',0,1),
  ('inst_expl_ret','video-studio/explainer-retention','1.0.0','bundled',0,1);

-- ------------------------------------------------------- requirements (FR-16)
INSERT INTO requirement (id, platform, title, min_version, is_required, check_kind, check_spec_json, install_method, install_spec_json, approx_size_mb, feature_gate, doc_url) VALUES
  ('RQ-01','windows','Windows 10 1809+','10.0.17763',1,'os_version','{}','none','{}',NULL,NULL,'https://tauri.app/distribute/'),
  ('RQ-01','macos','macOS 13+','13.0',1,'os_version','{}','none','{}',NULL,NULL,'https://tauri.app/distribute/'),
  ('RQ-01','linux','glibc 2.35+ / Ubuntu 22.04+','2.35',1,'os_version','{}','none','{}',NULL,NULL,'https://tauri.app/distribute/'),
  ('RQ-02','all','Arsitektur x86_64 atau arm64',NULL,1,'arch','{"allowed":["x86_64","aarch64"]}','none','{}',NULL,NULL,NULL),
  ('RQ-03','all','Ruang disk minimum','800',1,'disk','{"min_free_mb":800}','none','{}',NULL,NULL,NULL),
  ('RQ-04','windows','WebView2 Runtime','109',1,'registry','{"key":"HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients"}','winget','{"id":"Microsoft.EdgeWebView2Runtime"}',72,NULL,'https://developer.microsoft.com/microsoft-edge/webview2/'),
  ('RQ-05','windows','VC++ 2015-2022 Redistributable x64','14.40',1,'registry','{"key":"HKLM\\SOFTWARE\\Microsoft\\VisualStudio\\14.0\\VC\\Runtimes\\x64","value":"Installed"}','bootstrapper','{"file":"vc_redist.x64.exe"}',25,NULL,NULL),
  ('RQ-06','linux','libwebkit2gtk-4.1, libgtk-3, libayatana-appindicator3',NULL,1,'package','{"deb":["libwebkit2gtk-4.1-0","libgtk-3-0","libayatana-appindicator3-1"],"rpm":["webkit2gtk4.1","gtk3","libappindicator-gtk3"]}','manual','{"note":"aplikasi tidak menjalankan sudo; .deb menangani via Depends"}',NULL,NULL,NULL),
  ('RQ-06','linux-appimage','Dependensi GTK/WebKit (AppImage tidak mendeklarasikan Depends)',NULL,1,'package','{"deb":["libwebkit2gtk-4.1-0","libgtk-3-0","libayatana-appindicator3-1"]}','manual','{"note":"tampilkan perintah apt/dnf untuk disalin"}',NULL,NULL,NULL),
  ('RQ-07','macos','macOS 13 Ventura+',NULL,1,'os_version','{"min":"13.0"}','none','{}',NULL,NULL,'https://support.apple.com/macos'),
  ('RQ-09','macos','Arsitektur cocok dengan build (arm64/x86_64)',NULL,1,'arch','{"allowed":["aarch64","x86_64"],"note":"universal binary menerima keduanya"}','none','{}',NULL,NULL,NULL),
  ('RQ-10','macos','Gatekeeper: aplikasi ditandatangani & dinotarisasi',NULL,1,'binary','{"check":"spctl -a -vv /Applications/Video Studio.app","expect":"accepted"}','none','{}',NULL,NULL,'https://support.apple.com/guide/security'),
  ('RQ-11','macos','Ruang disk tambahan untuk cache render',NULL,0,'disk','{"min_free_mb":2048}','none','{}',NULL,'render',''),
  ('RQ-12','windows','Arsitektur x64 atau arm64 (build terpisah)',NULL,1,'arch','{"allowed":["x86_64","aarch64"],"note":"installer menolak arsitektur lain"}','none','{}',NULL,NULL,NULL),
  ('RQ-17','windows','Komponen opsional Windows (Media Foundation) untuk encoder hardware',NULL,0,'package','{"feature":"MediaPlayback","dism":"dism /online /get-featureinfo /featurename:MediaPlayback"}','manual','{"note":"tanpa ini fallback ke OpenH264 software"}',NULL,'hw_encode',''),
  ('RQ-13','windows','Mode instalasi: per-user (tanpa admin) atau per-machine',NULL,0,'os_version','{"note":"perMachine butuh elevation; perUser ke LOCALAPPDATA"}','none','{}',NULL,NULL,NULL),
  ('RQ-14','linux','glibc >= 2.35 terverifikasi dari libc nyata',NULL,1,'binary','{"check":"ldd --version","expect":"GLIBC 2.35+"}','none','{}',NULL,NULL,NULL),
  ('RQ-15','linux','Font & ikon tema tersedia (minimal Adwaita)',NULL,0,'package','{"deb":["fonts-dejavu-core","adwaita-icon-theme"]}','manual','{}',NULL,'ui_icons',''),
  ('RQ-16','linux','Sesi desktop Wayland dideteksi (XWayland fallback)',NULL,0,'os_version','{"env":"XDG_SESSION_TYPE","values":["wayland","x11"]}','none','{}',NULL,'wayland',NULL),
  ('RQ-08','all','FFmpeg build LGPL',NULL,1,'binary','{"binary":"ffmpeg","forbid_flags":["--enable-gpl"],"expect":"LGPL"}','bundled','{}',40,'render','https://ffmpeg.org/legal.html'),
  ('OQ-01','all','Blender 4.2+ dengan addon MCP',NULL,0,'binary','{"binary":"blender"}','manual','{}',320,'blender3d','https://www.blender.org/'),
  ('OQ-02','all','Encoder hardware (opsional)',NULL,0,'encoder','{"prefer":["h264_videotoolbox","h264_mf","h264_vaapi","h264_nvenc"]}','none','{}',NULL,'hw_encode',NULL),
  ('OQ-03','all','API key provider (diisi saat onboarding)',NULL,0,'api_key','{}','none','{}',NULL,'ai','https://developer.mozilla.org'),
  ('OQ-04','all','Dukungan WebGL2','2',0,'webgl','{}','none','{}',NULL,'gpu_backend',NULL);

INSERT INTO schema_migrations (version, name) VALUES (1, 'initial-schema');
