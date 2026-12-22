# AGENTS.md — Uptime Monitor (Laravel Rust)

Bu proje, kullanıcıların web sitelerini (monitor) belirli aralıklarla kontrol eden, sonuçları Postgres'e yazan, durumu canlı bir dashboard'da gösteren, site düştüğünde/düzeldiğinde bildirim gönderen ve herkese açık bir status sayfası sunan bir uptime izleme uygulamasıdır. Framework: **Laravel for Rust (beta, 0.x)**. Proje bir sunumda anlatılacak; her aşama bir kavramı göstermek için var.

Bu dosyayı her oturumun başında baştan sona oku. Kurallar aşama planından önce gelir.

---

## 1. Çalışma kuralları

### 1.1 Aşama kapısı
- Her seferinde **tek aşama** yap. Aşamanın "Bitti kontrolü" maddelerinin hepsi yeşil olduğunda **dur** ve kullanıcının "devam" demesini bekle.
- Bir sonraki aşamanın işine başlama, "hazır gelmişken" kod ekleme. Bir sonraki aşamada lazım olacak bir şey fark edersen notlara "Sonraki aşama için not" olarak yaz.
- Kullanıcı "devam" dediğinde önce `docs/gelistirme-notlari.md`'nin son bölümünü oku, nerede kaldığını oradan doğrula. Docker servisleri kapalıysa `docker compose up -d postgres redis` ile kaldır.

### 1.2 Her aşamanın anlatım sırası
Sohbette ve notlarda bu dört bölümü bu sırayla yaz:
1. **Ne yapacağım / hangi kavram** — 2-4 cümle. Kavramın adını açıkça koy (örn. "Policy ile yetkilendirme").
2. **Kod** — yaz, sonra çalıştır (bkz. 1.3).
3. **Önemli satırlar ve "neden böyle"** — kritik satırları dosya:satır ile göster; her karar için **alternatif neydi, neden seçmedik** yaz.
4. **Sunumda nasıl anlatırım** — 1-2 cümle, dinleyiciye söylenecek dille.

Ardından **Bitti kontrolü** çıktısını (komutlar ve sonuçları) göster.

### 1.3 Kodla ilgili her işi sen yaparsın
- Komutları, migration'ları, testleri, `curl` kontrollerini, `docker compose` komutlarını **kendin çalıştır** ve çıktının ilgili kısmını kullanıcıya göster. Kullanıcıya "şunu çalıştır", "şu dosyayı düzenle" deme.
- Her aşamanın sonunda şu üçlü yeşil olmalı:
  ```
  cargo fmt --all -- --check
  cargo clippy --all-targets -- -D warnings
  cargo test
  ```
- Hata çıkarsa önce kendin çöz. Çözdükten sonra kısa yaz: **belirti → kök sebep → düzeltme**. Aynı hatayı üç denemede çözemezsen dur, ne denediğini ve ne öğrendiğini anlatıp kullanıcıya seçenek sun.
- Uzun süre çalışan süreçleri (`laravel dev`, `laravel queue:work`, `laravel schedule:work`, `laravel reverb:start`) arka planda başlat, işin bitince **yalnızca kendi başlattığın** süreçleri PID ile durdur. Docker servislerini `docker compose stop` ile durdurabilirsin (veri kalır).

### 1.4 İzin gereken durumlar (yalnızca bunlar)
Aşağıdakilerden önce dur, ne yapacağını ve neden gerektiğini tek cümleyle söyle, onay bekle:
- **Bilgisayara sistem geneli bir şey kurmak:** Homebrew paketi, Docker Desktop, `rustup` güncellemesi, Laravel installer, global npm paketi. Postgres ve Redis bilgisayara **kurulmaz**; Docker'da çalışır.
  Docker imajlarını **ilk kez** çekmeden önce imaj listesini (ad:sürüm) bir kez söyleyip onay al; sonrasında aynı imajlar ve projenin kendi `docker compose build`'i serbest.
  Projenin kendi bağımlılıkları (`Cargo.toml`, `package.json` içine eklenen crate/paket) bu kapsamda değildir; onları serbestçe ekle ve neden eklediğini açıkla.
- **Dosya ya da veri silmek:** dosya silme; `migrate:fresh`/rollback gibi geliştirme veritabanını sıfırlayan komutlar; tablo/satır silen elle yazılmış sorgular; **`docker compose down -v`**, `docker volume rm` gibi volume silen komutlar. Test veritabanı kopyaları (`refresh_database`) bu kapsamda değildir. Derleme çıktısı (`target/`) da bu kapsamdadır; rustc ICE ("unstable fingerprints") gibi durumlarda önce silmeden `CARGO_INCREMENTAL=0` ile dene, `cargo clean` yalnızca izinle.
- **git commit / push.** Aşama sonunda önerilen commit mesajını yaz ve sor.

Tarayıcıda görülmesi gereken bir şey varsa (sayfanın görünümü, canlı güncellenme) kullanıcıya **hangi adresi açacağını** ve **ne görmesi gerektiğini** yaz (örn. "`http://localhost:8000/dashboard` aç; bir monitörün rozeti 30 sn içinde kırmızıya dönmeli").

