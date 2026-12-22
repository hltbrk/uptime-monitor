# Uptime Monitor — Teknik özet

Kullanıcıların web sitelerini 30 saniyeden 10 dakikaya kadar aralıklarla kontrol eden, sonuçları Postgres'e yazan, durumu canlı bir dashboard'da gösteren, site düşünce ve düzelince mail gönderen ve herkese açık bir status sayfası sunan bir uptime izleme uygulaması.

**Yığın:** Laravel for Rust 0.4.0 (Axum + Tokio), PostgreSQL 18, Redis 8, Inertia + React + TypeScript, Vite. Tamamı Docker Compose ile tek imajdan çalışır.

Bu belge yalnızca kodda ve [`gelistirme-notlari.md`](gelistirme-notlari.md)'de gerçekten olanlara dayanır. Ölçümler oradaki gerçek çalıştırmalardan alınmıştır.

**Kapsam:** MVP (Aşama 0–10), ardından eklentilerden E4 (güvenlik ve dayanıklılık) ve E6 (Docker/Coolify). E1 (Redis kuyruğu), E2 (Reverb), E3 (eşik/Slack) ve E5 (gözlemlenebilirlik) kullanıcı kararıyla atlandı (2026-12-22).

---

## 1. Mimari

```mermaid
flowchart LR
    browser["Tarayıcı<br/>dashboard · detay · status sayfası"]
    guest["Misafir<br/>/status/{slug}"]
    proxy["Traefik (Coolify)"]

    subgraph image["Tek imaj: uptime-monitor (tini -g → binary)"]
        app["app<br/>HTTP sunucu + Inertia<br/>handler'lar, policy'ler, SSE"]
        worker["worker<br/>queue:work --concurrency=10<br/>RunCheck · PruneChecks · mail"]
        scheduler["scheduler<br/>schedule:work<br/>30 sn tick · 00:10 UTC temizlik"]
        migrate["migrate<br/>migrate --force (bir kez)"]
    end

    pg[("PostgreSQL<br/>monitors · checks · incidents<br/>status_pages · daily_uptime<br/>jobs · cache · sessions")]
    redis[("Redis<br/>pub/sub: check tamamlandı")]
    site["İzlenen siteler<br/>(yalnızca public IP)"]
    mail["Mail (MAIL_MAILER=log)"]

    browser --> proxy --> app
    guest --> proxy
    app <--> pg
    app -- "subscribe (kullanıcının kanalı)" --> redis
    scheduler -- "vadesi gelenleri kuyruğa at" --> pg
    worker -- "job al / check yaz" --> pg
    worker -- "HTTP GET/HEAD" --> site
    worker -- "publish" --> redis
    worker --> mail
    migrate --> pg
```

- **Web (`app`):** Inertia sayfaları (`resources/js/pages`), handler'lar (`src/http/handlers`), `MonitorPolicy` / `StatusPagePolicy`. Canlı akış `GET /dashboard/stream` (SSE).
- **Scheduler:** 30 saniyede bir yalnızca "vadesi gelenleri bul ve kuyruğa at" işini yapar. HTTP isteği hiçbir zaman scheduler'da çalışmaz.
- **Kuyruk:** `database` sürücüsü (`jobs` tablosu). Worker'lar `RunCheck`, `PruneChecks` ve kuyruklu mail bildirimlerini çalıştırır.
- **Redis:** yalnızca pub/sub için. Kuyruk ve cache Postgres'te.
- **Container sınırları (E6):** `app`, `worker`, `scheduler` ve `migrate` aynı imajın farklı komutlarıdır. `postgres` ve `redis` named volume'lu ayrı servislerdir. `compose.yaml`'da host port yok; dışarıya yalnızca proxy üzerinden `app:8000` açılır.

---

## 2. Bir kontrolün uçtan uca yolculuğu