### 1.5 API uydurma yok — önce doğrula
Laravel for Rust beta; API'ler sürümler arasında değişebilir ve senin eğitim verinde muhtemelen yok. Bir framework API'sini (makro, trait, fonksiyon, CLI komutu, env anahtarı) kullanmadan önce şu sırayla doğrula:
1. Kurulu crate'in kaynak kodu: `~/.cargo/registry/src/*/laravel-rust-*/` (sürüm `Cargo.lock`'takiyle aynı olmalı). Bu, gerçeğin kaynağıdır.
2. Doküman: `https://laravel.com/rust/docs/<sayfa>` (ayrıca `https://laravel.com/llms.txt`).
3. CLI: `laravel list` / `laravel <komut> --help`; derlenmiş binary için `./<app> --help`.

Notlarda her yeni API için kaynağı tek satırla belirt (örn. "`#[schedule::tasks]` — docs/scheduling + crate `src/schedule/...`"). Doküman ile kaynak kod çelişirse kaynak kodu esas al ve çelişkiyi notlara yaz.
Bölüm 4'teki "Doğrulanmış API notları" plan yazılırken dokümandan alındı; başlangıç ipucudur, kullanmadan önce yine kurulu sürümde kontrol et.

### 1.6 Notlar sohbette kaybolmasın
Her aşamanın 1.2'deki dört bölümünü ve Bitti kontrolü özetini `docs/gelistirme-notlari.md` dosyasına **aşama bitmeden** ekle. Şablon:

```markdown
## Aşama N — <başlık>
**Kavram:** ...
**Ne yaptım:** ...
**Önemli dosyalar:** `src/...` (satır aralıkları)
**Neden böyle / alternatifler:**
- Karar: ... — Alternatif: ... — Neden seçmedik: ...
**Kullanılan API'ler ve doğrulama kaynağı:** ...
**Karşılaşılan hatalar:** belirti → kök sebep → düzeltme
**Testler:** eklenen test adları, `cargo test` özeti
**Sunumda:** 1-2 cümle
**Sonraki aşama için not:** ...
```

---

## 2. Teknik çerçeve

- **Stack:** Laravel for Rust (Axum + Tokio üzerinde), PostgreSQL (veri), Redis (pub/sub, cache, sonra kuyruk), Inertia + React (frontend), Vite.
- **Çalışma ortamı:**
  - *Geliştirme:* Postgres ve Redis Docker'da (`docker compose up -d postgres redis`), uygulama Mac'te `laravel dev` ile. `.env`'de `DATABASE_URL=postgres://...@127.0.0.1:5432/...`, `REDIS_URL=redis://127.0.0.1:6379`.
  - *Tam yığın (E6):* her şey `docker compose up --build` ile container'larda.
- **Compose dosya kuralı:** `compose.yaml` üretim/Coolify için temel dosyadır: **host port yok**, named volume'lar, healthcheck'ler, gizli değerler `${VAR}` ile ortam değişkeninden. `compose.override.yaml` yalnızca yerel geliştirme içindir ve port'ları **sadece `127.0.0.1`'e** açar. Docker Compose override dosyasını yerelde otomatik birleştirir; bunu kendin `docker compose config` ile doğrula.
- **Gizli değerler:** `.env` git'e girmez; `.env.example` her yeni anahtarla güncellenir (değer olmadan).
- **Rust:** 1.99+ gerekir. Cargo feature'ları: `database-postgres`, `redis`; eklentilerde `reverb`.
- **Uygulama kütüphanesinin adı** her zaman `app`; import'lar `app::` ile başlar.
- **Zaman:** her yerde `laravel::now()` kullan (testlerde zaman yolculuğu için). Scheduler saatleri UTC'dir.

### 2.1 Zamanlama kuralı (tek doğru kaynak)
**Karar:** Scheduler tick'i **30 saniye** (`every_thirty_seconds()`); monitör aralığı yalnızca tick'in katları olabilir: **30, 60, 120, 300, 600 sn** (formda seçim listesi, sunucuda da doğrulanır).

**Gerekçe:**
- Kural "en kısa aralık = tick" ve "her aralık tick'in katı" olduğunda bir monitör hiçbir zaman söz verilenden geç kontrol edilmez; 45 sn gibi bir değer 60 sn'ye kayardı, bu yüzden serbest sayı yerine liste.
- 30 sn uptime ürünlerinde yaygın bir seçenek ve sunumda "dakika altı zamanlama" kavramını gösteriyor. Laravel Rust dakika altı görevleri destekliyor.
- Tick'te çalışan iş hafif: yalnızca "vadesi gelenleri bul ve kuyruğa at". HTTP isteği scheduler'da değil worker'da çalışır; böylece dokümandaki "önceki tur sürüyorsa dakika altı görev bir tick atlar" sınırına takılmayız.