```mermaid
sequenceDiagram
    autonumber
    participant S as Scheduler
    participant Q as jobs tablosu
    participant W as Worker (RunCheck)
    participant T as İzlenen site
    participant DB as Postgres
    participant R as Redis
    participant B as Tarayıcı (SSE)

    S->>DB: is_active AND next_check_at ≤ tick
    S->>Q: her monitör için RunCheck (unique_for 60 sn)
    Q->>W: job
    W->>W: SSRF ön kontrolü (IP literal, localhost)
    W->>T: GET/HEAD, timeout_ms, süre ölçümü
    T-->>W: status kodu / timeout / bağlantı hatası
    W->>DB: BEGIN · monitör satırı FOR UPDATE
    W->>DB: check satırı, durum, next_check_at = plan + aralık
    alt up → down
        W->>DB: incident aç
        W->>Q: MonitorDown maili (commit sonrası)
    else down → up
        W->>DB: incident kapat
        W->>Q: MonitorRecovered maili (commit sonrası)
    end
    W->>DB: COMMIT
    W->>R: publish monitors.user.{id}
    R-->>B: event: update → rozet, süre, son kontrol
```

1. **Tick** — `src/console/mod.rs`: `dispatch_due_checks`, `every_thirty_seconds()`, `without_overlapping_for(1 dk)`, paylaşılan `database` cache store.
2. **Kuyruğa atma** — `src/jobs/run_check.rs`: `RunCheck` için `tries = 1`, `timeout = 45 sn`, `unique_for = 60 sn`. Aynı monitör aynı anda iki kez kuyrukta olamaz.
3. **İstek** — `src/services/check_runner.rs`: `CheckClient`, kendi reqwest istemcisini kullanır. `no_proxy`, yalnızca public IP döndüren DNS çözümleyici ve yönlendirme politikası `src/services/check_targets.rs`'te. Sonuç sınıfları: başarılı, beklenmeyen status, timeout, bağlantı hatası, engellendi (`blocked:`).
4. **Kayıt** — `run_check::record`: transaction ve satır kilidi içinde çalışır. Job'ın gördüğü monitör ayarları değişmişse sonuç atılır. `next_check_at` planlanan zamana eklenerek ilerler; uzun bir kesintiden sonra `now + aralık`'a atlar.
5. **Durum geçişi** — aynı transaction'da: `up → down` incident açar, `down → up` kapatır. Bildirim yalnızca geçişte gönderilir (`src/notifications.rs`) ve kuyruğa commit'ten sonra girer.
6. **Canlı yayın** — `src/events/mod.rs`: `CheckCompleted::publish` commit'ten sonra çalışır. Redis hatası check'i düşürmez.
7. **Tarayıcı** — `src/http/handlers/dashboard_stream.rs` yalnızca oturumdaki kullanıcının kanalına abone olur. `resources/js/hooks/useLiveMonitors.ts`: `useEventStream`, her `subscribed` olayından sonra DB'den yeniden yükleme yapar ve koparsa 5 sn sonra yeniden bağlanır.
8. **Görünüm** — dashboard (24 saatlik özet, tek sorgu), detay sayfası (5 dk'lık kovalarla 24 saatlik grafik, uptime, incident'lar), status sayfası (90 günlük çubuklar, 30 sn cache).

Ölçülmüş örnek (Aşama 10): yerel site kapatıldı → 09:27:32.650'de `Connection refused` → incident açıldı → 09:27:32.697'de "erişilemiyor" maili log'da göründü.

---

## 3. Teknik kararlar

| Karar | Neden | Değerlendirilen alternatif | Bedeli |
| --- | --- | --- | --- |
| **30 sn tick, aralık yalnızca 30/60/120/300/600 sn** (form + DB CHECK) | Her aralık tick'in katı olunca kontrol hiç geç kalmaz; dakika altı zamanlamayı gösterir | 60 sn alt sınır + dakikalık cron (daha basit) | Dakika altı görev, paylaşılan cache ve `schedule:work` gerektirir |
| **`next_check_at` planlanan zamana eklenir** | 30,2 sn süren bir tur aralığı kaydırmaz | Tamamlanma anı + aralık | Uzun kesintiden sonra kaçırılan kontroller geri doldurulmaz |
| **`RunCheck` `tries = 1`** | Retry ikinci bir ölçüm olur; sitenin hatası job hatası değil, veridir | `tries = 3` + backoff | Geçici bir DB hatasında o tur kaybolur |
| **Başkasının kaynağı → 404** (`deny_as_not_found`) | ID'ler sıralı; 403 "bu ID var" bilgisini sızdırırdı | 403 | Yanlış ID ile yetkisiz erişim ayırt edilemez |
| **Kurallar DB'de de** (CHECK, koşullu unique, bileşik FK, `DEFERRABLE` sıra) | Seeder, ham SQL ve gelecekteki kod da korunur; her kural için eşlik testi var | Yalnızca form doğrulaması | Her kural iki yerde yazılır |
| **SSE + Redis pub/sub** | Veri tek yönlü; düz HTTP, mevcut oturum cookie'si ve middleware ile yetkilendirme; ek sunucu yok | Reverb/WebSocket (E2 — değerlendirildi, uygulanmadı) | Her açık sekme bir HTTP bağlantısı ve bir Redis aboneliği; pub/sub mesaj saklamaz |
| **Kanal sunucuda kurulur** (oturumdaki kullanıcıdan) | İstemci parametreyi değiştirip başkasını dinleyemez | `?user=` parametresi | — |
| **Toplulaştırma Postgres'te** (`date_bin` + `generate_series`) | 24 saat × 30 sn = 2.880 satır yerine 288 kova | Ham satırları tarayıcıda gruplamak | SQL karmaşıklığı |
| **Dashboard özeti tek `GROUP BY`** | 1 ve 8 monitörlü kullanıcıda aynı sorgu sayısı (test) | Monitör başına sorgu (N+1) | — |
| **Public sayfa için ayrı yapı** (`PublicStatusPage`) | URL, hata mesajı ve iç ID'ler yapı gereği dışarı çıkamaz | Modeli `serde(skip)` ile süzmek | Alanlar elle kopyalanır |
| **Status sayfası 30 sn cache + 60/dk rate limit** | Giriş gerektirmeyen, en kolay yük bindirilen sayfa; 90 günlük sorgu ~167 ms (777.600 satır) | Cache'siz | ≤30 sn eski veri (gizleme/silme anında yansır) |
| **SSRF: kontrol DNS'ten sonra, bağlantıda** | Rebinding ve `302 → 169.254.169.254` form kontrolünü atlar | Yalnızca formda host çözmek | Kendi çözümleyici ve istemci |
| **Önce özetle (`daily_uptime`), sonra sil; yalnızca özeti olan günler** | 90 günlük çubuklar temizlikten önce ve sonra birebir aynı | Kör tarih silmesi | 00:10'dan sonra gelen gecikmiş check özete girmez |
| **Compose ikiye bölündü** (base: port yok; override: `127.0.0.1`) | Üretimde DB/Redis host'a açılmaz; Docker'ın yayınladığı port host firewall'unu atlayabilir | Tek dosya, `"5432:5432"` | Yerelde iki dosya |
| **Tek imaj, dört komut; PID 1 `tini -g`** | Aynı binary; `schedule:run` alt süreci de SIGTERM alır (0,2 sn, exit 0 — `-g` olmadan exit 137) | Servis başına imaj, cron + `schedule:run` | — |
| **`stop_grace_period` her serviste açık** | Compose v5.1.0 varsayılanı 1 sn sonra SIGKILL; worker çalışan job'ları bitirmek için 60 sn alır | Varsayılana güvenmek | — |
| **`TRUSTED_PROXIES` = özel Docker ağları** | Traefik arkasında rate limit gerçek istemciyi sayar; dışarıdan uydurulan başlık yok sayılır | `*` | `app` doğrudan açılırsa daraltılmalı |

---

## 4. Kavram → dosya