**Değerlendirilen alternatif:** alt sınırı 60 sn yapıp scheduler'ı dakikada bir çalıştırmak. Daha basit (cron ile birebir uyumlu, `schedule:interrupt` derdi yok) ama ürün değeri ve gösterilen kavram daha az. Seçilmedi.

**Uygulama kuralları:**
- `DispatchDueChecks`: `is_active AND next_check_at <= now()` olanları seçer.
- `next_check_at`, tamamlanma anına değil **planlanan zamana** eklenerek ilerler (`önceki next_check_at + interval`); böylece 30.2 sn süren bir tur aralığı 60 sn'ye kaydırmaz. Uzun kesintiden sonra (planlanan zaman çok gerideyse) `now() + interval`'e atla — kaçırılan kontroller geri doldurulmaz.
- `RunCheck` `unique_for` ile aynı monitörün aynı anda iki kez kuyruğa girmesi engellenir.
- Dakika altı görevler ve `without_overlapping` paylaşılan bir cache store ister (`database` veya `redis`; `memory` olmaz).

### Sözlük (kodda ve notlarda aynı kelimeleri kullan)
- *Monitor*: izlenen URL ve ayarları (aralık, timeout, beklenen status).
- *Check*: bir monitörün tek bir kontrolü ve sonucu (status kodu, süre ms, ok/hata).
- *Incident*: monitörün `up → down` geçişiyle açılıp `down → up` ile kapanan kesinti kaydı.
- *Durum*: `up` / `down` / `pending` (henüz kontrol edilmedi).
- *Status sayfası*: bir kullanıcının seçtiği monitörleri giriş gerektirmeden gösteren `/status/{slug}` sayfası.

### Uçtan uca akış (hedef)
```
Scheduler (30 sn tick) → DispatchDueChecks → vadesi gelen her monitör için RunCheck job'ı kuyruğa
→ worker: HTTP isteği (timeout + süre ölçümü) → check satırı Postgres'e
→ durum değiştiyse Incident + Notification (kuyrukta)
→ Redis pub/sub'a "check tamamlandı" mesajı → SSE (event stream) → dashboard anında güncellenir
```

---

## 3. Aşama planı

Önce MVP (Aşama 0–10), sonra eklentilerden **yalnızca E4 ve E6** (bu sırayla), en sonda Final aşaması. **E1, E2, E3 ve E5 atlandı** (kullanıcı kararı, 2026-12-22): başlıkları başvuru için duruyor ama uygulanmaz; onlara bağlı maddeler (Redis kuyruğu, Reverb, eşik/Slack, `failed` hook'u) kodda yoktur. Sıra değişmez; kullanıcı açıkça isterse değişir.

### MVP

#### Aşama 0 — Ortam, Docker altyapısı ve iskelet
**Kavram:** Proje yapısı, `configure` fonksiyonu, geliştirme ortamının Docker ile kurulması.
- Kontrol et ve sonuçları tablo olarak göster: `rustc --version` (≥1.99), `laravel --version`, `docker --version`, `docker compose version`, Docker daemon çalışıyor mu, `node -v`. Eksik olanlar için izin iste (1.4).
- Proje yoksa: `laravel new <ad> --rust` ile oluştur, Postgres sürücüsünü seç.
- `compose.yaml`: `postgres` ve `redis` servisleri — sabit sürümlü imajlar, named volume'lar (`pgdata`, `redisdata`), healthcheck'ler (`pg_isready`, `redis-cli ping`), `POSTGRES_PASSWORD` gibi değerler `${...}` ile; **host port yok**.
- `compose.override.yaml`: `127.0.0.1:5432:5432` ve `127.0.0.1:6379:6379`. Neden yalnızca loopback'e açtığını açıkla (Docker'ın port yayınlaması host firewall'unu atlayabilir; `0.0.0.0` aynı ağdaki herkese açar).
- `.env` / `.env.example`: `DATABASE_URL`, `REDIS_URL`, compose değişkenleri. Test DB için container'daki kullanıcının veritabanı oluşturma yetkisi olduğunu doğrula (`refresh_database` kopya DB'ler açar).
- Dizin yapısını kısaca açıkla (`src/app.rs`, `src/routes/`, `src/http/handlers/`, `src/console/mod.rs`, `tests/`). `docs/gelistirme-notlari.md`'yi oluştur.
**Bitti kontrolü:** `docker compose config` birleşik çıktısında port'ların `127.0.0.1`'e bağlı olduğu gösterildi; `docker compose ps` iki servisi `healthy` gösteriyor; iskelet testleri ve fmt/clippy yeşil; `laravel dev` ile uygulama açılıyor ve `curl -i http://localhost:8000/up` 200 dönüyor.

#### Aşama 1 — Veri modeli: migration, model, factory
**Kavram:** Migration'lar, modeller, factory'ler, indeks tasarımı.
- Tablolar: `monitors` (user_id, name, url, method, interval_seconds, timeout_ms, expected_status, is_active, status, last_checked_at, next_check_at), `checks` (monitor_id, status_code nullable, response_ms nullable, ok, error nullable, checked_at), `incidents` (monitor_id, started_at, resolved_at nullable, cause).
- İndeksler: `checks(monitor_id, checked_at)`, `monitors(is_active, next_check_at)`. Nedenini açıkla (detay sayfası/grafik sorgusu ve "vadesi gelenler" sorgusu).
- Modeller, ilişkiler (User → Monitor → Check/Incident), factory'ler.
**Bitti kontrolü:** `laravel migrate` başarılı ve tablolar container'daki `psql` ile (`docker compose exec postgres psql ... -c '\d monitors'`) gösterildi; factory ile kayıt oluşturan en az bir test yeşil.

#### Aşama 2 — Kimlik doğrulama
**Kavram:** Session guard, `Authenticate` / `RedirectIfAuthenticated` middleware, `Authenticated<User>` extractor, bcrypt.
- Laravel Rust login/register/logout rotalarını üretmez; handler'ları sen yaz (validation'lı form, `auth.attempt(...)` + throttle, `create!` ile kayıt, `auth.logout()`).
- Inertia sayfaları: Login, Register, boş Dashboard.
**Bitti kontrolü:** testler: kayıt → giriş → `assert_authenticated_as`; misafir `/dashboard`'a yönlendiriliyor; yanlış şifre reddediliyor; throttle çalışıyor. `curl` ile misafir isteğinin yönlendirildiği gösterildi.

#### Aşama 3 — Monitor CRUD ve Policy
**Kavram:** Validation, route-model binding, Policy ile yetkilendirme.
- `MonitorPolicy` (`view`, `update`, `delete`): sahibi değilse reddet. Başkasının monitörü için `403` mü `404` mü (`Access::deny_as_not_found()`) — kararı ver ve gerekçesini yaz (kaynağın varlığını sızdırmamak).
- URL doğrulaması: yalnızca `http`/`https`. `interval_seconds` yalnızca 2.1'deki listeden.
**Bitti kontrolü:** testler: sahibi CRUD yapabiliyor; başka kullanıcı göremiyor/düzenleyemiyor/silemiyor; geçersiz URL ve listede olmayan aralık (örn. 45) `assert_invalid`; policy metodu doğrudan birim testinde çağrıldı.

#### Aşama 4 — Tek bir kontrolün çalışması (HTTP client + Job)
**Kavram:** Outbound HTTP client, timeout, hata sınıflandırma, kuyruk job'ı, retry/backoff.
- `src/services/check_runner.rs`: `laravel::http::client` ile istek, monitörün `timeout_ms`'i, süreyi kendin ölç (`std::time::Instant`; client'ın ayrı bir süre API'si yok). Sonuç sınıfları: başarılı, beklenmeyen status, timeout, bağlantı hatası. 404/500 de `Ok(response)` döner — "down" kararını status'a bakarak ver.
- `RunCheck` job'ı: check satırını yazar, `last_checked_at`/`next_check_at` (2.1 kuralıyla)/`status`'u günceller. `tries`/`backoff`/`timeout` değerlerini seç ve gerekçelendir (retry kontrol sonucunu çarpıtır mı? job timeout'u 30 sn tick'ten kısa mı?).
**Bitti kontrolü:** `client::fake()` ile testler: 200 → up, 500 → down, `client::failed_connection()` → down + hata mesajı, timeout senaryosu; `prevent_stray_requests()` açık; `next_check_at` ilerleme kuralı (normal tur ve uzun kesinti sonrası) test edildi. Job `dispatch_sync` ile çalıştırılıp DB satırı doğrulandı.

#### Aşama 5 — Scheduler → Queue
**Kavram:** Dakika altı zamanlanmış görev, kuyruk, worker, örtüşme önleme, tekil job.
- `src/console/mod.rs` içindeki `#[schedule::tasks]` fonksiyonunda `DispatchDueChecks` **30 saniyede bir** (2.1) çalışsın; vadesi gelen aktif monitörler için `RunCheck` dispatch etsin.
- `without_overlapping()` ve dakika altı görevler için paylaşılan cache store kullan (`schedule.use_cache("database")` ya da Redis); `memory`'nin neden olmadığını notlara yaz. `RunCheck` için `unique_for`.
- Kuyruk sürücüsü bu aşamada `database` (varsayılan, `jobs` tablosu). Redis'e geçiş E1'deydi; E1 atlandığı için kuyruk `database`'de kalır.
**Bitti kontrolü:** `laravel schedule:list` çıktısında 30 sn sıklık gösterildi; `laravel schedule:work` + `laravel queue:work` arka planda ~2 dakika çalıştırıldı, 30 sn aralıklı bir monitör için `checks` tablosuna ~30 sn arayla satır düştüğü zaman damgalarıyla gösterildi, süreçler durduruldu. Testler: `queue::fake` + zaman yolculuğu (`app.travel(...)`) ile yalnızca vadesi gelenlerin dispatch edildiği doğrulandı.