| Kavram | Dosya(lar) | Aşama |
| --- | --- | --- |
| Uygulama yapılandırması, middleware, proxy güveni | `src/app.rs`, `src/config/proxies.rs` | 0, E6 |
| Docker ile geliştirme ortamı | `compose.yaml`, `compose.override.yaml`, `.env.example` | 0 |
| Migration, model, factory, indeks | `database/migrations/`, `src/models/monitor.rs`, `src/models/check.rs`, `src/models/incident.rs` | 1 |
| Session guard, giriş/kayıt, throttle | `src/http/handlers/session.rs`, `src/http/handlers/registration.rs`, `src/models/user.rs` | 2 |
| Validation, route-model binding, policy | `src/http/handlers/monitors.rs`, `src/models/monitor.rs` (`MonitorPolicy`) | 3 |
| Outbound HTTP, timeout, hata sınıfları | `src/services/check_runner.rs` | 4 |
| Kuyruk job'ı, yarış koruması | `src/jobs/run_check.rs` | 4 |
| Dakika altı zamanlama, örtüşme önleme | `src/console/mod.rs` | 5 |
| Durum makinesi, incident, kuyruklu bildirim | `src/jobs/run_check.rs`, `src/notifications.rs`, `src/mail.rs` | 6 |
| SSE, Redis pub/sub, kullanıcıya özel kanal | `src/events/mod.rs`, `src/http/handlers/dashboard_stream.rs`, `resources/js/hooks/useLiveMonitors.ts` | 7 |
| Zaman serisi toplulaştırma, grafik, sayfalama | `src/models/check.rs`, `resources/js/pages/monitors/Show.tsx`, `resources/js/components/ResponseChart.tsx` | 8 |
| Public rota, veri sızıntısı önleme, cache | `src/http/handlers/public_status_pages.rs`, `src/models/status_page.rs`, `resources/js/pages/status/Show.tsx` | 9 |
| Status sayfası yönetimi, pivot, sahiplik | `src/http/handlers/status_pages.rs`, `resources/js/components/StatusPageForm.tsx` | 9 |
| Tek sorguda dashboard özeti | `src/models/check.rs` (`day_summaries`), `src/http/handlers/dashboard.rs`, `resources/js/pages/Dashboard.tsx` | 10 |
| SSRF koruması | `src/services/check_targets.rs`, `src/config/monitoring.rs` | E4 |
| Rate limiting | `src/routes/web.rs` | E4 |
| Veri saklama, günlük özet | `src/jobs/prune_checks.rs`, `database/migrations/2026_12_22_093833_create_daily_uptime_table.rs` | E4 |
| Multi-stage build, orkestrasyon | `Dockerfile`, `.dockerignore`, `compose.yaml` | E6 |
| Coolify deploy | `docs/deploy-coolify.md` | E6 |

---

## 5. Test kapsamı

Tüm testler `#[laravel::test]` ile gerçek Postgres'e karşı çalışır; her test kendi veritabanı kopyasını alır (`refresh_database`). Zaman `app.travel(..)` / `travel_to(..)` ile ilerletilir, gerçek bekleme yoktur.

| Dosya | Test | Neyi doğruluyor | Fake / araç |
| --- | --- | --- | --- |
| `tests/auth.rs` | 10 | Kayıt, giriş, yanlış şifre, giriş throttle'ı, misafirin yönlendirilmesi, çıkış | — |
| `tests/models.rs` | 8 | Factory'ler, ilişkiler, cascade, DB CHECK kısıtlarının koddaki listeyle eşliği | — |
| `tests/monitors.rs` | 17 | CRUD, policy (başkası 404), geçersiz URL ve aralık (45 sn), policy birim testi | — |
| `tests/checks.rs` | 19 | 200 → up, 500 → down, bağlantı hatası, timeout (gerçek soket), `next_check_at` kuralı, yarış durumları | `client::fake`, `prevent_stray_requests` |
| `tests/scheduling.rs` | 4 | Yalnızca vadesi gelen aktif monitörler kuyruğa girer | `queue::fake`, zaman yolculuğu |
| `tests/incidents.rs` | 12 | Yalnızca geçişte bildirim, incident başlangıç/bitiş, duraklatma | `notification::fake` |
| `tests/live_updates.rs` | 7 | Akışa yalnızca sahibin check'i gelir, misafire 401, Redis kesintisinde check kaybolmaz | gerçek Redis aboneliği |
| `tests/monitor_details.rs` | 7 | Kovalar, uptime %, incident sayfalama, prop'lar | `assert_inertia` |
| `tests/status_pages.rs` | 16 | Misafir 200, URL/hata sızmaz, başkasının monitörü eklenemez, 404'ler, cache, rate limit | SQL dinleme (`db::listen`) |
| `tests/dashboard.rs` | 4 | 24 saatlik özet, detay sayfasıyla eşlik, sorgu sayısının monitör sayısından bağımsız olması | `db::listen` |
| `tests/security.rs` | 9 | Özel/ayrılmış IP tablosu, URL ön kontrolü, çözümleyici, yerel sokete hiç bağlantı gelmemesi, form, rate limit'ler | gerçek yerel soket |
| `tests/retention.rs` | 4 | Özetle-sonra-sil, tekrar çalıştırmanın güvenli olması, özetsiz günün korunması, status sayfasının değişmemesi | `app.job(..)`, `travel_to` |
| `tests/proxies.rs` | 4 | Güvenilen proxy arkasında istemci başına limit, uydurma başlıkla kaçılamaması | `with_ip` |
| `tests/api.rs`, `tests/welcome.rs` | 2 | İskeletten kalan uç noktalar | — |
| `resources/js/hooks/afterStreamDrop.test.ts` | 4 (Vitest) | Akış koptuğunda oturum kontrolü ve yeniden bağlanma kararı | — |