#### Aşama 6 — Durum geçişi, Incident ve bildirim
**Kavram:** Durum makinesi (up/down geçişi), kuyruklu Notification.
- Yalnızca **geçişte** bildirim: `up → down` incident açar + `MonitorDown`; `down → up` incident kapatır + `MonitorRecovered`. Aynı durumun tekrarında bildirim yok.
- Kanal: mail (yerelde `MAIL_MAILER=log`). `notification::to(&user).queue(...)`. Veritabanı transaction'ı içinde gönderimin commit sonrası yapıldığını not et.
**Bitti kontrolü:** `notification::fake()` testleri: ilk düşüşte 1 bildirim, ardışık düşüşlerde ek bildirim yok, düzelmede recovery bildirimi; incident başlangıç/bitiş zamanları doğru. Log'da mail çıktısı gösterildi.

#### Aşama 7 — Canlı dashboard (Redis pub/sub + Event Stream)
**Kavram:** Server-Sent Events, Redis pub/sub, kullanıcıya özel akış.
- `redis` feature'ını aç. `RunCheck` sonunda `monitors.user.{user_id}` kanalına check özetini publish et.
- `GET /dashboard/stream`: `Authenticated<User>` alır, **yalnızca kendi kanalına** subscribe olur, `EventStream::new(...)` ile SSE döner. Neden SSE (tek yönlü, ekstra sunucu yok) vs. Reverb/WebSocket (E2'de karşılaştırılacak) yaz.
- Frontend: `useEventStream` (`@laravel/stream-react`) ile rozet, son süre ve son kontrol zamanı anında güncellenir.
- Bilinen sınır: pub/sub, yeniden bağlanma sırasında yayınlanan mesajları kaybeder; sayfa açılışında güncel durum DB'den gelir, akış yalnızca değişiklikleri taşır.
**Bitti kontrolü:** `curl -N` (oturum cookie'siyle) akışa bağlanıp bir check tetiklendiğinde event'in geldiği çıktı gösterildi; misafir isteği reddediliyor; kullanıcıya açacağı adres ve göreceği değişim yazıldı.

#### Aşama 8 — Monitor detay sayfası
**Kavram:** Zaman serisi toplulaştırma (SQL), sorgu performansı, grafik.
- `/monitors/{monitor}`: `MonitorPolicy::view` ile korunur.
- **Yanıt süresi grafiği (son 24 saat):** ham satırları değil, Postgres'te zaman kovalarına (örn. 5 dk, `date_trunc`/`date_bin`) göre ortalama ve en yüksek süre — en fazla ~288 nokta. Neden sunucuda toplulaştırdığını yaz (30 sn aralıkta 24 saat = 2880 satır). Başarısız kovaları grafikte ayırt et. Grafik kütüphanesini seç (proje bağımlılığı) ve gerekçelendir.
- **Uptime %:** son 24 saat ve son 7 gün; tanımı yaz (başarılı check / toplam check) ve sınırını not et (hiç check yoksa "veri yok").
- **Incident listesi:** en yeniden eskiye, süre (`resolved_at - started_at`, açıksa "devam ediyor"), sayfalı.
- Detay sayfası da Aşama 7'deki akışa abone olup son değerleri canlı güncellesin.
**Bitti kontrolü:** testler: toplulaştırma sorgusu bilinen veriyle (factory + zaman yolculuğu) doğru kovaları ve uptime %'yi veriyor; başka kullanıcı sayfayı göremiyor; `assert_inertia` ile prop'lar doğrulandı; sorgu planı (`EXPLAIN`) indeksin kullanıldığını gösteriyor; kullanıcıya açacağı adres yazıldı.

#### Aşama 9 — Herkese açık status sayfası
**Kavram:** Kimlik doğrulama gerektirmeyen public rota, veri sızıntısını önleme, cache.
- Tablolar: `status_pages` (user_id, slug unique, title, is_public), `status_page_monitor` (pivot, sıra). Yönetim ekranı giriş gerektirir ve `StatusPagePolicy` ile korunur; kullanıcı yalnızca **kendi** monitörlerini ekleyebilir (sunucuda doğrula).
- `GET /status/{slug}`: misafir erişimi. Gösterilen: başlık, her monitörün adı, güncel durumu, son 90 gün için günlük uptime çubukları (veya 24 saat), açık incident var mı. **Gösterilmeyen:** URL, hata mesajı, iç ID'ler — neden (public sayfa iç altyapıyı sızdırmamalı).
- Slug: kullanıcının seçtiği veya üretilen, benzersiz; bulunamayan veya `is_public = false` sayfa 404.
- Sayfa verisi kısa süreli cache'lenir (örn. 30 sn, tick ile aynı); ve rota için rate limit. Gerekçe: giriş gerektirmeyen sayfa en kolay yük bindirilen sayfa. Canlı akış yok — cache ile tutarlı.
**Bitti kontrolü:** testler: misafir `/status/{slug}` 200; yanıtta monitör URL'si yok (`assert_dont_see` ya da prop kontrolü); başkasının monitörü status sayfasına eklenemiyor; kapalı/bilinmeyen slug 404; cache'in ikinci istekte DB'ye gitmediği (veya TTL davranışı) doğrulandı. `curl` ile public sayfa gösterildi; kullanıcıya açacağı adres yazıldı.

#### Aşama 10 — MVP kapanışı
**Kavram:** Uçtan uca doğrulama.
- Dashboard'a monitör başına son 24 saat uptime % ve ortalama yanıt süresi (tek sorguda, N+1 olmadan; Aşama 8'deki sorgu mantığını yeniden kullan).
- Uçtan uca deneme: biri çalışan, biri olmayan iki monitör (örn. kapalı bir yerel port) ile tüm zincir: check → incident → bildirim log'u → dashboard → detay → status sayfası; sonuçlar gösterildi.
- README'ye MVP bölümü: gereksinimler (Rust, Docker), `docker compose up -d postgres redis`, `laravel dev`, test.
**Bitti kontrolü:** tüm test/clippy/fmt yeşil; uçtan uca senaryo çıktısı notlarda; README güncel.

### Eklentiler

#### E1 — Kuyruğu Redis'e taşımak (atlandı)
**Kavram:** Sürücü soyutlaması — kod değişmeden altyapı değişimi; worker eşzamanlılığı.
- `QUEUE_CONNECTION=redis`, `queue:work --concurrency=N`. 50 monitörle database vs. redis kuyruğunu kabaca ölç ve tabloyla göster.
**Bitti kontrolü:** iki sürücüde de uçtan uca senaryo çalıştı; ölçüm tablosu notlarda.

#### E2 — Broadcasting (Reverb) ve Inertia live props (atlandı)
**Kavram:** WebSocket broadcasting, private channel yetkilendirmesi, live props.
- `reverb` feature'ı, `#[derive(Event)] #[event(broadcast(private = "monitors.{monitor_id}"))]` ile `CheckCompleted`; `src/routes/channels.rs`'te kanal yetkisi — Aşama 3'teki sahiplik kuralını yeniden kullan.
- Dashboard'da `.live(inertia::on(&...))` ile bir prop'u canlı yap. SSE (Aşama 7) ile karşılaştırma tablosu: altyapı, yön, ölçek, yetkilendirme, karmaşıklık. Hangisini varsayılan bırakacağına karar ver ve gerekçelendir.
**Bitti kontrolü:** `broadcast::fake()` testleri; yetkisiz kullanıcının kanala abone olamadığı test; tarayıcıda görülecek adres yazıldı.

#### E3 — Gürültü azaltma ve ek kanal (atlandı)
**Kavram:** Flapping önleme, kanal seçimi.
- Monitör başına "N ardışık başarısızlıktan sonra down say" eşiği. Kullanıcı tercihine göre Slack kanalı (`channels(...)` ile seçim).
**Bitti kontrolü:** eşik ve kanal seçimi için `notification::fake()` testleri.

#### E4 — Güvenlik ve dayanıklılık
**Kavram:** SSRF koruması, rate limiting, veri saklama politikası.
- Kullanıcı URL'si sunucudan istek attırır → özel/loopback/link-local IP'lere (DNS çözümlemesinden sonra) izin verme; geliştirmede env ile açılabilir olsun.
- Monitör oluşturma ve stream endpoint'i için rate limit (status sayfası Aşama 9'da zaten var).
- Günlük zamanlanmış görev: 30 günden eski `checks` satırlarını temizle; status sayfasının 90 günlük çubukları için temizlemeden önce günlük özet tablosuna (`daily_uptime`) yaz. (Bu, kodun yaptığı bir silmedir; geliştirme DB'sinde elle çalıştırmadan önce izin al.)
**Bitti kontrolü:** `127.0.0.1` / `169.254.169.254` hedefleri reddediliyor (test); rate limit testi; temizleme + özet görevi zaman yolculuğu ile test edildi.

#### E5 — Gözlemlenebilirlik (atlandı)
**Kavram:** Yapılandırılmış log, başarısız job'lar.
- `failed` hook'u, `failed_jobs` incelemesi, kontrol süreleri için log alanları.
**Bitti kontrolü:** başarısız job senaryosu testte ve log'da gösterildi.

#### E6 — Tek komutla tam yığın: Docker (Coolify uyumlu)
**Kavram:** Multi-stage build, container orkestrasyonu, healthcheck'e bağlı başlatma sırası, 12-factor yapılandırma.
- **`Dockerfile` (multi-stage):**
  1. *assets*: Node imajı, `npm ci` + `npm run build` → `public/build/`.
  2. *builder*: Rust imajı (≥1.99), `cargo build --release`; bağımlılık katmanını cache'le (`--mount=type=cache` veya önce yalnızca manifest kopyalama) ve süre farkını göster.
  3. *runtime*: slim imaj; yalnızca binary + çalışma zamanı dosyaları (`public/`, `resources/views/`, `storage/` — 4. bölümdeki deployment notu), `ca-certificates` (dış HTTPS kontrolleri için şart), healthcheck aracı (`curl` veya `wget`), **root olmayan kullanıcı**, `SERVER_HOST=0.0.0.0`, `SERVER_PORT=8000`.
  - `.dockerignore` (`target/`, `node_modules/`, `.env`, `.git`).
- **`compose.yaml`** — aynı imajı kullanan servisler:
  - `migrate`: `migrate --force`, tek seferlik (`restart: "no"`); `postgres` healthy olunca çalışır.
  - `app`: sunucu; `migrate` `service_completed_successfully` ve `redis` healthy olunca başlar; healthcheck `/up`; `expose: 8000`, **host port yok**.
  - `worker`: `queue:work`.
  - `scheduler`: dakika altı görevler için uzun yaşayan bir süreç gerekir. Doküman üretimde cron + `schedule:run` gösteriyor; `schedule:work`'ün container'da uygun olup olmadığını crate kaynağından kontrol et. Uygun değilse her dakika başında `schedule:run` çalıştıran bir döngü/entrypoint kullan. Kararı ve deploy sırasında `schedule:interrupt` gerekip gerekmediğini (container SIGTERM ile yeniden başlıyor) gerekçelendir.
  - `postgres`, `redis`: Aşama 0'dakiler (named volume + healthcheck).
  - E2 yapıldıysa `reverb` servisi de eklenir.
  - Tüm gizli değerler ortam değişkeninden: `APP_KEY`, `POSTGRES_PASSWORD`, mail/Slack anahtarları — `${VAR:?}` ile zorunlu yap. Container içindeki `DATABASE_URL`/`REDIS_URL` servis adlarını kullanır (`postgres`, `redis`), Mac'teki `.env`'deki `127.0.0.1` değil. `APP_ENV=production`, `APP_DEBUG=false`.
- **`compose.override.yaml`**: yerelde `app`'i `127.0.0.1:8080:8000`'e aç (Mac'teki `laravel dev`'in 8000'iyle çakışmasın).
- **Coolify notları** (`docs/` altına kısa bir deploy rehberi): override dosyası kullanılmaz, port/domain Coolify'dan atanır, hangi ortam değişkenlerinin girilmesi gerektiği listesi, `APP_KEY` üretimi (`key:generate --show`).
**Bitti kontrolü:** `docker compose up --build -d` tek komutla tüm servisleri kaldırdı; `docker compose ps` `postgres`/`redis`/`app` için `healthy`, `migrate` için `exited (0)` gösteriyor; `curl -i http://127.0.0.1:8080/up` 200; container'lardaki worker + scheduler ile bir monitörün check'leri DB'ye düştü (zaman damgalarıyla); `docker compose -f compose.yaml config` çıktısında **hiç host port olmadığı** ve gizli değerlerin dosyada yazılı olmadığı gösterildi; runtime imaj boyutu ve kullanıcının root olmadığı (`docker compose exec app id`) gösterildi.

### Final aşaması — Teknik özet ve README
`docs/teknik-ozet.md` dosyasını, yalnızca kodda ve `docs/gelistirme-notlari.md`'de gerçekten olanlara dayanarak yaz. İçerik:
1. **Mimari diyagram** (mermaid): bileşenler — web/Inertia (dashboard, detay, status sayfası), handler'lar, scheduler, queue + worker, Postgres, Redis, event stream (SSE), bildirim; E6 yapıldıysa container sınırları.
2. **Bir kontrolün uçtan uca yolculuğu** (mermaid sequence diagram + adım adım metin): scheduler → queue → HTTP isteği → Postgres/Redis → canlı dashboard → bildirim; her adımda ilgili dosya.
3. **Teknik kararlar:** her biri için karar, neden, değerlendirilen alternatifler, bedeli (30 sn tick kararı, SSE seçimi ve değerlendirilip uygulanmayan Reverb, 403 vs. 404, sunucuda toplulaştırma, public sayfada cache, Docker/compose ayrımı dahil).
4. **Kavram → Dosya tablosu:** kavram | dosya(lar) | aşama.
5. **Test kapsamı:** test dosyaları, neyi doğruladıkları, kullanılan fake'ler; son `cargo test` özet çıktısı.
6. **Bilinen sınırlar:** (ör. kaçırılan kontroller geri doldurulmaz, pub/sub mesaj kaybı, tek bölgeden kontrol, uptime % tanımının sınırı, beta framework riski).
7. **5 dakikalık sunum akışı:** dakika dakika — ne gösterilir, hangi ekran/dosya açılır, hangi cümle söylenir; canlı demo adımları ve demo bozulursa B planı.
8. **Olası sorular ve cevaplar:** en az 10 soru (ör. "Neden Rust?", "Neden 30 sn ve neden serbest aralık yok?", "Neden WebSocket/Reverb değil de SSE?", "Aynı site iki kez kontrol edilebilir mi?", "Worker çökerse ne olur?", "Status sayfası neyi gizliyor?", "Ölçekleme nasıl yapılır?").

Ardından **README.md**'yi güncelle: proje özeti, özellikler, ekranlar, mimari özeti (teknik özete link), kurulum (gereksinimler + komutlar), iki çalıştırma yolu (geliştirme: Docker'da Postgres/Redis + `laravel dev`; tam yığın: `docker compose up --build`), test komutları, ekran/adres listesi.
**Bitti kontrolü:** mermaid blokları sözdizimi açısından geçerli; tablodaki her dosya yolu gerçekten var (kontrol et ve göster); test/clippy/fmt son kez yeşil; önerilen son commit mesajı yazıldı ve izin istendi.

---

## 4. Doğrulanmış API notları (plan aşamasında dokümandan, 2026-12-21)
Kullanmadan önce kurulu crate sürümünde tekrar doğrula (1.5).

- **Scheduling** (`/rust/docs/scheduling`): `src/console/mod.rs` içinde `#[schedule::tasks] fn schedule(schedule: &mut Schedule)`; `schedule.job(X).every_thirty_seconds()` (dakika altı destekli); `.without_overlapping()` cache lock ister (`memory` olmaz, `schedule.use_cache("database")`); callback'lerde `name(...)` gerekir; uzun iş için `job` kullan. Önceki tur sürüyorsa dakika altı görev bir tick atlar. Komutlar: `laravel schedule:work` (yerel), `schedule:list`; üretimde cron + `schedule:run`; `schedule:interrupt` paylaşılan cache ister. Kaçırılan dakikalar geri doldurulmaz.
- **Queues** (`/rust/docs/queues`): `#[derive(Queueable)]` struct + `#[job(...)] impl` içinde `async fn handle(self) -> laravel::Result<()>`; `#[job(tries = 3, backoff = [...], timeout = ...)]`, `unique_for`, `fn unique_id(&self)`; `.dispatch().await?`, `.dispatch_sync()`; sürücüler `database` (varsayılan), `redis`, `sync` (testlerde varsayılan); `laravel queue:work --concurrency=N`.
- **HTTP client** (`/rust/docs/http-client`): `laravel::http::client::get(url).timeout(3.seconds()).await?`; 4xx/5xx `Ok` döner; timeout → `Error::Connection` + `is_timeout()`; test: `client::fake().with(...).prevent_stray_requests()`, `client::failed_connection()`, `client::sequence()`.
- **Event streams** (`/rust/docs/responses#event-streams`): `laravel::http::sse::{EventStream, Event}`; `EventStream::channel(async move |sender| ...)` veya `EventStream::new(stream)`; 15 sn keep-alive; client `useEventStream` (`@laravel/stream-react`).
- **Redis** (`/rust/docs/redis`): feature `redis`; `REDIS_URL`; `redis::default_connection()?.publish(ch, payload)`, `.subscribe(ch)` → stream, `message.json::<T>()`; yeniden bağlanırken mesaj kaybolabilir.
- **Cache** (`/rust/docs/cache`): store'lar `memory`/`database`/`redis`; `cache::remember(key, ttl, async || ...)`; `CACHE_STORE`.
- **Broadcasting** (`/rust/docs/broadcasting`): sürücüler `reverb`/`log`/`discard`; `#[derive(Event)] #[event(broadcast(private = "..."))]`; kanallar `src/routes/channels.rs`; yayının tarayıcıya ulaşması için worker çalışmalı; test `broadcast::fake()`.
- **Inertia live props** (`/rust/docs/inertia#live-props`): `.live(inertia::on(&event)?)`; Inertia client 3.11+ ve `live: echo()`.
- **Authentication** (`/rust/docs/authentication`): session guard `src/app.rs`'te; login/register/logout rotaları üretilmez; `Auth<User>`, `Authenticated<User>`; test `acting_as`, `assert_authenticated_as`.
- **Authorization** (`/rust/docs/authorization`): `#[policy] impl XPolicy { pub fn update(user: &User, m: &Monitor) -> bool }`; `user.authorize(XPolicy::update, &m).await?`; `Access::deny_as_not_found()`.
- **Notifications** (`/rust/docs/notifications`): `#[notification] impl` içinde `mail`/`sms`/`slack`; `notification::to(&user).queue(...)`; test `notification::fake()`.
- **Testing** (`/rust/docs/testing`): `#[laravel::test] async fn x(app: Application)`; `refresh_database` (DB kullanıcısı veritabanı oluşturabilmeli); `app.travel(...)`; fake'ler guard döner, değişkende tutulmalı.
- **Deployment** (`/rust/docs/deployment`): `cargo build --release` + `npm run build`; binary `target/release/<ad>`, argümansız çalışınca sunar; varsayılan bind `127.0.0.1:8000` → container'da `SERVER_HOST=0.0.0.0`; `./<ad> migrate --force`, `./<ad> queue:work`, cron ile `./<ad> schedule:run`; health route `/up`; zorunlu env `APP_ENV`, `APP_DEBUG=false`, `APP_KEY` (`key:generate --show`), `APP_URL`, `DATABASE_URL`; binary'nin yanında `public/`, `resources/views/`, `storage/` olmalı (ya da `APP_BASE_PATH`); SIGTERM'de nazik kapanış (`SERVER_SHUTDOWN_TIMEOUT`, varsayılan 20 sn), event stream'ler hemen kapanır. Resmi Dockerfile örneği yok.