Testlerin gerçekten bir şey yakaladığını doğrulamak için E4'te 10, E6'da 1 bozma denemesi yapıldı; her birinde ilgili test düştü.

Son `cargo test` (2026-12-22, Final):

```
passed=123 failed=0   (15 test dosyası)
npm test: 4 passed
```

---

## 6. Bilinen sınırlar

- **Kaçırılan kontroller geri doldurulmaz.** Uzun bir kesintiden sonra `next_check_at`, `now + aralık`'a atlar. Scheduler yeniden başlarken o dakikanın kalan turu atlanır (`schedule:work` ilk turu dakika başında başlatır).
- **Pub/sub mesaj saklamaz.** Kopukluk sırasında yayınlanan güncellemeler kaybolur; yeniden bağlanınca DB'den yeniden yükleme ile telafi edilir. Her açık sekme bir HTTP bağlantısı ve bir Redis aboneliği tutar. Yeniden bağlanma aralığı sabit 5 sn (üstel geri çekilme yok).
- **Oturum yalnızca bağlanırken kontrol edilir.** Oturum sona erse bile açık bir akış kopana kadar sahibinin kendi verisini taşır; başkasının verisi sızmaz.
- **Tek bölgeden kontrol.** Sunucunun ağı düşerse tüm monitörler `down` görünür.
- **Uptime % check sayısına dayanır, zamana değil.** Hiç check yoksa "veri yok" gösterilir. Status sayfasında gün sınırı UTC'dir; dashboard ve detay sayfası kayan 24 saati gösterir (iki farklı tanım, ikisi de etiketli).
- **Gecikmiş check özete girmez.** 00:10 UTC'de özetlenmiş bir güne sonradan gelen check, o günün özet sayısına eklenmez.
- **SSRF yönlendirme politikası** gerçek bir yönlendirmeyle entegrasyon testi görmedi (dışarıda public bir host gerekir); kural `blocked_reason` testleriyle kapsanıyor.
- **Kullanıcı başına monitör üst sınırı yok;** yalnızca oluşturma hızı sınırlı (10/dk).
- **E-posta doğrulaması yok;** framework mesajları İngilizce (kurulu sürümde yerelleştirme yok).
- **Bu Mac'te `docker build`** proje yolundaki `ı` yüzünden BuildKit hatası veriyor; ASCII bir symlink üzerinden çalıştırılıyor. Coolify'da bu sorun olmaz.
- **E6 denemesinde açıklanamayan boşluk:** 10:19:30–10:22:30 arası 7 tur check yazılmadı (ID'ler kesintisiz, `failed_jobs` 0). Dokunulmamış yığında ve aynı deney tekrarlandığında tekrar etmedi; sebebi kanıtlanamadı.
- **Beta framework riski:** Laravel for Rust 0.x. API'ler sürümler arasında değişebilir; her API kurulu 0.4.0 kaynağından doğrulandı. Yükseltmede testler ilk güvence.
- **Tek scheduler kopyası** çalışmalı; worker'lar yatay ölçeklenebilir.

---

## 7. 5 dakikalık sunum akışı

**Hazırlık (sunumdan önce):** `docker compose up -d postgres redis` → `laravel dev` (adres `http://localhost:8001`). Demo kullanıcısıyla giriş yapılmış iki sekme açılır: Dashboard ve "Yerel demo" monitörünün detay sayfası. Üçüncü sekme gizli pencerede `/status/demo-sirket-durumu`. Bir terminal hazır: `python3 -m http.server 59200 --bind 127.0.0.1` (yerel demo sitesi; `.env`'de `MONITOR_ALLOW_PRIVATE_TARGETS=true`).

| Dakika | Gösterilen | Söylenen |
| --- | --- | --- |
| 0:00–0:45 | Bu belgedeki mimari diyagram | "Kullanıcı bir adres veriyor; 30 saniyede bir kontrol ediyoruz. Scheduler yalnızca kuyruğa atıyor, HTTP isteğini worker yapıyor, sonuç Postgres'e yazılıp Redis üzerinden tarayıcıya akıyor." |
| 0:45–1:45 | Dashboard; terminalde yerel siteyi kapat | "Siteyi kapatıyorum… 30 saniye içinde rozet sayfa yenilenmeden kırmızıya döndü, log'a 'erişilemiyor' maili düştü. Siteyi açınca yeşile dönecek ve kesinti süresiyle 'düzeldi' maili gelecek." |
| 1:45–2:30 | `src/console/mod.rs`, `src/jobs/run_check.rs` | "Aralıklar tick'in katı, bu yüzden hiçbir kontrol geç kalmıyor. Aynı monitör iki kez aynı anda çalışamıyor: kuyrukta tekil job, DB'de satır kilidi." |
| 2:30–3:15 | Detay sayfası (grafik, uptime, incident'lar) | "24 saatlik 2.880 satırı Postgres'te 288 kovaya indiriyoruz. Uptime tanımı açık: başarılı / toplam; veri yoksa 'veri yok', %100 değil." |
| 3:15–4:00 | Gizli penceredeki status sayfası; sayfa kaynağında URL araması | "Giriş gerektirmeyen sayfa: ad, durum, 90 günlük çubuklar. URL, hata mesajı ve ID yapı gereği yok. 30 saniye cache ve rate limit var." |
| 4:00–4:40 | Monitör formuna `http://169.254.169.254/` yaz | "Kullanıcı adresi sunucudan istek attırıyor; bu adres bulutun gizli anahtarlarını verir. Kontrolü DNS'ten sonra bağlantıda yapıyoruz; testte sokete hiç bağlantı gelmediğini kanıtlıyoruz." |
| 4:40–5:00 | `compose.yaml` | "Üretimde tek imaj dört rolde çalışıyor; tek komut migration'ı bekleyip gerisini başlatıyor. 123 test, her aşama için ayrı not." |

**Demo bozulursa (B planı):**
- Canlı akış gelmezse: sayfayı yenile (durum DB'den gelir) ve `docs/gelistirme-notlari.md`'deki Aşama 10 çıktısını göster (09:27:02 recovered, 09:27:32 down + mail).
- `laravel dev` açılmazsa: `cargo test --test incidents --test live_updates` çalıştır; geçişleri ve akışı testler gösterir.
- Ağ yoksa: dış monitörler `down` görünür. Yerel demo sitesi ağdan bağımsız çalıştığı için ana demo etkilenmez.

---

## 8. Olası sorular ve cevaplar

1. **Neden Rust?** Proje, Laravel'in alışık olunan yapısını (route, handler, policy, job, migration) Rust'ın derleme zamanı tip kontrolüyle göstermek için seçildi. Pratik getirisi: tek bir statik binary (63 MB) web sunucusu, worker ve scheduler olarak çalışıyor; tip hatalarını (ör. durum enum'ları) derleyici yakalıyor. Bedeli: beta framework ve daha uzun derleme (soğuk release build 158 sn).
2. **Neden 30 saniye ve neden serbest aralık yok?** Tick 30 sn ve her aralık bunun katı olduğu için bir monitör hiçbir zaman söz verilenden geç kontrol edilmez. 45 sn seçilebilseydi pratikte 60 sn'ye kayardı. Liste formda ve DB'de CHECK olarak var.
3. **Neden WebSocket/Reverb değil de SSE?** Veri tek yönlü (sunucu → tarayıcı). SSE düz HTTP; mevcut session cookie'si ve `Authenticate` middleware'iyle yetkilendiriliyor, ek sunucu gerektirmiyor. Reverb (E2) değerlendirildi ve kapsam dışı bırakıldı. Ölçek büyürse önce süreç başına tek abonelik, sonra Reverb düşünülür.
4. **Aynı site iki kez kontrol edilebilir mi?** Aynı tur için hayır. `RunCheck`'te `unique_for 60 sn` var; `record` transaction'ında satır kilidi alınıyor ve planlanan `next_check_at` karşılaştırılıyor. Uyuşmayan sonuç atılıyor (testlerde yarış senaryoları var).
5. **Worker çökerse ne olur?** `next_check_at` yalnızca sonuç kaydedilince ilerlediği için monitör bir sonraki tick'te yine vadesi gelmiş görünür ve tekil kilit (≤60 sn) bitince yeniden kuyruğa girer. Kaçırılan tur geri doldurulmaz. Kapatılan worker çalışan job'ları bitirir (`stop_grace_period 60s`).
6. **Status sayfası neyi gizliyor?** Monitör URL'sini, hata mesajlarını ve iç ID'leri. Sayfa ayrı bir yapıyla (`PublicStatusPage`) alan alan kuruluyor; test yanıtta URL'nin olmadığını doğruluyor. Kapalı veya bilinmeyen slug 404 döner.
7. **Ölçekleme nasıl yapılır?** Worker'lar yatay çoğaltılabilir (`--concurrency` ve kopya sayısı); kilitler aynı monitörün çift çalışmasını engelliyor. Scheduler tek kopya kalmalı. Darboğaz adayları: `database` kuyruğu (Redis'e geçiş E1'di, atlandı), sekme başına SSE bağlantısı ve büyüyen `checks` tablosu (30 günlük saklama + günlük özet).
8. **Kullanıcı başka birinin monitörünü görebilir mi?** Hayır. `MonitorPolicy` sahibi değilse 404 döndürüyor (403 değil, çünkü ID'nin varlığı da bilgi). Canlı akışta kanal sunucuda oturumdaki kullanıcıdan kuruluyor. Status sayfasına yalnızca kendi monitörler eklenebiliyor (form + DB'de bileşik FK).
9. **Kötü niyetli bir kullanıcı sunucuya iç ağa istek attırabilir mi (SSRF)?** Hayır. Yerel, özel ve ayrılmış adresler URL'de, DNS çözümlemesinden sonra ve yönlendirmede reddediliyor. Container'da `http://app:8000/up` bile `blocked:` yazıyor. Bu korumayı kapatan ayar yalnızca yerel geliştirme içindir ve compose'da yer almaz.
10. **Veri sonsuza kadar büyür mü?** Hayır. Her gece 00:10 UTC'de biten günler `daily_uptime`'a özetlenir ve 30 günden eski ham check'ler yalnızca özeti yazılmışsa silinir. 90 günlük çubuklar özetten okunur.
11. **Bildirimler neden kuyrukta?** Mail sağlayıcısı yavaşsa check job'ı ve satır kilidi beklemesin diye. Transaction içinde kuyruğa atılan bildirim commit'ten sonra gönderilir; işlem geri alınırsa mail de gitmez.
12. **Yük altında status sayfası ne kadar dayanır?** 90 günlük sorgu gerçekçi hacimde ~167 ms sürüyor. 30 sn cache ile sayfa başına dakikada en fazla 2 kez çalışıyor. IP başına 60/dk rate limit var; Traefik arkasında gerçek istemci IP'si `TRUSTED_PROXIES` ile okunuyor.
13. **Saat dilimi?** Her yerde UTC ve `laravel::now()` kullanılıyor (testlerde zaman yolculuğu için). Status sayfasındaki gün sınırı UTC ve sayfada öyle yazıyor. Kullanıcıya saat dilimi seçtirmek bilinen bir sınır.
