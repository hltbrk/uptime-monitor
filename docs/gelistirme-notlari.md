# Geliştirme Notları — Uptime Monitor

Her aşama `AGENTS_1.2.md` 1.6'daki şablonla eklenir. En alttaki bölüm, kalınan yerdir.

## Yerel port haritası (proje geneli)
Aynı Mac'te başka bir proje (`hello-laravel`) 5432/6379/8000'i kullandığı için bu proje, kullanıcı kararıyla (2026-12-21) şu portları kullanır:

| Servis | Adres |
|---|---|
| Postgres (Docker) | `127.0.0.1:55432` |
| Redis (Docker) | `127.0.0.1:56379` |
| Uygulama (`laravel dev`) | `http://localhost:8001` (`SERVER_PORT=8001`) |
| Vite | `http://localhost:5173` |

**Neden 8001** (2026-12-21'de doğrulandı): `lsof -nP -iTCP:8000 -sTCP:LISTEN` → `com.docker... 127.0.0.1:8000 (LISTEN)`; `docker ps` → `hello-laravel-app-1  127.0.0.1:8000->8000/tcp` (aynı projenin `hello-laravel-postgres-1` 5432'yi, `hello-laravel-redis-1` 6379'u tutuyor). Başka projenin container'larına dokunulmadı.

Adreslerin tek kaynağı: `.env` / `.env.example` (`APP_URL=http://localhost:8001`, `SERVER_PORT=8001`, `DATABASE_URL`, `REDIS_URL`), `compose.override.yaml` (55432/56379) ve README'deki "Yerel adresler" tablosu. Plan dosyası `AGENTS_1.2.md` kullanıcının dosyası olduğu için değiştirilmedi: oradaki `localhost:8000` adresleri bu projede `localhost:8001` olarak okunmalı. E6'daki tam yığın için planlanan `127.0.0.1:8080` değişmedi.

---

## Aşama 0 — Ortam, Docker altyapısı ve iskelet
**Kavram:** Proje yapısı, `configure` fonksiyonu, geliştirme ortamının Docker ile kurulması (base + override compose ayrımı).

**Ne yaptım:**
- Ortam kontrolü:

  | Araç | Sürüm | Durum |
  |---|---|---|
  | rustc | 1.100.1 | ✅ (≥1.99) |
  | Laravel CLI | 0.5.5 | ✅ |
  | Docker | 29.2.1 (daemon çalışıyor) | ✅ |
  | Docker Compose | v5.1.0 | ✅ |
  | Node / npm | v26.15.0 / 11.21.3 | ✅ |

- `laravel new uptime-monitor --rust` ile iskelet oluşturuldu (etkileşimsiz çalışınca Postgres sürücüsü varsayılan geldi: `laravel-rust 0.4.0`, feature'lar `database-postgres`, `redis`, `sqs`) ve proje köküne (`Takip_Ekranı/`) kopyalandı. Paket adı `uptime-monitor`, kütüphane adı `app`.
- `compose.yaml` (postgres + redis), `compose.override.yaml` (yalnızca loopback port'ları), `.env` / `.env.example` yazıldı. İskeletin kendi migration'ları (users, sessions, cache, jobs) çalıştırıldı — `laravel dev` kuyruk worker'ını da başlattığı ve `cache`/`jobs` tablolarını aradığı için.
- `CLAUDE.md`'ye `@AGENTS_1.2.md` eklendi; böylece her oturumda plan dosyası otomatik yüklenir.

**Önemli dosyalar:**
- `compose.yaml:1-35` — host port yok; `pgdata` / `redisdata` named volume; `pg_isready` ve `redis-cli ping` healthcheck'leri; `${POSTGRES_PASSWORD:?...}` ile zorunlu gizli değerler.
- `compose.override.yaml:1-12` — `127.0.0.1:55432:5432`, `127.0.0.1:56379:6379`.
- `.env.example` — `POSTGRES_USER/PASSWORD/DB`, `DATABASE_URL`, `REDIS_URL`, `SERVER_HOST/PORT` (değerler boş/yer tutucu).
- `src/app.rs` — `Application::configure()`: migration'lar, session auth, rotalar (`web`/`api`/`channels`, `health("/up")`), middleware.

**Dizin yapısı:**
- `src/app.rs` — uygulamanın tek yapılandırma noktası (`configure()`); testler de aynısını kullanır (`src/testing.rs` → `crate::configure().for_testing(...)`).
- `src/routes/` — `web.rs`, `api.rs`, `channels.rs` rota tanımları.
- `src/http/handlers/` — kaynak bazlı handler'lar; `src/http/middleware/` — Inertia middleware'i.
- `src/models/` — modeller (+ aynı dosyada factory/policy).
- `src/console/mod.rs` — `#[schedule::tasks]` zamanlanmış görevler ve komutlar.
- `database/migrations/` — Rust migration dosyaları; `resources/js/pages/` — Inertia React sayfaları; `tests/` — `#[laravel::test]` testleri.

**Neden böyle / alternatifler:**
- Karar: Compose iki dosyaya bölündü (base: port yok; override: yerel port). — Alternatif: tek dosyada port'lar. — Neden seçmedik: Coolify/üretimde DB ve Redis'in host'a açılması gereksiz saldırı yüzeyi; override yerelde otomatik birleşiyor, üretimde hiç okunmuyor.
- Karar: Port'lar yalnızca `127.0.0.1`'e. — Alternatif: `"5432:5432"` (= `0.0.0.0`). — Neden seçmedik: Docker yayınlanan port'lar için kendi iptables/pf kurallarını yazar ve host firewall'unu atlayabilir; `0.0.0.0` aynı ağdaki herkese DB'yi açar.
- Karar: Host port'ları 55432/56379/8001. — Alternatif: diğer projeyi durdurup standart port'lar. — Neden seçmedik: kullanıcı iki projenin aynı anda çalışabilmesini tercih etti.
- Karar: `postgres:18-alpine` (18.7), `redis:8-alpine` (8.12.2), major sürüme sabit. — Alternatif: `latest` ya da digest/minor pin. — Neden seçmedik: `latest` habersiz major yükseltme yapar (Postgres'te veri dizini uyumsuzluğu); imajlar yerelde zaten vardı, yeni çekim gerekmedi. Üretimde minor pin E6'da yeniden değerlendirilecek.
- Karar: Postgres 18 volume'u `/var/lib/postgresql`'e bağlandı. — Alternatif: eski `/var/lib/postgresql/data`. — Neden seçmedik: 18 imajı PGDATA'yı sürüm alt dizinine taşıdı; üst dizini bağlamak `pg_upgrade`'e uygun yapı.
- Karar: Redis `--appendonly yes`. — Alternatif: varsayılan (yalnızca RDB snapshot). — Neden: E1'de kuyruk Redis'e taşınınca restart'ta job kaybını azaltır.
- Karar: Test DB için ayrı kullanıcı/rol açılmadı; `POSTGRES_USER` (superuser, `CREATEDB`) kullanılıyor. — Alternatif: kısıtlı uygulama rolü + ayrı test rolü. — Neden seçmedik: `refresh_database` kopya DB oluşturuyor; yerel geliştirme için yeterli, üretimde kısıtlı rol E6'da düşünülebilir.

**Kullanılan API'ler ve doğrulama kaynağı:**
- `SERVER_HOST` / `SERVER_PORT` — crate `laravel-rust-core-0.4.0/src/config/server.rs:56-62` (varsayılan host `127.0.0.1`: `laravel-rust-macros-0.4.0/src/section.rs:560`).
- `laravel new --rust`, `laravel dev`, `laravel migrate` — CLI `laravel new --help`; `laravel dev` argüman almıyor (CLI çıktısı).
- `.health("/up")` — iskeletin `src/app.rs`'i.

**Karşılaşılan hatalar:**
- Port çakışması: belirti → 5432/6379/8000 dolu; kök sebep → başka bir projenin container'ları; düzeltme → kullanıcı onayıyla 55432/56379/8001.
- `laravel dev` worker uyarısı: belirti → `relation "cache"/"jobs" does not exist`; kök sebep → iskelet migration'ları henüz çalışmamıştı; düzeltme → `laravel migrate` (boş DB, yıkıcı değil). Sonrasında yeni hata yok.

**Testler:** İskeletin testleri (`the_welcome_page_renders`, API testi). `cargo test`: 2 passed, 0 failed.

**Bitti kontrolü:**
- `docker compose config` → postgres `host_ip: 127.0.0.1, published: 55432`, redis `host_ip: 127.0.0.1, published: 56379`; `docker compose -f compose.yaml config` → 0 `published`.
- `docker compose ps` → `postgres   Up (healthy)   127.0.0.1:55432->5432/tcp`, `redis   Up (healthy)   127.0.0.1:56379->6379/tcp`.
- `cargo fmt --all -- --check` ✅, `cargo clippy --all-targets -- -D warnings` ✅, `cargo test` ✅.
- `laravel dev` → `curl -i http://localhost:8001/up` → `HTTP/1.1 200 OK`; süreç durduruldu.

**Sunumda:** "Veritabanı ve Redis Docker'da, uygulama Mac'te çalışıyor. Compose'u ikiye böldük: üretim dosyasında hiçbir port dışarı açık değil, yerel dosya ise port'ları yalnızca bu bilgisayara açıyor."

**Sonraki aşama için not:**
- Proje henüz git deposu değil; ilk commit için `git init` gerekecek.
- Aşama 1'de modeller `src/models/` altında, factory'ler model dosyasında (iskelet AGENTS.md kuralı). Migration örneği: `database/migrations/0001_01_01_000000_create_users_table.rs`.
- Testler `CACHE_STORE=memory`, `QUEUE_CONNECTION=sync` ile çalışıyor (`src/testing.rs`); Aşama 5'te scheduler cache store'u ayrıca ayarlanmalı.
- `.agents/skills/` altında sürüme uygun framework skill'leri var; API doğrulamada crate kaynağıyla birlikte kullanılacak.

---

## Aşama 1 — Veri modeli: migration, model, factory
**Kavram:** Migration'lar (forward-only, transaction içinde), `#[model]` ile tipli modeller ve enum kolonlar, ilişkiler (`#[belongs_to]` / `#[has_many]`), factory'ler ve state'ler, indeks tasarımı, veritabanı seviyesinde kısıtlar (FK + CHECK).

**Ne yaptım:**
- `laravel make:migration` ile üç migration: `monitors`, `checks`, `incidents`.
- Modeller: `Monitor` (+ `HttpMethod`, `MonitorStatus` enum'ları, `Monitor::INTERVALS`), `Check`, `Incident`; `User`'a `monitors: HasMany<Monitor>`.
- Factory'ler ve state'ler: `MonitorFactory::{every, paused, down}`, `CheckFactory::{failed, timed_out}`, `IncidentFactory::resolved`.
- Geliştirme DB'si: `laravel migrate`, ardından `next_check_at` düzeltmesi için kullanıcı onayıyla `laravel migrate:fresh` (DB'de veri yoktu, yalnızca 1 oturum satırı).

**Önemli dosyalar:**
- `database/migrations/2026_12_21_193314_create_monitors_table.rs:7` FK + cascade; `:10,16` `enumeration` kolonlar; `:21` `next_check_at` (varsayılansız); `:25-32` CHECK kısıtları; `:34` `(is_active, next_check_at)` indeksi.
- `database/migrations/2026_12_21_193320_create_checks_table.rs:15` `(monitor_id, checked_at)` indeksi.
- `database/migrations/2026_12_21_193323_create_incidents_table.rs:12` `(monitor_id, started_at)` indeksi.
- `src/models/monitor.rs:10-22` enum'lar, `:24-54` model, `:58` `INTERVALS`, `:61-85` factory.
- `src/models/check.rs`, `src/models/incident.rs`, `src/models/user.rs:22-23`.

**Neden böyle / alternatifler:**
- Karar: `checks(monitor_id, checked_at)` bileşik indeksi. — Alternatif: yalnızca `monitor_id` indeksi. — Neden seçmedik: detay sayfası/grafik sorgusu "bu monitörün son 24 saati" (`monitor_id = ? AND checked_at >= ?`, sıralı); bileşik indeks hem eşitliği hem aralığı hem sıralamayı karşılar. 30 sn aralıkta monitör başına günde 2880 satır, tablo en hızlı büyüyen tablo.
- Karar: `monitors(is_active, next_check_at)` indeksi. — Alternatif: indekssiz tarama ya da yalnızca `next_check_at`. — Neden seçmedik: scheduler her 30 sn'de `is_active AND next_check_at <= now()` soruyor; eşitlik kolonu önde, aralık kolonu arkada olunca sorgu indeksin tek bir aralığını okur. (Kısmi indeks `WHERE is_active` da olurdu; şema builder'da desteği doğrulanmadı, Aşama 8'deki `EXPLAIN` ile tekrar bakılacak.)
- Karar: `incidents(monitor_id, started_at)` indeksi (planda yoktu). — Alternatif: yok. — Neden: Aşama 8'deki "en yeniden eskiye incident listesi" ve Aşama 6'daki "açık incident var mı" sorgusu monitöre göre filtreliyor.
- Karar: `next_check_at` NOT NULL ve **DB varsayılanı yok**; uygulama `laravel::now()` ile yazıyor. — Alternatif: `.use_current()` (`CURRENT_TIMESTAMP`). — Neden seçmedik: (1) DB saati test zaman yolculuğunu (`app.travel`) görmez, Aşama 5 testleri bozulurdu; (2) ilk sürümde kolon saat dilimsiz `timestamp`'ti ve `CURRENT_TIMESTAMP` oturum saat dilimine göre yazılıyordu — `Europe/Istanbul` oturumunda 3 saat kayık değer üretildiği psql ile gösterildi (artık `timestamptz`, aşağıya bkz.).
- Karar: Uygulama tablolarındaki **tüm zaman kolonları `timestamptz`** (`timestamp_tz` / `timestamps_tz`): `monitors.{last_checked_at, next_check_at, created_at, updated_at}`, `checks.checked_at`, `incidents.{started_at, resolved_at}`. — Alternatif: builder'ın varsayılanı `timestamp` (saat dilimsiz). — Neden seçmedik: saat dilimsiz kolonda değerin UTC olduğu yalnızca bir sözleşme; elle sorgu, `psql`, başka bir uygulama ya da farklı `TimeZone` ayarlı bir oturum bunu bilmez. `timestamptz` anı mutlak saklar, okuyan her istemci kendi dilimine doğru çevirir. Bedeli yok: Postgres ikisini de 8 bayt tutar; sürücü `Timestamp`'i zaten `TIMESTAMPTZ` olarak bağlıyor. Kapsam dışı: iskeletin tabloları (`users`, `sessions`, `jobs`, `cache`) framework'ün migration'larıyla `timestamp` kaldı — ileride istenirse ayrı migration.
- Karar: Aralık listesi hem Rust'ta (`Monitor::INTERVALS`) hem DB'de CHECK kısıtı olarak. — Alternatif: yalnızca form/sunucu doğrulaması (Aşama 3). — Neden: doğrulamayı atlayan bir yol (seeder, elle sorgu, gelecekteki bir handler) 45 sn yazamaz. Bedeli: liste iki yerde; değişirse yeni migration gerekir. İkisinin ayrışmasını `the_interval_constraint_matches_monitor_intervals` testi yakalar (kısıt tanımını `pg_get_constraintdef` ile okuyup listeyle birebir karşılaştırır; `INTERVALS`'ta 600→900 yapılınca testin kırıldığı denendi, sonra geri alındı).
- Karar: `method`/`status` için `enumeration` kolon + Rust `#[derive(Enum)]`. — Alternatif: düz `String`. — Neden seçmedik: yazım hatası (`"Down"`, `"dwon"`) derleme zamanında yakalanır; DB de CHECK ile reddeder.
- Karar: Yalnızca `GET`/`HEAD`. — Alternatif: tüm HTTP metotları. — Neden seçmedik: uptime kontrolü yan etkisiz olmalı; `POST/DELETE` izlenen sitede veri değiştirebilir.
- Karar: `timeout_ms` 100–30000 arası CHECK, varsayılan 5000. — Neden: Aşama 4'te job timeout'unun 30 sn tick'ten kısa olması için üst sınır gerekiyor.
- Karar: `checks` tablosunda `created_at/updated_at` yok, yalnızca `checked_at`. — Alternatif: `timestamps()`. — Neden seçmedik: satır bir kez yazılıp hiç güncellenmiyor; en büyük tabloda satır başına iki gereksiz kolon.
- Karar: Tüm FK'ler `cascade_on_delete`. — Alternatif: `restrict`. — Neden: kullanıcı/monitör silinince geçmişi de gitmeli; `restrict` silmeyi her yerde elle temizlemeye zorlardı.
- Karar: `url` uzunluğu 2048. — Neden: 255 uzun query string'li URL'leri keser; 2048 tarayıcıların pratik üst sınırına yakın.

**Kullanılan API'ler ve doğrulama kaynağı:**
- `table.enumeration`, `.default`, `.use_current`, `table.check`, `table.index`, `foreign_id().constrained().cascade_on_delete()` — crate docs `schema.md` (Column types, Defaults, Indexes, Foreign keys, Check constraints).
- `table.timestamp_tz`, `table.timestamps_tz` — `laravel-rust-database-0.4.0/src/db/schema/blueprint.rs:311,343`; Postgres'te `timestamp(p) with time zone`: `src/db/schema/compile.rs:808-811`; sürücü `Timestamp`'i `TIMESTAMPTZ` bağlar ve iki türü de çözer: `src/db/driver/postgres.rs:512,1106`. Model alanı tipi değişmedi (`Timestamp`).
- `db::query!(...).scalar::<T>()` — `database.md` (Running queries).
- `col(..).is_in([...])`, `&` ile koşul birleştirme — `queries.md:240,344` + `laravel-rust-database-0.4.0/src/db/builder/expr.rs:799`.
- `#[model]`, `#[default]`, `#[derive(Enum)]` — `models.md` (Defining fields, Enum columns); `Enum` prelude'da: `laravel-rust-0.4.0/src/prelude.rs:47`.
- `#[belongs_to]`, `#[has_many]`, `.with(..)`, `user.monitors().count()` — `model-relationships.md`.
- `#[factory]`, `state`, `has`, `for_`, `Faker::{company, url, number, past}` — `factories.md` + `laravel-rust-database-0.4.0/src/model/faker.rs`.
- `app.travel`, `app.freeze_second`, `assert_model_exists/missing`, `assert_database_has/empty` — `testing.md` (Time travel, Database assertions).
- `laravel make:migration`, `laravel migrate:fresh` — CLI `--help`.
- Doküman–kaynak çelişkisi: dokümandaki örnekler `id: i64` kullanıyor, iskeletin `User`'ı `u64`; ikisi de destekleniyor (`models.md` Defining fields tablosu). FK tipleri `User.id` ile aynı olsun diye `u64` seçildi.

**Karşılaşılan hatalar:**
- `next_check_at` DB varsayılanı: belirti → `\d monitors`'ta `CURRENT_TIMESTAMP`; kök sebep → `.use_current()` saat dilimsiz kolonda oturum saat dilimini kullanıyor ve test saatini görmüyor; düzeltme → varsayılan kaldırıldı, factory `laravel::now()` yazıyor, dev DB `migrate:fresh` (onaylı).
- Test derleme hatası: belirti → `expected Timestamp, found ZonedDateTime`; kök sebep → `laravel::now()` `ZonedDateTime` döner; düzeltme → `laravel::now().timestamp()`.
- `cargo fmt --check` farkı: kök sebep → projenin `rustfmt.toml` satır genişliği; düzeltme → `cargo fmt --all`.

**Testler:** `tests/models.rs` — `a_new_monitor_gets_the_database_defaults`, `next_check_at_follows_the_application_clock`, `relationships_load_from_user_to_checks_and_incidents`, `the_database_rejects_an_interval_off_the_tick` (hata mesajında constraint adı doğrulanıyor), `the_interval_constraint_matches_monitor_intervals`, `failed_checks_record_why`, `deleting_a_user_deletes_their_monitors_and_history`. `cargo test`: toplam 9 passed, 0 failed.

**Bitti kontrolü:**
- `laravel migrate:fresh` (kullanıcı izniyle, `timestamptz` değişikliğinden sonra ikinci kez) → `7 migrations ran.`; `\d monitors`'ta zaman kolonları `timestamp(6) with time zone`, `checks.checked_at` ve `incidents.{started_at,resolved_at}` de öyle.
- `docker compose exec postgres psql -U uptime -d uptime_monitor -c '\d monitors'` → kolonlar, `monitors_is_active_next_check_at_index`, 4 CHECK kısıtı, `monitors_user_id_foreign ... ON DELETE CASCADE`; `\d checks` → `checks_monitor_id_checked_at_index`; `\d incidents` → `incidents_monitor_id_started_at_index`.
- `cargo fmt --all -- --check` ✅, `cargo clippy --all-targets -- -D warnings` ✅, `cargo test` ✅ (9/9).

**Sunumda:** "Kuralları yalnızca kodda değil veritabanında da koyduk: 45 saniyelik bir aralığı formu atlayarak yazmaya çalışsanız bile Postgres reddediyor. İndeksleri de en sık soracağımız iki soruya göre tasarladık: 'vadesi gelen monitörler hangileri?' ve 'bu monitörün son 24 saati'."

**Sonraki aşama için not:**
- Aşama 2: `User` artık `#[has_many] monitors` taşıyor; kayıt handler'ında `create!(User { .. })` ilişki alanı istemez (factory'de sorun çıkmadı).
- Aşama 3: monitör oluştururken `next_check_at: laravel::now()` **mutlaka** verilmeli (DB varsayılanı yok; `create!` derleme zamanında ister). Aralık doğrulaması `Monitor::INTERVALS`'tan okunmalı.
- Aşama 4: `timeout_ms` üst sınırı 30000; job timeout'u bununla uyumlu seçilmeli.
- Aşama 8: kısmi indeks (`WHERE is_active`) gerekip gerekmediğine `EXPLAIN` ile bakılacak.
- **Aşama 6: bir monitörde en fazla bir açık incident** — DB seviyesinde koşullu unique index ile garanti edilecek: `CREATE UNIQUE INDEX incidents_one_open_per_monitor ON incidents (monitor_id) WHERE resolved_at IS NULL`. Böylece iki worker aynı anda `up → down` geçişi görse bile ikinci incident insert'i unique ihlaliyle reddedilir (uygulama bunu "zaten açık" diye ele almalı). Kurulu sürümde schema builder koşullu index desteklemiyor (`IndexDefinition`'da `WHERE` yok: `laravel-rust-database-0.4.0/src/db/schema/blueprint.rs:1213-1221`); dokümandaki yol ham SQL: `tx.query(sql).statement().await?` (`migrations.md:143-165`). Yeni bir forward migration olarak eklenecek. Test: aynı monitöre ikinci açık incident reddediliyor, çözülmüş incident'lar ise birden fazla olabiliyor.

---

## Aşama 2 — Kimlik doğrulama
**Kavram:** Session guard, `Authenticate` / `RedirectIfAuthenticated` middleware, `Authenticated<User>` extractor, bcrypt, giriş denemesi sınırlama (throttle), CSRF.

**Ne yaptım:**
- Laravel Rust auth rotası üretmediği için handler'ları elle yazdım; kaynak odaklı adlandırma: **oturum** bir kaynak (`session::create` = giriş formu, `store` = giriş, `destroy` = çıkış), **kayıt** bir kaynak (`registration::create/store`), `dashboard::show`.
- Rotalar iki grupta: misafir grubu `RedirectIfAuthenticated` (`/login`, `/register`), korumalı grup `Authenticate` (`/dashboard`, `POST /logout`).
- Inertia: `HandleInertiaRequests::share` → `auth.user` özeti (`id`, `name`, `email`); history encryption açık, çıkışta `clear_history`.
- DB seviyesinde e-posta kuralı: `users_email_lower_unique` — `lower(email)` üzerinde unique index (yeni forward migration `2026_12_21_195216_add_lower_email_unique_index_to_users_table.rs`, geliştirme DB'sine `laravel migrate` ile uygulandı).
- Frontend: `auth/Login`, `auth/Register`, `Dashboard` sayfaları; `AuthLayout`, `AppLayout` (ad + "Çıkış yap"), `TextField` bileşeni; paylaşılan prop tipleri `resources/js/types/inertia.d.ts` (Inertia v3 `InertiaConfig.sharedPageProps` augmentation).

**Önemli dosyalar:**
- `src/routes/web.rs:9-19` — iki middleware grubu.
- `src/http/handlers/session.rs:12-21` `Login` input (`#[transform(lowercase)]`, `Password`), `:24` `#[laravel::auth::page(login)]`, `:30-36` `attempt(..).remember(..).throttle(Limit::per_minute(5))` + `Redirect::intended`, `:39-44` `logout` + `clear_history`.
- `src/http/handlers/registration.rs:13-23` `Register` input (`unique(User::email)`, `password`, `confirmed`), `:29-40` `create!` + `auth.login`.
- `src/http/handlers/dashboard.rs` — `#[laravel::auth::page(home)]`, `Authenticated<User>`.
- `src/http/middleware/handle_inertia_requests.rs:11-15` `AuthUser` özeti, `:29` paylaşım, `:35` `encrypt_history(true)`.
- `resources/js/pages/auth/Login.tsx`, `Register.tsx`, `Dashboard.tsx`, `layouts/AppLayout.tsx`.

**Neden böyle / alternatifler:**
- Karar: Giriş `auth.attempt(..).throttle(Limit::per_minute(5))`. — Alternatif: rotaya genel `Throttle` middleware'i. — Neden seçmedik: middleware IP başına sayar ve başarılı girişleri de harcar; `attempt`'teki throttle **e-posta + IP** anahtarlı, şifre kontrolünden **önce** sayar ve başarıda sıfırlanır. Token bucket: limitte her 12 sn'de bir hak geri gelir (testte gösterildi).
- Karar: E-posta `#[transform(lowercase)]` hem kayıtta hem girişte. — Alternatif: `citext` kolon / `lower()` indeks. — Neden seçmedik: Postgres metni büyük/küçük harf duyarlı karşılaştırır; `Ada@x.com` ve `ada@x.com` iki hesap olabilirdi. Girişte dönüştürmek, kayıtta dönüştürmekle simetrik ve şema değişikliği gerektirmiyor.
- Karar: Büyük/küçük harf farkı DB'de de reddediliyor: `CREATE UNIQUE INDEX users_email_lower_unique ON users (lower(email))`. — Alternatif: yalnızca form dönüşümü ya da `citext` uzantısı. — Neden seçmedik: form dönüşümü yalnızca HTTP yolunu korur (seeder, console komutu, ham SQL korumasız); `citext` uzantı kurulumu ve kolon tipi değişimi ister. Schema builder ifade index'i desteklemediği için (`IndexDefinition` yalnızca kolon adı alır: `laravel-rust-database-0.4.0/src/db/schema/blueprint.rs:1213-1221`) ham SQL; yalnızca PostgreSQL'e özgü (proje tek veritabanı hedefliyor). Mevcut `users_email_unique` kalıyor: girişteki `email = ?` sorgusu onu kullanıyor.
- Karar: Şifre alanı `laravel::hash::Password`. — Alternatif: `String`. — Neden seçmedik: `Password` log'da `[redacted]` görünür ve bcrypt'in 72 bayt sınırını doğrulamada yakalar; `create!` hash'i kendisi üretir.
- Karar: Paylaşılan prop'ta tüm `User` yerine `AuthUser { id, name, email }`. — Alternatif: `User`'ı olduğu gibi paylaşmak (`password`/`remember_token` zaten `#[serde(skip)]`). — Neden seçmedik: her sayfada tarayıcıya giden veriyi açıkça sınırlamak, `User`'a ileride eklenecek bir kolonun kendiliğinden sızmasını önler. Test: `missing("auth.user.password")`.
- Karar: Çıkış `POST /logout` (Inertia `<Link method="post" as="button">`). — Alternatif: `GET /logout`. — Neden seçmedik: GET CSRF kontrolünden geçmez; başka bir site `<img src=/logout>` ile kullanıcıyı çıkartabilir. `curl`'le kanıt: aynı-kaynak işareti olmayan `POST /logout` → `403`, `x-csrf-error: token-mismatch`.
- Karar: History encryption + çıkışta `clear_history`. — Alternatif: yok. — Neden: çıkıştan sonra geri tuşu, giriş yapılmışken görülen sayfaları tarayıcı geçmişinden geri getiremez.
- Karar: Kayıttan sonra doğrudan giriş (`auth.login`), e-posta doğrulaması yok. — Alternatif: `verification` akışı. — Neden seçmedik: MVP kapsamı; bildirim e-postaları Aşama 6'da log mailer'a gidiyor. Bilinen sınır olarak not.
- Karar: Arayüz metinleri Türkçe; framework mesajları İngilizce kaldı (**bilinen sınır**). Kurulu sürümde yerelleştirme/dil desteği **yok**: dokümanda locale, çeviri dosyası ya da `APP_LOCALE` yok (`docs/` içinde arandı; "locale" yalnızca örnek kodda session/header değeri olarak geçiyor). Var olan: kural başına `.message("...")` ve `label = "..."` (`validation.md:1835-1880`) — her formdaki her kurala tek tek Türkçe metin yazmak demek. Giriş hatası ("These credentials do not match our records.") ve throttle mesajı ("Too many login attempts...") ise framework kodunda sabit (`laravel-rust-http-0.4.0/src/auth/guard.rs:1088`); değiştirmek için `attempt` yerine `auth.validate` + `invalid!` ile kendi akışımızı yazmak gerekir (`authentication.md`, "Handling a failed login yourself"). Kullanıcı kararıyla (2026-12-21) şimdilik uygulanmadı.

**Kullanılan API'ler ve doğrulama kaynağı:**
- `auth.session::<model::Users<User>>()` (iskelette hazırdı), `Auth<User>::{attempt, login, logout}`, `.remember`, `.throttle(Limit)`, `Authenticated<User>`, `Authenticate`, `RedirectIfAuthenticated`, `#[laravel::auth::page(login|home)]`, `Redirect::intended` — crate docs `authentication.md`; `Redirect::intended`: `laravel-rust-http-0.4.0/src/auth/redirect.rs:29`.
- Throttle mesajı ve anahtar (`login:{email}|{ip}`) — `laravel-rust-http-0.4.0/src/auth/guard.rs:1074-1091`.
- `#[laravel::input]`, `#[validate(anyone)]`, `#[transform(lowercase)]`, `unique`, `password` (varsayılan en az 8), `confirmed` (`password_confirmation`), checkbox `"on"` → `bool` — `validation.md:1079,1520-1560`, `requests.md:225`.
- `laravel::hash::check` — `laravel-rust-core-0.4.0/src/hash/mod.rs:90`.
- Migration'da ham SQL: `tx.query(sql).statement()` — `migrations.md:143-165`, `laravel-rust-database-0.4.0/src/db/transaction.rs:204`.
- `inertia::Config::encrypt_history`, `Inertia::clear_history` — `laravel-rust-http-0.4.0/src/inertia/mod.rs:252,343`.
- CSRF iki adım (`Sec-Fetch-Site` same-origin ya da oturum token'ı) — `csrf.md`.
- Test: `.form`, `.from`, `assert_redirect_to`, `assert_redirect_back_with_errors`, `assert_invalid_messages`, `assert_session_missing_input`, `assert_authenticated_as`, `assert_guest`, `acting_as`, `with_cookies_from`, `assert_inertia().component/equals/missing` — `testing.md`.
- Frontend: `<Form action method resetOnError>` slot prop'ları (`errors`, `processing`) — kurulu `@inertiajs/react` 3.11.0 tipleri (`node_modules/@inertiajs/core/types/types.d.ts:688-737`); `InertiaConfig` augmentation — aynı dosya `:145-177`.

**Karşılaşılan hatalar:**
- Test derleme: belirti → `no method named verify found for PasswordHash`; kök sebep → doğrulama modül fonksiyonu; düzeltme → `laravel::hash::check(password, &hash).await`.
- `npm run check` biçim hatası: kök sebep → projenin `vp fmt` ayarı (4 boşluk, tek tırnak) compose YAML dosyalarını da kapsıyor; düzeltme → `npm run check:fix`. Compose dosyalarının anlamı değişmedi: önceki ve sonraki `docker compose config` çıktıları `diff` ile birebir aynı. Bu değişiklik ayrı commit'te (`style: format compose files`).
- `POST /logout` → `403` (curl): hata değil, CSRF koruması; `Sec-Fetch-Site: same-origin` ile istek geçti.

**Testler:** `tests/auth.rs` — `a_visitor_can_register_and_is_logged_in` (e-posta küçük harfe çevriliyor, şifre bcrypt), `registration_validates_its_input` (büyük harfli kopya e-posta + kısa/eşleşmeyen şifre), `a_registered_user_can_log_in` (büyük harfli e-postayla giriş + cookie ile dashboard), `a_wrong_password_is_rejected`, `login_is_throttled_after_five_failed_attempts` (6. denemede doğru şifre bile red; `app.travel(13.seconds())` ile zaman atlatılıp giriş — gerçek bekleme yok, test 0,11 sn sürüyor; rate limiter test saatini, yani `laravel::now()`'ı kullanıyor), `guests_are_redirected_to_login`, `logged_in_users_skip_the_guest_pages`, `a_user_can_log_out`, `the_dashboard_shares_only_a_user_summary`, `the_auth_pages_render`; `tests/models.rs` — `the_database_rejects_an_email_that_differs_only_in_case` (`create!` form dönüşümünü atlar; `Ada@Example.com` ikinci kaydı hata mesajında `users_email_lower_unique` ile reddediliyor). `cargo test`: toplam 20 passed, 0 failed.

**Bitti kontrolü:**
- `cargo fmt --all -- --check` ✅, `cargo clippy --all-targets -- -D warnings` ✅, `cargo test` ✅ (20/20); `npm run types:check` ✅, `npm run check` ✅.
- `\d users` → `users_email_lower_unique UNIQUE, btree (lower(email::text))` ve `users_email_unique UNIQUE CONSTRAINT, btree (email)`.
- `laravel dev` + curl: misafir `GET /dashboard` → `302 location: /login`; JSON isteği → `401`; `POST /logout` (CSRF'siz) → `403 x-csrf-error: token-mismatch`; tam akış (`Sec-Fetch-Site: same-origin`): kayıt → `302 /dashboard` → dashboard `200` (`auth.user` = `{"id":1,"name":"Demo","email":"demo@example.com"}`) → çıkış `302 /` → dashboard `302 /login` → yanlış şifre `302 /login` → `DEMO@example.com` ile doğru şifre `302 /dashboard`. DB'de şifre `$2y$12$…`. Süreç durduruldu.
- Geliştirme DB'sinde demo kullanıcısı kaldı: `demo@example.com` / `demo-pass-123`.

**Sunumda:** "Laravel Rust giriş ekranlarını hazır vermiyor; birkaç satırlık handler'larla yazdık ama ağır işi framework yapıyor: şifre hash'leme, oturum yenileme, deneme sınırı. Beş yanlış denemeden sonra doğru şifre bile reddediliyor; çıkışı da POST yaptık ki başka bir site sizi habersizce çıkaramasın."

**Sonraki aşama için not:**
- Aşama 3: monitör handler'ları `Authenticated<User>` ile; form input'larında `#[validate(authenticated)]` veya `authorize(MonitorPolicy::.., route)`. Policy'ler `src/models/monitor.rs`'te model ile factory arasına konacak (iskelet kuralı).
- Aşama 3: Dashboard bileşeni şimdilik boş liste gösteriyor; monitör listesi prop'u buraya eklenecek. Monitör formu için `TextField` yeniden kullanılabilir; aralık için `<select>` (`Monitor::INTERVALS` prop olarak gönderilmeli ki liste tek kaynaktan gelsin).
- Aşama 7: `/dashboard/stream` korumalı gruba eklenecek.

---

## Aşama 3 — Monitor CRUD ve Policy
**Kavram:** Policy ile yetkilendirme (`#[policy]`, `Access::deny_as_not_found()`), route-model binding, resource rotaları (`resource!`), fill struct'larla validation (`#[laravel::input(fills = Monitor)]`), özel validation kuralı (`ValidationRule`), form ↔ DB kural eşliği.

**Ne yaptım:**
- `MonitorPolicy` (`view`, `update`, `delete`): sahibi değilse `404`.
- `monitors` resource handler'ı: `create`, `store`, `show`, `edit`, `update`, `destroy` (liste dashboard'da olduğu için `index` yok); rotalar `Authenticate` grubunda `resource!(monitors).except([Action::Index])`.
- Dashboard yalnızca kullanıcının kendi monitörlerini (ad + id sıralı) listeliyor.
- Formlar: `StoreMonitor` (`authenticated`) ve `UpdateMonitor` (`authorize(MonitorPolicy::update, route)`); aralık için `AllowedInterval` kuralı `Monitor::INTERVALS`'tan okuyor.
- Yeni forward migration `2026_12_21_195758_add_expected_status_and_url_checks_to_monitors_table.rs`: `monitors_expected_status_check` (100–599) ve `monitors_url_scheme_check` (`http://`/`https://`, büyük/küçük harf duyarsız). Dev DB'ye `laravel migrate` ile uygulandı.
- Frontend: `monitors/Create`, `monitors/Edit`, `monitors/Show`, `Dashboard` listesi; ortak `MonitorForm`, `MonitorStatusBadge`, tipler `resources/js/types/monitor.ts`. Aralık ve yöntem seçenekleri sunucudan prop olarak (`options`) geliyor.

**Önemli dosyalar:**
- `src/models/monitor.rs:62-88` — policy; `:80` 404 gerekçesi, `:81-87` `owner_only`.
- `src/http/handlers/monitors.rs:12-28` `StoreMonitor`, `:30-48` `UpdateMonitor` (policy validation'dan önce), `:54-66` `store` (`user` ve `next_check_at` sunucuda), `:68-96` `show/edit/update/destroy`, `:98-104` `form_options`, `:106-122` `AllowedInterval`.
- `src/routes/web.rs` — `resource!(monitors).except([Action::Index])`.
- `src/http/handlers/dashboard.rs` — `Monitor::user_id.eq(user.id)` filtresi.
- `database/migrations/2026_12_21_195758_add_expected_status_and_url_checks_to_monitors_table.rs`.
- `tests/monitors.rs`.

**Neden böyle / alternatifler:**
- Karar: Başkasının monitörü → **404** (`Access::deny_as_not_found()`). — Alternatif: `403`. — Neden seçmedik: ID'ler sıralı (`bigserial`); 403 "bu ID var ama senin değil" demek olur, `/monitors/1..N` taranarak sistemdeki monitör sayısı ve varlığı öğrenilebilir. 404, var olmayan ID'yle birebir aynı yanıt (testte `/monitors/999999` ile karşılaştırıldı). Bedeli: sahibi olmayan kullanıcı "yetkin yok" yerine "bulunamadı" görür — bu uygulamada paylaşım olmadığı için kafa karıştırmaz.
- Karar: `update` formunda yetki `#[validate(authorize(MonitorPolicy::update, route))]` ile. — Alternatif: handler içinde `user.authorize(..)`. — Neden seçmedik: `Valid<T>` handler gövdesinden **önce** çalışır; yetki gövdede olsaydı yabancı biri geçersiz veriyle validation hatası (302 + hata mesajları) alır ve monitörün var olduğunu öğrenirdi. Testte yabancının `interval_seconds=45` ile PUT'u da 404.
- Karar: İki ayrı form struct'ı (`StoreMonitor`, `UpdateMonitor`), alanlar aynı. — Alternatif: tek struct + elle yazılmış `ValidatesRequest::authorize` (rotada `{monitor}` varsa policy, yoksa giriş kontrolü). — Neden seçmedik: dokümandaki kalıp "her form için ayrı fill struct"; tek struct'ta yetki kuralı dallı ve gizli olurdu. Bedeli: alan listesi iki yerde; sapmayı `an_interval_off_the_list_is_rejected` (store + update) ve CRUD testleri yakalıyor.
- Karar: Aralık kuralı özel `ValidationRule` (`AllowedInterval`), liste `Monitor::INTERVALS`'tan. — Alternatif: `one_of(["30","60",...])`. — Neden seçmedik: `one_of` makrosu dizi literali ister ve tam sayı için `IntoRuleChoice` yok (`laravel-rust-http-0.4.0/src/validation/rules.rs:56-83`); literal liste üçüncü bir kopya olurdu (Rust sabiti + DB CHECK + form). Şimdi: sabit → kural, sabit → `options` prop'u → `<select>`; DB CHECK ile eşliği Aşama 1'deki test tutuyor.
- Karar: `user_id` ve `next_check_at` form struct'ında yok, handler'da veriliyor; `status` hiç yazılmıyor. — Alternatif: alanları formdan almak. — Neden: fill struct yalnızca beyan edilen kolonları yazar; `user_id=<başkası>`, `status=up` gönderen istek yok sayılıyor (`the_form_cannot_set_the_owner_or_the_status`). `next_check_at = now()` → yeni monitör ilk tick'te kontrol edilir.
- Karar: `expected_status` 100–599 ve URL şeması DB'de de CHECK. — Alternatif: yalnızca form. — Neden: kullanıcı tercihi ("kural DB'de de"); seeder/console/ham SQL yolu da korunur. URL kısıtı `starts_with` → Postgres'te `ilike` (`~~*`), formdaki şema kontrolü de büyük/küçük harf duyarsız (`addresses.rs:35-37`), bu yüzden `HTTPS://a.test` ikisinde de geçer. URL'nin tam geçerliliği (host var mı vb.) yalnızca formda — SQL'de URL ayrıştırmak gereksiz karmaşıklık.
- Karar: Checkbox `is_active` → `#[serde(default)] bool`. — Neden: işaretsiz checkbox hiç gönderilmez; varsayılan `false` = "duraklat". Testte güncelleme ile duraklatma doğrulandı.
- Karar: Silme `DELETE /monitors/{id}`, onay `confirm()` ile istemcide; check/incident geçmişi FK cascade ile gidiyor (Aşama 1). — Alternatif: soft delete. — Neden seçmedik: MVP'de geri alma ihtiyacı yok.
- Karar: Inertia'ya tüm `Monitor` modeli gidiyor. — Alternatif: özet struct (Aşama 2'deki `AuthUser` gibi). — Neden seçmedik: sayfa yalnızca sahibine gösteriliyor ve formu doldurmak için neredeyse tüm alanlar lazım; gizli kolon yok. Aşama 9 (public status sayfası) için bu **geçerli değil** — orada özet struct şart.

**Kullanılan API'ler ve doğrulama kaynağı:**
- `#[policy]`, `Access::{allow, deny_as_not_found}`, `user.authorize(..)`, `#[validate(authorize(Policy::x, route))]`, policy'yi doğrudan çağırma — `authorization.md`; `Access: PartialEq` — `laravel-rust-http-0.4.0/src/auth/policy.rs:30`.
- `resource!`, `.except([Action::Index])`, route-model binding (eksik kayıt → 404) — `routing.md` (Resource routes), `models.md` (Route model binding).
- `#[laravel::input(fills = ..)]`, `create!(.. { user: &user, ..form })`, `update!(m { ..form })`, `model.delete()` — `models.md` (Fill structs, Updating, Deleting).
- `url` kuralı (varsayılan `http`/`https`, host zorunlu) — `validation.md` (Formats) + `laravel-rust-http-0.4.0/src/validation/addresses.rs:28-41`; `min_value`/`max_value` — `validation.md` (Numbers).
- `ValidationRule`, `Field::reject`, `InputValue::deserialize` (formdan gelen `"30"` metnini de çözer) — `validation.md` (Custom rules) + `src/validation/typed.rs:122`.
- `table.check` + `col(..).starts_with` (Postgres `ilike`) — `schema.md` (Check constraints), `laravel-rust-database-0.4.0/src/db/builder/expr.rs:852-900`; `tx.schema().alter` — `schema.md` (Changing tables).
- Test: `acting_as`, `.put/.delete`, `assert_not_found`, `assert_redirect_back_with_errors`, `assert_invalid_messages`, `assert_valid(&[])`, `assert_inertia().has_count/equals` — `testing.md`, `inertia.md` (Testing).
- `laravel make:migration --table`, `laravel route:list` — CLI `--help`.

**Karşılaşılan hatalar:**
- Clippy `needless_borrows_for_generic_args`: `assert_redirect_to(&format!(..))` → borç kaldırıldı; aynı düzeltmeyi `from(..)`'a uygulamak `E0308` verdi (`from` `&str` istiyor) → orada borç geri kondu.
- `cargo fmt --check` farkı (yeni test dosyası) → `cargo fmt --all`. `npm run check` biçim farkı (yalnızca yeni iki dosya) → `npm run check:fix`.
- curl'de tüm yabancı istekleri `400` döndü: hata uygulamada değil komutumdaydı — GET isteklerine de `-d` ile gövde göndermiştim. Gövdesiz GET'lerle tekrar: hepsi `404`.
- Testlerin gerçekten koruduğunu görmek için policy geçici olarak `Access::deny("nope")` (403) yapıldı: `another_user_gets_not_found_for_every_action` ve `the_policy_hides_other_users_monitors` kırıldı (`expected 404, got 403`); dosya geri yüklendi.

**Testler:** `tests/monitors.rs` — `the_owner_can_create_a_monitor`, `the_form_cannot_set_the_owner_or_the_status`, `the_owner_can_view_edit_update_and_delete` (checkbox'sız güncelleme = duraklatma, `options` prop'u `Monitor::INTERVALS`'a eşit), `another_user_gets_not_found_for_every_action` (show/edit/geçerli PUT/geçersiz PUT/DELETE + var olmayan ID), `the_dashboard_lists_only_the_users_own_monitors`, `guests_are_sent_to_login`, `only_http_and_https_urls_are_accepted` (`ftp://`, `javascript:`, `file://`, şemasız, hostsuz), `an_interval_off_the_list_is_rejected` (45/0/-30/abc, store ve update), `the_form_and_the_database_agree_on_the_limits` (99/100/599/600 ve `http`/`HTTPS`/`ftp` için form ve DB aynı kararı veriyor; DB hatasında kısıt adı doğrulanıyor), `timeouts_stay_within_the_checker_limits`, `the_policy_hides_other_users_monitors` (policy doğrudan birim testi). `cargo test`: toplam 31 passed, 0 failed.

**Bitti kontrolü:**
- `cargo fmt --all -- --check` ✅, `cargo clippy --all-targets -- -D warnings` ✅, `cargo test` ✅ (31/31); `npm run types:check` ✅, `npm run check` ✅, `npm run build` ✅.
- `laravel migrate` → `1 migration ran.`; `\d monitors` → `monitors_expected_status_check CHECK (expected_status >= 100 AND expected_status <= 599)`, `monitors_url_scheme_check CHECK (url ~~* 'http://%' OR url ~~* 'https://%')`.
- `laravel route:list` → 6 monitör rotası (`create`, `store`, `show`, `edit`, `update`, `destroy`).
- `laravel dev` + curl: demo girişi `302 /dashboard` → oluşturma `302 /monitors/1` → `45` sn + `ftp://` ile gönderim `302 /monitors/create`, hatalar `url` ve `interval_seconds` ("Kontrol aralığı şunlardan biri olmalı: 30, 60, 120, 300, 600 saniye.") → sahibi `GET /monitors/1` `200`. İkinci kullanıcı (`intruder@example.com`): `GET /monitors/1`, `/edit`, `PUT` (geçerli ve geçersiz), `DELETE` → hepsi `404`, `/monitors/999` de `404`; dashboard'da `"monitors":[]`; DB satırı değişmedi. Misafir → `302 /login`. Süreç durduruldu.
- Dev DB'de kalanlar: demo kullanıcının "Laravel" (`https://laravel.com`, 60 sn) monitörü; ikinci kullanıcı `intruder@example.com` / `intruder-pass-1`. Dev `.env`'de `MONITOR_ALLOW_PRIVATE_TARGETS=true` (yerel demo hedefleri için; `false` yapınca id 5 `blocked:` yazar).

**Sunumda:** "Yetki kuralını tek bir yerde, policy'de yazdık; başkasının monitörünü açmaya çalışan biri 'yasak' değil 'bulunamadı' görüyor — tıpkı hiç var olmayan bir ID gibi, böylece sistemde ne olduğunu tahmin edemiyor. İzin verilen aralıklar da tek bir listeden geliyor: form seçenekleri, sunucu doğrulaması ve veritabanı kısıtı aynı listeye bakıyor."

**Sonraki aşama için not:**
- **Aşama 4/6 — ayar değişince durum sıfırlama (kullanıcı kararı, 2026-12-21):**
  - **Kural:** `update` handler'ında **kontrolün kendisini tanımlayan** alanlardan biri — `url`, `method`, `expected_status`, `timeout_ms` — değişirse: `status = pending`, `next_check_at = now()` (yeni ayarla ilk tick'te kontrol). Gerekçe: eski `up`/`down` sonucu artık başka bir ölçümün sonucu; eski durumla yeni sonucu karşılaştırmak sahte geçiş (yanlış "düzeldi"/"düştü" bildirimi) üretir. Örn. 5000 ms'de `down` olan monitör timeout 10000 yapılınca `up` çıkarsa bu bir "düzelme" değil, ölçüt değişikliği.
  - **Kapsam dışı:** `name`, `interval_seconds`, `is_active` neyin ölçüldüğünü değiştirmez → durum korunur. (`interval_seconds` değişince `next_check_at` için ayrı karar Aşama 4'te: yeni aralık daha kısaysa `min(next_check_at, now() + interval)`.)
  - **Hangi aşamada:** sıfırlama kuralı + testleri **Aşama 4**'te (status ve `next_check_at`'i orada yönetiyoruz); incident kısmı **Aşama 6**'da. Karşılaştırma için alanlar `update!`'ten **önce** okunur (`update!` modeli yerinde günceller).
  - **Açık incident varken ayar değişirse — karar:** açık incident **düzenleme anında kapatılır**, `resolved_at = now()`, kapanış sebebi `settings_changed`; **bildirim gönderilmez** (ne `MonitorRecovered` ne başka). Monitör `pending`'e döner; yeni ayarlarla ilk kontrol `down` çıkarsa `pending → down` **yeni** bir incident açar + `MonitorDown` gönderir, `up` çıkarsa sessiz kalır.
    - Neden: incident "bu ayarlarla ölçülen kesinti"dir; ölçüt değişince devam ettiğini ya da düzeldiğini iddia edemeyiz. Açık bırakmak (alternatif A) yeni ayarla ilk `up`'ta yanlış bir "düzeldi" bildirimi ve şişirilmiş kesinti süresi üretirdi; silmek (alternatif B) gerçek bir kesinti geçmişini yok eder (status sayfası ve uptime % bozulur). Bedeli: bir kesinti ikiye bölünmüş görünebilir (eski ayarla kapanan + yeni ayarla açılan) — dürüst olan bu.
    - Uygulama: Aşama 6 migration'ında `incidents`'a `resolution` kolonu (`recovered` | `settings_changed`, nullable, `enumeration`) + CHECK: `(resolved_at IS NULL) = (resolution IS NULL)`. Monitör güncellemesi ve incident kapatma **tek transaction**'da.
    - Aşama 6 geçiş tablosu buna göre: `up → down` ve `pending → down` incident açar + `MonitorDown`; `down → up` incident kapatır (`recovered`) + `MonitorRecovered`; `pending → up` sessiz; aynı durumun tekrarı sessiz.
  - **Yarış durumu:** düzenleme anında eski ayarlarla çalışmakta olan bir `RunCheck`, sonucunu düzenlemeden sonra yazıp `pending`'i ezebilir. Aşama 4'te job, sonucu yazarken monitörün kontrol ayarlarının job başladığındakiyle aynı olduğunu koşul olarak kontrol etmeli (ör. koşullu `UPDATE ... WHERE updated_at = <job'un okuduğu>`); farklıysa check satırını yazmaz/durumu değiştirmez. Testle doğrulanacak.
  - **Testler (plan):** Aşama 4 — dört alanın her biri `pending` + `next_check_at = now()` yapıyor, `name`/`interval_seconds`/`is_active` değişikliği durumu koruyor; Aşama 6 — açık incident ayar değişikliğinde `settings_changed` ile kapanıyor ve `notification::fake()` ile **hiç** bildirim gitmiyor, sonraki `down` yeni incident + 1 bildirim.
  - Açık soru (Aşama 6'da kullanıcıya sorulacak): monitör `is_active = false` ile duraklatılırken açık incident ne olacak?
- Aşama 4: duraklatılmış monitör yeniden etkinleştirilince `next_check_at` geçmişte kalabilir → ilk tick'te hemen kontrol edilir, sonra 2.1 kuralıyla `now() + interval`'e atlar; bu davranış testle doğrulanmalı.
- Aşama 8: `monitors/Show` şimdilik yalnızca ayarları gösteriyor; grafik/uptime/incident listesi buraya eklenecek, `MonitorPolicy::view` hazır.
- Aşama 9: public sayfada `Monitor` modeli **doğrudan prop yapılmamalı** (URL ve iç ID sızar) — özet struct.
- E4: `url` kuralı `http://localhost`, `http://127.0.0.1` kabul ediyor; SSRF koruması orada.

---

## Aşama 4 — Tek bir kontrolün çalışması (HTTP client + Job)
**Kavram:** Dışarıya giden HTTP isteği (`laravel::http::client`), timeout, hata sınıflandırma, kuyruk job'ı (`#[derive(Queueable)]` + `#[job]`), retry/backoff/timeout/unique seçimi, satır kilidiyle (`SELECT … FOR UPDATE`) yarış durumu koruması.

**Ne yaptım:**
- `src/services/check_runner.rs`: `run(&Monitor) -> CheckResult` isteği monitörün yöntemi (`GET`/`HEAD`) ve `timeout_ms`'iyle atar, süreyi `Instant` ile ölçer; dört sınıf: `Up`, `UnexpectedStatus`, `Timeout`, `ConnectionFailed`. Sınıf → check kolonları (`status_code`, `response_ms`, `ok`, `error`) eşlemesi `CheckResult` metodlarında.
- `src/jobs/run_check.rs`: `RunCheck { monitor }` job'ı. Duraklatılmış veya vadesi gelmemiş monitörü kontrol etmez; sonucu `record` ile yazar: satırı kilitler, monitör ölçüm sırasında değiştiyse sonucu atar, değişmediyse check satırı + `status`/`last_checked_at`/`next_check_at` tek transaction'da.
- `Monitor::next_check_after` (2.1 ilerleme kuralı), `Monitor::measures_like` (ölçümü tanımlayan dört alan), `Monitor::interval`.
- **Aşama 3'teki kullanıcı kararı uygulandı:** `monitors::update` — `url`/`method`/`expected_status`/`timeout_ms`'ten biri değişirse `status = pending`, `next_check_at = now()`; aralık kısalıp sıradaki kontrol `now + yeni aralık`'tan uzaksa oraya çekilir; hepsi tek transaction'da. (Incident kapatma kısmı Aşama 6'da.)

**Önemli dosyalar:**
- `src/services/check_runner.rs:26-57` — istek, ölçüm, sınıflandırma; `:37` 4xx/5xx'in `Ok` geldiği notu; `:54` timeout kolu.
- `src/jobs/run_check.rs:13-16` job ayarları ve gerekçesi, `:22-33` `handle` (`:24` vade/duraklatma koruması), `:35-84` `record` (`:43` kilit, `:50` değişiklik kontrolü, `:73` ilerleme).
- `src/models/monitor.rs:61-86` — `measures_like`, `next_check_after`, `interval`.
- `src/http/handlers/monitors.rs:84-109` — sıfırlama kuralı.
- `tests/checks.rs`, `tests/monitors.rs` (son üç test).

**Neden böyle / alternatifler:**
- Karar: "Down" kararını status karşılaştırmasıyla veriyoruz, `ensure_successful()` kullanmıyoruz. — Alternatif: `ensure_successful()` + `Error::Status`. — Neden seçmedik: `expected_status` 204/301 gibi 2xx dışı da olabilir; ayrıca 4xx/5xx'te de süreyi ve kodu kaydetmek istiyoruz.
- Karar: Süre `std::time::Instant` ile, isteğin `await`'i etrafında (gövde dahil, client gövdeyi tamponluyor). — Alternatif: client'ın süre API'si — yok (`response.rs`'te süre alanı yok). Timeout/bağlantı hatasında `response_ms = NULL`: ölçülen şey yalnızca ayarlanan sınır olurdu, grafiği (Aşama 8) yanıltır.
- Karar: Yönlendirmeler izleniyor (reqwest varsayılanı, en çok 10) ve beklenen status **son** yanıtla karşılaştırılıyor. — Alternatif: `configure_transport(redirect::Policy::none())`. — Neden seçmedik: `http://` → `https://` yönlendiren sitelerin çoğu "down" görünürdü. Bedeli: `expected_status = 301` ile yönlendirmeyi izlemek mümkün değil; gerekirse E-aşamasında monitör başına seçenek.
- Karar: `tries = 1`, backoff yok. — Alternatif: `tries = 3` + backoff. — Neden seçmedik: retry ikinci bir **ölçüm** demek, üstelik farklı bir zamanda; HTTP hedefinin hatası job hatası değil, veridir (check `ok = false` ile kaydedilir). Job yalnızca DB hatasıyla düşer; o durumda `next_check_at` ilerlemediği için bir sonraki tick monitörü yine vadeli bulur — kendiliğinden toparlanır. Gürültü azaltma (ardışık N başarısızlık) E3'te, retry'la değil.
- Karar: job `timeout = 45 sn`. — Soru: 30 sn tick'ten kısa mı? **Hayır, olamaz**: `timeout_ms` üst sınırı 30000 (Aşama 1 CHECK + form), job HTTP timeout'u + DB yazımını kapsamalı. Tick'ten uzun olması sorun değil, çünkü aynı monitörün ikinci job'ını iki şey engelliyor: `unique_for` kilidi ve `handle`'daki "vadesi gelmedi" koruması (bitmiş bir tur `next_check_at`'i ileri taşımıştır). — Alternatif: `timeout_ms` üst sınırını 25 sn'ye indirmek — Aşama 1/3 kararını ve DB kısıtını değiştirirdi, kazanç yok.
- Karar: `unique_for = 60 sn`, `unique_id = monitor.id`. — Neden: kilit, çalışan bir job'ın süresinden (45 sn) uzun olmalı ki çalışırken kopya girmesin; süre sınırı da kaybolan bir job'ın kilidi sonsuza kadar tutmasını engeller (en kötü durumda monitör ~1 dk kontrol edilmez). Uyarı: dokümana göre unique kilit **paylaşılan cache store** ister — testler `memory` kullanıyor, Aşama 5'te dev/prod için `database`/`redis` ayarlanacak.
- Karar: Job alanı `monitor: Monitor` (model), id değil. — Neden: worker modeli çalışmadan önce DB'den taze yükler; satır silinmişse job'ı çalıştırmadan siler (`queues.md` → Models in jobs). Taze yüklenen model, `record`'daki karşılaştırmanın "planlanan" hâli olur.
- Karar: Yarış koruması = transaction içinde `lock_for_update()` + "planlanan" ile kilitli satırı karşılaştırma (`measures_like` + `next_check_at` eşitliği). — Alternatif A: `UPDATE … WHERE updated_at = <okunan>` (iyimser kilit). Neden seçmedik: yalnızca ad değiştirmek de `updated_at`'i değiştirir ve geçerli bir ölçümü boşa atardı. — Alternatif B: koşulu yalnızca `UPDATE` cümlesine koymak. Neden seçmedik: check satırının INSERT'ü de aynı karara bağlı; önce kilitleyip karar vermek iki yazımı da tek koşula bağlıyor. Kilit sayesinde eşzamanlı bir düzenleme ya bizden önce commit olur (biz farkı görüp atarız) ya da bizim commit'imizi bekler (sonra sıfırlama bizim sonucumuzu ezer) — ikisi de doğru.
- Karar: `next_check_at` eşitliği de karşılaştırılıyor. — Neden: sıfırlama/aralık kısaltma ya da (kilit süresi dolmuşsa) başka bir tur takvimi zaten taşımıştır; o sonucu yazmak takvimi ikinci kez ilerletirdi. Bedeli: yalnızca aralık değişip takvim öne çekildiğinde o anki ölçüm atılır; bir sonraki tick zaten kontrol eder.
- **(Aşama 5'te değişti: kural tick ızgarasına taşındı, gerçek çalıştırmada 60 sn'lik monitör 90 sn arayla kontrol edildi — bkz. Aşama 5.)** Karar: İlerleme kuralı `planned = next_check_at + interval`; `planned + interval > now` ise `planned`, değilse `now + interval`. — Neden: AGENTS 2.1'deki "30.2 sn süren tur 60 sn'ye kaymasın" şartı: geride kalan `planned` (ör. 0.2 sn geçmişte) korunur ve bir sonraki tick'te hemen vadeli olur; ancak **koca bir aralık** kaçırılmışsa (uzun kesinti, duraklatılıp açılan monitör) `now`'dan yeniden başlanır, geri doldurma yok. — Alternatif: "`planned <= now` ise atla" — 30.2 sn'lik turda takvimi bir aralık kaydırırdı (test: `a_check_that_overran_its_interval_keeps_the_schedule`).
- Karar: Sıfırlamada `measures_like` model metodunda, job ile handler **aynı** tanımı kullanıyor. — Alternatif: handler'da form alanlarını tek tek karşılaştırmak. — Neden seçmedik: "ölçümü tanımlayan alanlar" listesi iki yerde tutulursa biri unutulur. Handler `update!`'ten önce `monitor.clone()` saklıyor çünkü `update!` modeli yerinde günceller.
- Karar: Aralık kısalınca `next_check_at = min(mevcut, now + yeni aralık)`; uzayınca dokunulmuyor. — Neden: kullanıcı 10 dk'yı 30 sn yaptığında 9 dk beklemesi beklenmez; uzatmada sıradaki kontrol eski zamanda olur, sonra yeni aralık işler.
- Karar: Timeout testi gerçek bir yerel soketle (`TcpListener::bind("127.0.0.1:0")`, `accept` edilmeyen bağlantı) + `allow_stray_requests`, monitör `timeout_ms = 100`. — Alternatif: `client::fake()` — timeout taklit **edemiyor**: `failed_connection()` `timeout = false` üretir, `ConnectionError::timed_out` `pub(super)` (`laravel-rust-client-0.4.0/src/http/client/error.rs:129-147`). Bedeli: testte tek gerçek bekleme (~100 ms); "gerçek bekleme yok" tercihi zaman atlatma içindi, burada atlatılacak bir uygulama saati yok, ağ timeout'unun kendisi test ediliyor.
- Karar: Çalışan/servis dosyası `src/services/` (AGENTS_1.2 §3); framework skill'i benzer işler için `src/actions/` öneriyor — proje dosyası önce gelir.

**Kullanılan API'ler ve doğrulama kaynağı:**
- `client::request(Method, url)`, `.timeout(span)`, `response.status()`, `Error::is_timeout()`; 4xx/5xx `Ok` döner — `http-client.md` (Timeouts, Error handling) + `laravel-rust-client-0.4.0/src/http/client.rs:133`, `client/error.rs:68`.
- `client::fake().with(..)`, `failed_connection()`, `prevent_stray_requests()`, `allow_stray_requests(..)`, `assert_sent`, `assert_nothing_sent`, `assert_sent_count` — `http-client.md` (Testing) + `client/fake.rs:97-152`.
- `#[derive(Queueable)]`, `#[job(tries, timeout, unique_for)]`, `fn unique_id`, model alanı taze yükleme, `dispatch_sync` — `queues.md` (Creating jobs, Models in jobs, Unique jobs, Retries and timeouts, Synchronous dispatching).
- `db::transaction`, `lock_for_update()` — `database.md` (Transactions), `queries.md` (Pessimistic locking) + `laravel-rust-database-0.4.0/src/db/builder.rs:660-664`.
- `update!(model { .. })` (yalnızca değişen kolonlar + `updated_at`) — `models.md` (Updating models).
- `laravel::time::Span`, `Timestamp + Span` — `laravel-rust-0.4.0/src/time.rs:25-28` (jiff yeniden ihracı).

**Karşılaşılan hatalar:**
- `E0425: cannot find type Span` → prelude `Span`'i içermiyor → `use laravel::time::{Span, Timestamp}`.
- `unused import: laravel::prelude` (`run_check.rs`) → `#[job(timeout = 45.seconds())]` içindeki süreyi makro kendisi çözüyor → import kaldırıldı.
- Clippy `needless_question_mark` (`tests/monitors.rs` yardımcı fonksiyonu `Ok(..await?)`) → doğrudan `.await` döndürüldü. `cargo fmt` farkı → `cargo fmt --all`.
- Testlerin hepsi ilk seferde geçti; korumaları kanıtlamak için 7 bilinçli bozma (mutation) denendi, hepsi en az bir testi kırdı, dosyalar geri yüklendi:
  | Bozma | Kırılan test |
  |---|---|
  | ilerleme hep `now + interval` | `next_check_at_advances_from_the_planned_time`, `a_check_that_overran_its_interval_keeps_the_schedule` |
  | ilerleme hep `planned` | `after_a_long_outage_the_schedule_restarts_from_now`, `a_resumed_monitor_is_checked_at_once_then_follows_its_interval` |
  | `measures_like` karşılaştırması yok | `a_result_measured_with_old_settings_is_discarded` |
  | `next_check_at` karşılaştırması yok | `a_result_for_a_rescheduled_or_deleted_monitor_is_discarded` |
  | handler'da sıfırlama yok | `changing_what_is_measured_resets_the_status` |
  | aralık kısaltma kuralı yok | `a_shorter_interval_brings_the_next_check_closer` |
  | vade/duraklatma koruması yok | `paused_or_not_yet_due_monitors_are_not_checked` |

**Ek — kullanıcı istekleri (2026-12-21, Aşama 4 commit'inden önce):**

*1. Timeout aralığa sığmalı: `timeout_ms ≤ interval_seconds × 1000 − 5000`.*
- **Neden (AGENTS 2.1'e bağlantı):** 2.1'in sözü "bir monitör hiçbir zaman söz verilenden geç kontrol edilmez". Bu söz yalnızca aralığın tick'in katı olmasıyla tutulmaz: kontrolün kendisi de bir sonraki kontrolün vaktinden **önce bitmeli**. 30 sn'lik bir monitörde 30 sn timeout olsaydı yavaş bir sunucuya giden istek, bir sonraki vade anına kadar sürer; o tick'te `unique_for` kilidi hâlâ tutulduğu için dispatch atlanır ve kontrol bir sonraki tick'e — yani 60. saniyeye — kayardı. 5 sn pay, kuyrukta bekleme + DB yazımı için. Kural `min(30000, aralık×1000 − 5000)` → 30 sn'de en çok **25000 ms**, 60 sn ve üstünde 30000 (mutlak üst sınır, Aşama 1'deki `monitors_timeout_ms_check`).
- **Üç katman, tek formül:** `Monitor::max_timeout_ms` + `TIMEOUT_MARGIN_MS`/`MAX_TIMEOUT_MS` sabitleri (`src/models/monitor.rs`); sunucu doğrulaması iki formda `#[validate(.., rules = Self::rules)]` → `timeout_fits_interval` (`src/http/handlers/monitors.rs`), aralık listede değilse kural eklenmez (aralığın kendi hatası yeter); form `options.max_timeout_ms`/`timeout_margin_ms` prop'larıyla seçilen aralığa göre `max` ve açıklamayı canlı günceller (`resources/js/components/MonitorForm.tsx`); DB'de yeni forward migration `2026_12_21_202502_add_timeout_fits_interval_check_to_monitors_table.rs` → `monitors_timeout_fits_interval_check CHECK (timeout_ms <= (interval_seconds * 1000 - 5000))`. Uygulamadan önce dev DB'deki tek monitörün (60 sn / 5000 ms) kurala uyduğu `psql` ile doğrulandı; `laravel migrate` → `1 migration ran.`
- Karar: Cross-field kural `rules = Self::rules` ile (`Rule::max_value(max).message(..)`). — Alternatif: handler'da `invalid!`. — Neden seçmedik: hata validation'la aynı yanıtta, diğer alan hatalarıyla birlikte geliyor; update formunda da policy'den **sonra** çalışıyor (yabancı yine 404 görür). — Alternatif: özel `ValidationRule` — tek alanı görür, aralığı göremez.
- Sınır: `#[validate(max_value(..))]` makrosu yalnızca **literal** kabul ediyor (`expected a finite numeric literal`), bu yüzden form alanında `30_000` literal kaldı; `MAX_TIMEOUT_MS` ile eşliği `the_form_offers_the_same_timeout_limits` tutuyor.
- Job timeout'u (45 sn) değişmedi: 60 sn+ monitörlerde HTTP timeout hâlâ 30 sn olabilir.
- Testler: `the_form_and_the_database_agree_on_the_timeout_margin` (30 sn/25000 hem form hem DB kabul; 30 sn/25001 ikisi de red, DB hatasında kısıt adı; 600 sn/30000 kabul), `an_edit_cannot_shrink_the_interval_below_the_timeout` (60→30 sn + 25001 ms düzenlemesi red, mesaj doğrulandı, satır değişmedi), `the_form_offers_the_same_timeout_limits` (prop'lar sabitlere eşit; aralık başına sınırlar `[25000, 30000, 30000, 30000, 30000]`).

*2. `unique_for` kilidi ne zaman açılıyor? — Crate kaynağından: **job bitince**; 60 sn yalnızca üst sınır.*
- Kuyruk yolu: kilit dispatch'te alınır ve job'a devredilir — `laravel-rust-queue-0.4.0/src/queue.rs:452-455` (`unique.lock(..)`, `owner` payload'a yazılır) + `laravel-rust-cache-0.4.0/src/cache/lock.rs:329-344` (`hand_off`: push başarılıysa kilit serbest bırakılmaz, `disarm`).
- Worker job başarılı/atlandı/model eksik olduğunda `delete` → `release_unique` — `queue/worker.rs:260-264` ve `:335-339`; kalıcı hatada da — `worker.rs:385` (`fail`). Retry'da (`release`, `worker.rs:350-355`) kilit **tutulur**. `release_unique` → `payload.rs:130-138` (`restore_lock(key, owner).release()`).
- `sync` bağlantısı (testler): `payload.rs:270-275` `lock.get(..)` = al → çalıştır → bırak (`cache/lock.rs:139-149`).
- **Tuzak:** `dispatch_sync` tekilliği tamamen atlar — `queue/dispatch.rs:343` `payload.unique = None` (doküman da söylüyor). Aşama 4'ün ilk testleri `dispatch_sync` kullandığı için kilidi **hiç sınamıyordu**; yeni testler `.dispatch()` kullanıyor.
- Kilit TTL'i gerçek saatle işler (`memory` store `clock::system_now`, fake `clock::system_timestamp` — `queue/fake.rs:900`); `app.travel` kilidi düşürmez. Bu yüzden ardışık tick testinde ikinci check'in yazılması "60 sn tutuldu" değil "job bitince açıldı" demek.
- Testler: `consecutive_ticks_each_produce_a_check` (30 sn'lik monitör, `.dispatch()` → `travel(30 sn)` → `.dispatch()`: iki check, `checked_at` farkı tam 30 sn), `a_queued_check_blocks_a_duplicate_of_the_same_monitor` (`queue::fake()`: aynı monitör iki kez → bir kayıt; başka monitör ayrıca kayıt — `unique_id` monitör başına).
- Bozma denemeleri: kural kaldırılınca → `the_form_and_the_database_agree_on_the_timeout_margin` + `an_edit_cannot_shrink_the_interval_below_the_timeout` kırıldı; `unique_id` sabit (tüm monitörler tek kilit) → `a_queued_check_blocks_..` kırıldı; `unique_for` kaldırılınca → aynı test kırıldı. **Sınır:** `consecutive_ticks_each_produce_a_check` uygulama kodu bozularak kırılamıyor — sınadığı şey framework'ün kilidi job sonunda bırakması; kanıtı yukarıdaki kaynak satırları.
- Karşılaşılan hata: bozma betiğinden sonra tam test çalıştırmasında `a_queued_check_blocks_..` "pushed 2, recorded 3" ile kırıldı → kök sebep: betik dosyayı `shutil.copy` yedeğiyle geri yüklüyordu; yedeğin mtime'ı bozulmuş derlemeden eski kaldığı için cargo yeniden derlemedi ve **kilitsiz (bozuk) binary** çalıştı → düzeltme: geri yüklenen dosyalara `touch` + yeniden derleme: 52/52. (Bozma çalıştırmalarının kendisi geçerli: her bozma yeni içerik yazdığından crate o anki kaynaktan derlendi.) Ders: betikler geri yüklemeden sonra `touch` etmeli.

**Testler:** `tests/checks.rs` (13) — `the_expected_status_marks_the_monitor_up` (GET + URL, `last_checked_at`, check satırı), `an_unexpected_status_marks_the_monitor_down` (500), `head_monitors_send_head_and_compare_their_own_expected_status` (HEAD + 204), `a_failed_connection_marks_the_monitor_down_with_the_reason`, `a_server_slower_than_the_timeout_marks_the_monitor_down`, `next_check_at_advances_from_the_planned_time`, `a_check_that_overran_its_interval_keeps_the_schedule`, `after_a_long_outage_the_schedule_restarts_from_now`, `a_resumed_monitor_is_checked_at_once_then_follows_its_interval` (`app.travel(2.days())`), `paused_or_not_yet_due_monitors_are_not_checked`, `a_result_measured_with_old_settings_is_discarded`, `a_result_for_a_rescheduled_or_deleted_monitor_is_discarded`, `an_unchanged_monitor_stores_the_result` (ad değişikliği sonucu atmıyor). Tümünde `prevent_stray_requests()` açık; job `dispatch_sync` ile çalıştırılıp DB satırı doğrulandı. `tests/monitors.rs` (+3) — `changing_what_is_measured_resets_the_status` (dört alanın her biri), `other_edits_keep_the_status_and_the_schedule` (ad/aralık/duraklatma), `a_shorter_interval_brings_the_next_check_closer`. `cargo test`: toplam 47 passed (ek isteklerden sonra 52 — yukarıdaki "Ek" bölümü).

**Bitti kontrolü:** `cargo fmt --all -- --check` ✅, `cargo clippy --all-targets -- -D warnings` ✅, `cargo test` ✅ (52/52, ek istekler dahil: checks 15, monitors 17); `npm run types:check` ✅, `npm run check` ✅, `npm run build` ✅; `laravel migrate` ✅. Bu aşamada çalışan süreç/tarayıcı adımı yok: job'ı gerçek kuyrukta ve gerçek ağda çalıştırmak Aşama 5'in bitti kontrolü.

**Sunumda:** "Bir kontrol üç soruya cevap veriyor: yanıt geldi mi, ne kadar sürdü, beklediğimiz kod mu? 500 de 'başarılı bir HTTP isteği'dir — 'down' kararını biz veriyoruz. Ve kullanıcı kontrol sürerken ayarları değiştirirse, eski ayarla ölçülmüş sonuç veritabanına yazılmıyor: satırı kilitleyip 'hâlâ aynı şeyi mi ölçüyoruz?' diye soruyoruz."

**Sonraki aşama için not:**
- Aşama 5: `RunCheck` `unique_for` kullanıyor → dispatcher ve worker **paylaşılan default cache store** ister (`.env` ve `.env.example` zaten `CACHE_STORE=database` — Aşama 5'te worker + scheduler ile doğrulanacak). Testlerde `memory` + `queue::fake()` kilit almadığı için sorun yok.
- Aşama 5: `DispatchDueChecks` yalnızca `is_active AND next_check_at <= now()` seçmeli; job bunu ayrıca koruyor (çifte güvence). Bitti kontrolündeki gerçek çalıştırma aynı zamanda check_runner'ın **gerçek ağda** (fake'siz) ilk denemesi olacak.
- Aşama 6: durum geçişi `record` içinde, kilitli satırın **eski** `status`'u ile yeni sonuç karşılaştırılarak yapılmalı (aynı transaction; kilit, iki worker'ın aynı geçişi iki kez görmesini de engeller). Incident açma/kapatma ve bildirim (`after_commit`/kuyruk) oraya eklenecek. Handler'daki sıfırlama transaction'ına açık incident'ı `settings_changed` ile kapatma eklenecek (Aşama 3 notu).
- Aşama 7: Redis publish'i `record` commit olduktan **sonra** (yalnızca `Ok(true)` döndüğünde) yapılmalı; atılan sonuç yayınlanmamalı.
- E4: SSRF koruması `check_runner::run` içinde, istekten önce (DNS çözümlemesinden sonra) olacak; timeout testi `127.0.0.1` kullanıyor → o testte koruma env ile kapatılmalı.
- **E4 — SSRF kontrolü her yönlendirme adımında (kullanıcı isteği, 2026-12-21):** check_runner yönlendirmeleri izliyor (en çok 10 adım, Aşama 4 kararı). Yalnızca ilk URL'yi kontrol etmek yetmez: `https://zararsiz.example` → `302 Location: http://169.254.169.254/latest/meta-data/` ilk kontrolden geçer ve sunucu iç adrese istek atar. Bu yüzden **her adımın hedefi** (yeni host'un DNS çözümlemesinden sonraki IP'si) aynı kurala tabi olmalı. Uygulama seçenekleri E4'te karşılaştırılacak: (a) özel `dns_resolver` (`configure_transport` ile reqwest) — çözümlenen her IP'yi bağlantı anında reddeder; her adımı ve DNS rebinding'i (kontrol ile bağlantı arasında IP değişmesi) kapsar; (b) `redirect::Policy::none()` + yönlendirmeyi elle izleyip her adımda kontrol — açık ama DNS rebinding'e karşı ayrıca IP sabitleme ister; (c) `redirect::Policy::custom` — her adımda URL'yi görür ama IP'yi görmez, tek başına yetmez. Test: ilk URL dış adres, `Location` iç adres (`127.0.0.1`, `169.254.169.254`) olan zincir reddediliyor ve check `down` + açıklayıcı hata ile kaydediliyor.

---

## Aşama 5 — Scheduler → Queue
**Kavram:** Dakika altı zamanlanmış görev (`every_thirty_seconds`), kuyruk + worker, örtüşme önleme (`without_overlapping_for`), paylaşılan cache store, tekil job (`unique_for`, Aşama 4), **tick ızgarası**.

**Ne yaptım:**
- `src/console/mod.rs`: `dispatch_due_checks` zamanlanmış callback'i — 30 sn'de bir, `name("dispatch-due-checks")`, `without_overlapping_for(1.minutes())`, `schedule.use_cache("database")`. Tick'i hesaplar, `is_active AND next_check_at < tick + 30 sn` olan monitörler için `RunCheck { monitor, tick }` dispatch eder. `src/lib.rs`: `pub mod console` (testler çağırabilsin).
- **Gerçek çalıştırmada bulunan hata düzeltildi:** vade zamanları tick ızgarasına (Unix epoch'tan 30 sn'nin katları = `schedule:run`'ın :00/:30'u) hizalandı; job hizmet ettiği tick'i taşıyor (`RunCheck.tick`). `Monitor::{TICK_SECONDS, current_tick, tick_start, due_before, is_due}`, `next_check_after(tick)`; `record(planned, tick, result)`; handler'daki aralık kısaltma `tick_start(now) + aralık`.
- Kuyruk sürücüsü `database` (`QUEUE_CONNECTION=database`, `jobs` tablosu), cache `database` (`CACHE_STORE=database`, `cache_locks`) — `.env`/`.env.example` zaten böyleydi, değişiklik yok.

**Önemli dosyalar:**
- `src/console/mod.rs:9-22` zamanlama, `:26-40` `dispatch_due_checks` (`:27` tick, `:30` vade filtresi, `:36` dispatch).
- `src/models/monitor.rs:82-133` tick ızgarası ve ilerleme kuralı.
- `src/jobs/run_check.rs:13` `tick` alanı, `:27` vade koruması, `:40` `record`, `:76` ilerleme.
- `tests/scheduling.rs`, `tests/checks.rs` (takvim testleri yeniden yazıldı).

**Neden böyle / alternatifler:**
- Karar: `DispatchDueChecks` bir **callback** (`schedule.call`), job değil. — Alternatif: `schedule.job(DispatchDueChecks)`. — Neden seçmedik: (1) tick'teki iş hafif (bir sorgu + push'lar), AGENTS 2.1 de HTTP'nin worker'da olmasını istiyor — o zaten `RunCheck`'te; (2) `without_overlapping` job'da yalnızca kuyruğa atma anını korurdu, çalışmayı değil; (3) bir kuyruk turu daha eklerdi (tick → job → worker → `RunCheck` push → worker). Callback `pub async fn` olduğu için doğrudan test ediliyor (`scheduling.md` → Testing).
- Karar: `schedule.use_cache("database")` açıkça. — Neden: her `schedule:run` ayrı bir süreç; `memory` store'daki kilit diğer süreçlerden görünmez, `without_overlapping` ve `schedule:interrupt` çalışmaz. Kurulu sürüm bunu `schedule:list`'te uyarıyla söylüyor (`laravel-rust-schedule-0.4.0/src/schedule/commands.rs:485-495`). `RunCheck`'in unique kilidi ise **varsayılan** store'u kullanıyor → `CACHE_STORE=database` da şart (dispatcher scheduler sürecinde, kilit bırakma worker sürecinde).
- Karar: `without_overlapping_for(1.minutes())`, varsayılan 24 saat değil. — Neden: çökmüş bir `schedule:run` kilidi bırakmazsa varsayılanla monitörler 24 saat kontrol edilmezdi; iş milisaniyeler sürüyor, 1 dk bol pay ve en kötü durumda ~2 tick kaybı.
- Karar: Tick içinde aynı monitörün ikinci kez kuyruğa girmesini `RunCheck` `unique_for` engelliyor; vadesi gelmiş ama hâlâ kuyrukta bekleyen job tekrar push edilmiyor (test: `only_active_monitors_that_are_due_get_queued`, ikinci tick).
- **Karar (gerçek çalıştırmadan): vadeler tick ızgarasında, job tick'i taşır.**
  - *Belirti:* ilk 2 dakikalık çalıştırmada 30 sn'lik monitörün aralıkları 30.19 / 30.19 / 30.18 / 30.31 sn, ama 60 sn'lik monitör **1 dk 30 sn** arayla kontrol edildi (20:33:01.84 → 20:34:32.67). 30 sn'lik monitörün `next_check_at`'i de son kontrolden önceye düşmüştü (20:34:46.63 < 20:35:02.86).
  - *Kök sebep:* tick'ler :00/:30'da çalışıyor, ama `next_check_at` "kontrolün bittiği an + aralık" (uzun kesintiden sonra) ya da "kayıt anı + aralık" ile hesaplanıyordu; bu değerler worker gecikmesini (~1.8 sn) içeriyor. Vade 20:34:01.84 → 20:34:00 tick'i "henüz değil" dedi → 20:34:30 tick'i aldı: **bir tick geç**. AGENTS 2.1'in "söz verilenden geç kontrol yok" sözü bozuluyordu; testler bunu görmedi çünkü test saati hep dondurulmuş "şimdi"den türetiliyordu.
  - *Düzeltme:* (1) `next_check_after(tick)`: `planned = tick_start(next_check_at) + aralık`; `planned > tick` ise o, değilse `tick + aralık`. Aralıklar 30'un katı → hizalı değer hizalı kalır; ızgara dışı eski değerler (kayıt anı, sıfırlama anı) ilk kontrolde ızgaraya çekilir. (2) Dispatcher tick'i `current_tick(now)` = **en yakın** 30 sn'ye yuvarlayarak bulur ve `next_check_at < tick + 30 sn` olanları seçer: vadesi bu tick'in penceresine düşen her monitör bu tick'te kontrol edilir; ızgara dışı bir vade (ör. yeni monitör) en fazla 30 sn **erken** kontrol edilir, asla geç değil. (3) Job'ın vade koruması ve ilerleme kuralı worker saatine değil **job'ın taşıdığı tick'e** bakar.
  - *Neden (2)'de yuvarlama:* kaynakta tekrarlar monotonik saatle "ilk çalışma + 30 sn" olarak hesaplanıyor (`commands.rs:227-237`), yani tick normalde :00/:30'dan biraz **sonra** çalışıyor; yuvarlama, saat kayması gibi bir sebeple bir an erken çalışan tick'i de doğru tick'e bağlıyor (test: `a_tick_that_fires_a_moment_early_still_serves_its_monitors`).
  - *Neden (3):* worker saatine bakan koruma, gecikmiş bir kopya job'ın bir **sonraki** vadeyi kendi penceresinde sanmasına yol açardı (12:00:00 tick'inin kopyası 12:00:31'de çalışır, vadesi 12:00:30 olan monitörü "vadeli" bulur → çift kontrol). Bozma denemesi bunu kanıtladı: koruma worker saatine çevrilince **hiçbir test kırılmadı** → `a_late_duplicate_from_an_earlier_tick_is_skipped` eklendi, artık kırılıyor.
  - Alternatif A: dispatcher "bir tick ileriye bak" (`next_check_at < now + 30 sn`), ızgarasız. — Neden seçmedik: geç kontrolü önler ama vadeler ızgara dışında kalır; monitörler tick'e göre farklı miktarlarda erken kontrol edilir ve `next_check_at` değerinin bir anlamı kalmaz. Alternatif B: `next_check_at`'i job'ın bitiş anına değil dispatch anına göre hesaplamak (ızgarasız). — Neden seçmedik: dispatch anı da tick + birkaç ms; aynı sorun küçük ölçekte sürer. Bedeli: yeni monitör ilk kontrolde en fazla 30 sn erken (kayıt anından sonraki ilk tick'te) kontrol edilir — zaten istenen "hemen kontrol et" davranışı.
- Karar: Ölçülen ~1.6–3.2 sn'lik "tick → check" gecikmesi kabul edildi. — Kaynak: `database` sürücüsünde boş kuyrukta worker `--sleep=3` (varsayılan) bekliyor (`queues.md` → Worker options). Vade ızgarada olduğu için gecikme takvimi kaydırmıyor (60 sn'lik monitör: 60.39 / 60.48 / 60.47 sn). Redis'in bloklayan alımı E1'de ölçülecek.

**Kullanılan API'ler ve doğrulama kaynağı:**
- `#[schedule::tasks]`, `schedule.call(..).name(..)`, `every_thirty_seconds()`, `without_overlapping_for(..)`, `use_cache(..)` — `scheduling.md` + `laravel-rust-schedule-0.4.0/src/schedule/{frequencies.rs:82, task.rs:126,211-232, mod.rs:159,179}`.
- Dakika altı tekrar mekanizması (monotonik saat, önceki tur sürüyorsa tick atlanır) — `schedule/commands.rs:140-240`; `schedule:work` her dakika binary'yi `schedule:run` alt süreciyle başlatır — `commands.rs:647-706`.
- `laravel schedule:list`, `laravel schedule:work`, `laravel queue:work` — CLI; worker seçenekleri — `queues.md` (Worker options).
- `queue::fake()` + `assert_pushed_where` (`job.tick` dahil), `assert_not_pushed_where`, `assert_nothing_pushed` — `queues.md` (Testing).
- `TimestampRound::new().smallest(Unit::Second).increment(30).mode(RoundMode::{Floor, HalfExpand})`, `Timestamp::round` — jiff, `laravel-rust-0.4.0/src/time.rs:25-28` yeniden ihracı.
- `app.travel_to(Timestamp)` — `testing.md` (Time travel).

**Karşılaşılan hatalar:**
- Yukarıdaki **tick kayması** (belirti → kök sebep → düzeltme orada).
- Düzeltmeden sonra 6 test kırıldı: hepsi ızgara dışı zamanlar ("şimdi − 2 sn", "şimdi + 20 sn") varsayıyordu → `travel_to` ile sabit, hizalı saatlerle yeniden yazıldı. `other_edits_keep_the_status_and_the_schedule` saate bağlı olarak arada bir kırılıyordu (yardımcı vadeyi `now + 20 sn` kuruyordu; saniyenin tick içindeki yerine göre handler onu ızgaraya çekiyordu) → yardımcı `tick_start(now) + 30 sn` yapıldı; tüm takım farklı saniyelerde 3 kez koşturuldu: 59/59.
- `E0308` (`Timestamp - Timestamp` `SignedDuration` verir, `Span` ile karşılaştırılamaz) → `assert_eq!(b, a + 30.seconds())`.
- Bekleme döngüsünde kabuk hatası: zsh'de `set -- $n` değeri ayırmadı (`integer expression expected: 8 4`) → döngü 240 sn sınırında bitti; ölçümü etkilemedi.

**Testler:** `tests/scheduling.rs` (4) — `only_active_monitors_that_are_due_get_queued` (vadeli, gecikmiş, bir sonraki tick'e ait, duraklatılmış; ikinci tick'te unique kilit kuyruktakileri atlar, `job.tick` doğrulanır), `a_tick_that_fires_a_moment_early_still_serves_its_monitors`, `nothing_is_queued_when_no_monitor_is_due`, `each_monitor_is_checked_on_every_tick_its_interval_names` (5 tick boyunca 30 sn'lik monitör her tick'te, 60 sn'lik `12:00:00, 12:01:00, 12:02:00`'de — "asla 90 sn"). `tests/checks.rs` takvim testleri yeniden: `next_check_at_advances_from_the_planned_tick`, `a_slow_check_keeps_the_schedule` (26 sn), `the_next_due_time_lands_on_the_tick_it_names` (gerçek çalıştırmadaki hatanın birebir tekrarı: vade 12:00:01.84), `after_a_long_outage_the_schedule_restarts_from_the_current_tick`, `a_check_delayed_past_its_tick_is_caught_up_at_the_next_one`, `a_resumed_monitor_is_checked_at_once_then_follows_its_interval`, `paused_or_not_yet_due_monitors_are_not_checked`, `a_late_duplicate_from_an_earlier_tick_is_skipped`, `a_tick_serves_the_due_times_in_its_window`. Bozma denemeleri (geri yüklemeden sonra `touch`'la): dispatcher'da `is_active` filtresi yok → 1 test; vade filtresi yok → 2 test; yeniden başlatma bitiş anından (eski hata) → 2 test; ızgara hizalaması yok → `the_next_due_time_lands_on_the_tick_it_names`; job koruması worker saatinden → `a_late_duplicate_..` + `consecutive_ticks_..`; dispatcher yuvarlama yerine aşağı → `a_tick_that_fires_a_moment_early_..`. `cargo test`: 60 passed, 0 failed.

**Bitti kontrolü:**
- `cargo fmt --all -- --check` ✅, `cargo clippy --all-targets -- -D warnings` ✅, `cargo test` ✅ (60/60).
- `laravel schedule:list` → `dispatch-due-checks  * * * * *  30s` (her dakika, dakika içinde 30 sn'de bir tekrar) + `inspire  0 * * * *`.
- Dev DB'ye demo kullanıcı için 30 sn'lik "Laravel (30 sn)" monitörü (id 2, `https://laravel.com`) **eklendi**; mevcut 60 sn'lik "Laravel" (id 1) de çalıştı. Gerçek ağda (fake'siz) ilk deneme.
- Düzeltmeden sonraki çalıştırma (`laravel schedule:work` + `laravel queue:work` arka planda, 20:43:44Z'den ~3.5 dk):
  ```
   m | int |          checked_at           |       gap       | code | ms
   1 |  60 | 2026-12-21 20:44:01.785251+00 |                 |  200 | 112
   1 |  60 | 2026-12-21 20:45:02.172492+00 | 00:01:00.387241 |  200 | 108
   1 |  60 | 2026-12-21 20:46:02.656313+00 | 00:01:00.483821 |  200 | 110
   1 |  60 | 2026-12-21 20:47:03.123351+00 | 00:01:00.467038 |  200 | 103
   2 |  30 | 2026-12-21 20:44:01.633504+00 |                 |  200 | 555
   2 |  30 | 2026-12-21 20:44:31.981405+00 | 00:00:30.347901 |  200 | 118
   2 |  30 | 2026-12-21 20:45:02.298126+00 | 00:00:30.316721 |  200 | 107
   2 |  30 | 2026-12-21 20:45:32.481375+00 | 00:00:30.183249 |  200 | 107
   2 |  30 | 2026-12-21 20:46:02.773183+00 | 00:00:30.291808 |  200 |  99
   2 |  30 | 2026-12-21 20:46:32.953749+00 | 00:00:30.180566 |  200 | 107
   2 |  30 | 2026-12-21 20:47:03.244182+00 | 00:00:30.290433 |  200 | 102
   2 |  30 | 2026-12-21 20:47:30.412939+00 | 00:00:27.168757 |  200 | 101
  ```
  İki monitörün `next_check_at`'i sonda `20:48:00+00` (ızgarada). `jobs` 0, `failed_jobs` 0; worker/scheduler loglarında hata/uyarı yok. Süreçler task ID ile durduruldu, geride süreç kalmadı. (Son 27.17 sn'lik aralık hatayı değil worker gecikmesindeki farkı gösteriyor: o tick'te iş 0.4 sn'de alındı, öncekinde 3.2 sn'de.)
- İlk (hatalı) çalıştırmanın satırları da dev DB'de duruyor (20:33–20:35 arası 7 check).

### Aşama 5 eki — Worker eşzamanlılığı (E1'den kısmen öne alındı, kullanıcı isteği)
**Kavram:** Kuyruk worker'ında eşzamanlılık (`queue:work --concurrency=N`), **head-of-line blocking** (önde takılan iş arkasındakileri bekletir), I/O-bound işlerin tek süreçte paralel çalışması.

**Ne yaptım:** Concurrency 1'de yanıt vermeyen bir sitenin aynı tick'teki diğer monitörleri geciktirdiğini gerçek çalıştırmayla gösterdim, `--concurrency=10` ile tekrarladım; ayarı `laravel dev`'in worker'ına koydum (`package.json:7` → `dev:queue`: `queue:work --concurrency=10`). Uygulama kodu değişmedi.

**Deney düzeni:**
- "Yanıt vermeyen site": bağlantıyı **kabul edip hiç cevap vermeyen** yerel bir Python dinleyici (`127.0.0.1:59123`; scratchpad'de, repoda değil). Doğrulama: `curl --max-time 3` → `Operation timed out after 3004 milliseconds with 0 bytes received`, dinleyici `accepted` yazdı; kapalı port (59124) ise anında reddediyor (`nc -z` → 1). Fark önemli: kapalı port check'i ms'de biter, worker'ı meşgul etmez.
- Dev DB'ye demo kullanıcı için **iki monitör eklendi**: "Askıda A (deney)" (id 3), "Askıda B (deney)" (id 4) — `http://127.0.0.1:59123/`, 30 sn, `timeout_ms = 25000` (30 sn aralığın izin verdiği üst sınır: `30000 − 5000` marj). Normal monitör: mevcut "Laravel (30 sn)" (id 2); 60 sn'lik "Laravel" (id 1) da çalıştı.
- Ölçü: `checks.checked_at` ve check'i üreten işin **tick'i**. Tick DB'de saklanmıyor; uygulamaya log eklemek yerine `jobs` tablosu deney boyunca 250 ms'de bir örneklendi (container içinde `psql … \watch 0.25`; payload: `{"data":{"monitor":2,"tick":"2026-12-21T20:57:00Z"},…}`) ve her check, aynı monitör için kendinden önce kuyrukta görülen son işin tick'iyle eşlendi. 66 iş örneklendi; aynı (monitör, tick) için iki iş yok.
- Süreçler: derlenmiş binary ile `schedule:work` (her iki tur boyunca tek scheduler) + `queue:work` (önce varsayılan concurrency 1, 20:57:12–21:02:46Z; sonra `--concurrency=10`, 21:02:53–21:07:55Z). Worker'lar SIGTERM ile durduruldu (çalışan işi bitirip çıktı).

**Sonuç — normal monitör (id 2, 30 sn):**

Concurrency 1:
```
 tick (job) | checked_at   | aralık  | gecikme (checked_at − tick)
   20:57:00 | 20:57:13.370 |       - | 13.37s   ← worker 20:57:12'de başladı
   20:57:30 | 20:58:03.525 |  50.15s | 33.53s
   20:58:30 | 20:58:56.818 |  53.29s | 26.82s   ← 20:58:00 tick'i hiç kontrol edilmedi
   20:59:00 | 20:59:47.104 |  50.29s | 47.10s
   21:00:00 | 21:00:37.237 |  50.13s | 37.24s   ← 20:59:30 atlandı
   21:01:00 | 21:01:27.496 |  50.26s | 27.50s   ← 21:00:30 atlandı
   21:01:30 | 21:02:20.786 |  53.29s | 50.79s   ← 21:02:00 atlandı
```
Concurrency 10:
```
 tick (job) | checked_at   | aralık  | gecikme
   21:02:30 | 21:02:54.057 |       - | 24.06s   ← iki worker arasındaki boşlukta kuyrukta bekledi
   21:03:00 | 21:03:03.327 |   9.27s |  3.33s
   21:03:30 | 21:03:31.256 |  27.93s |  1.26s
   21:04:00 | 21:04:02.287 |  31.03s |  2.29s
   21:04:30 | 21:04:30.315 |  28.03s |  0.32s
   21:05:00 | 21:05:01.622 |  31.31s |  1.62s
   21:05:30 | 21:05:32.374 |  30.75s |  2.37s
   21:06:00 | 21:06:00.507 |  28.13s |  0.51s
   21:06:30 | 21:06:31.415 |  30.91s |  1.42s
   21:07:00 | 21:07:02.560 |  31.14s |  2.56s
   21:07:30 | 21:07:30.481 |  27.92s |  0.48s
```

| Ölçü (normal monitör, ilk satır hariç) | concurrency 1 | concurrency 10 |
|---|---|---|
| Hizmet gören tick / beklenen | 6 / 10 | 10 / 10 (21:03:00–21:07:30 ardışık) |
| Ardışık aralık | 50.1–53.3 sn | 27.9–31.3 sn |
| Gecikme (`checked_at − tick`) | 26.8–50.8 sn (ort. 37.2) | 0.32–3.33 sn (ort. 1.6) |
| 60 sn'lik monitör (id 1) aralığı | 50.3–75.4 sn | 58.9–62.1 sn |
| Askıdaki monitörler (id 3, 4) | 7 check / 5 dk, aralık 50–53 sn | her tick, gecikme 25.2–27.4 sn (25 sn timeout + kuyruk bekleyişi) |

- Concurrency 10'da gecikme, Aşama 5'te ölçülen worker gecikmesi seviyesine (0–3 sn, `--sleep=3`) indi ve check bir sonraki tick'e **kaymadı**: her check kendi tick'inin 30 sn'lik penceresi içinde. Concurrency 1'de gecikme 30 sn'yi aştığında o monitörün sonraki tick'i kaçtı (vadesi geldi ama `unique_for` kilidi kuyruktaki işi tuttuğu için yeniden push edilmedi — beklenen, çift kontrolü önleyen davranış).
- `jobs` 0 (kalan 4 iş, scheduler'ı durdururken kuyruğa düşenlerdi; `laravel dev` doğrulamasında işlendi), `failed_jobs` 0; worker ve scheduler log'larında hata/uyarı yok. Askıdaki monitörlerin hepsi `down`, `error = 'timeout'`.

**Neden head-of-line blocking:** concurrency 1'de worker bir işi bitirmeden ötekini almaz (`laravel-rust-queue-0.4.0/src/queue/commands.rs:97` — `running.len() >= concurrency` ise yalnızca bitişi bekler). Bir tick'te iki askıdaki iş = 2 × 25 sn = 50 sn iş; tick 30 sn → kuyruk her tick biraz daha geride kalır, sıra normal monitöre ~50 sn'de bir gelir. Dispatcher `order_by(next_check_at)` ile en çok gecikmişi öne koyduğu için askıdakiler (vadeleri daha eski) normal monitörün önüne geçiyor.

**Neden böyle / alternatifler:**
- Karar: **N = 10**.
  - Eşzamanlı işler tek süreçte tokio görevleri (`commands.rs:123` `task::spawn`), iş parçacığı/süreç değil; `RunCheck` neredeyse tamamen ağ beklemesi (I/O-bound) → boşta bekleyen bir iş ucuz. Doküman da concurrency'yi I/O-bound işler için öneriyor (`queues.md` → Worker concurrency).
  - Gereken alt sınır: bir slot bir tick'te en fazla bir askıdaki check'e hizmet eder (timeout ≤ aralık − 5 sn). Normal monitörün hiç beklememesi için N > aynı tick'te askıda kalabilecek monitör sayısı olmalı. N = 10 → 9 askıdaki monitöre kadar sağlıklı monitörler kendi tick'inde kontrol edilir; sağlıklı check ~0.1 sn sürdüğü için tek boş slot bile bir tick'te yüzlercesine yeter. Demo verisinde 4 monitör var.
  - Üst sınır: DB havuzu süreç başına varsayılan **10 bağlantı** (`laravel-rust-core-0.4.0/src/config/database.rs:312`, `DB_MAX_CONNECTIONS`). Bir iş HTTP beklerken bağlantı tutmuyor — rezervasyon tek bir `UPDATE … SKIP LOCKED … RETURNING` (`laravel-rust-queue-0.4.0/src/queue/database.rs:159-173`), `record` kısa bir transaction. N = havuz boyutu olunca 10 işin hepsi aynı anda yazsa bile hiçbiri havuz için beklemez; 10'un üstüne çıkmak `DB_MAX_CONNECTIONS`'ı da artırmayı gerektirir. Postgres `max_connections` (100) içinde app + worker + scheduler havuzları rahat.
  - Alternatif: N = 3 (bu deneyin tam ihtiyacı: 2 askıda + 1 normal). — Neden seçmedik: deneye göre ayarlanmış olur; bir monitör daha askıda kalınca sorun geri gelir. Alternatif: N = 50/100. — Neden seçmedik: havuz 10'da kaldığı sürece kazanç yok, yazmalar havuzda sıraya girer; dev makinesinde gerekçesi yok. Alternatif: birden çok worker süreci. — Neden seçmedik: dev'de aynı faydayı tek süreçle veriyor; üretim ölçeklemesi E1/E6'da.
- Karar: Uygulama kodunda değişiklik yok. Eşzamanlılığın güvenliği zaten Aşama 4–5'te kuruldu: aynı monitör iki kez aynı anda çalışmaz (`unique_for` + `record`'daki satır kilidi ve `next_check_at` karşılaştırması); farklı monitörlerin işleri ortak durum paylaşmıyor. Yeni test yok — framework'ün eşzamanlılığını test etmek AGENTS kuralına aykırı, uygulama davranışı değişmedi.
- Karar: Ölçü için uygulamaya log eklemek yerine `jobs` tablosunu örnekle. — Alternatif: `RunCheck`'e `tick`/`lag_ms` alanlı log satırı. — Neden seçmedik: "aşama dışı kod ekleme" kuralı; E5 (gözlemlenebilirlik) için not düşüldü.

**Kullanılan API'ler ve doğrulama kaynağı:** `queue:work --concurrency=N` (varsayılan 1, `--sleep` varsayılan 3) — `laravel-rust-queue-0.4.0/src/queue/commands.rs:50-55,97-123` + `queues.md` (Worker concurrency); DB havuzu `DB_MAX_CONNECTIONS` varsayılan 10 — `laravel-rust-core-0.4.0/src/config/database.rs:85,312`; `schedule:work` kapanışı — `laravel-rust-schedule-0.4.0/src/schedule/commands.rs:661-690`.

**Karşılaşılan hatalar:** `pgrep -f "uptime-monitor queue:work"` worker'ın yanında onu başlatan kabuk sarmalayıcısını da eşledi → `kill: illegal pid` (iki PID tek argümanda); worker PID'i `ps` ile bulunup tek tek durduruldu. Ölçümü etkilemedi.

**`laravel dev` doğrulaması:** kısa süre çalıştırıldı → `ps`: `target/debug/uptime-monitor queue:work --concurrency=10`; `curl http://localhost:8001/up` → 200; **hiç `schedule:work`/`schedule:run` süreci yok** — `laravel dev` scheduler'ı başlatmıyor, dev'de monitörler kendiliğinden kontrol edilmiyor. Scheduler'ı dev script'ine eklemek kullanıcıya önerildi; onay beklenirken **eklenmedi**. Durduruldu; geride süreç yok, 8001/5173 boş.

**Gözlem (E6 için):** `schedule:work`'e SIGTERM gönderildikten sonra kapanması **54 sn** sürdü. Kaynak: durunca yeni `schedule:run` başlatmıyor ama çalışan alt süreci bekliyor (`schedule/commands.rs:686-688`; alt süreç `kill_on_drop`, `:701`); sinyal yalnızca üst sürece gittiği için alt `schedule:run` dakikanın sonuna kadar 30 sn tekrarını sürdürüyor.

**Sunumda (ek):** "Tek worker, cevap vermeyen bir site için 25 saniye bekledi ve sağlıklı sitemiz sırada kaldı: 30 saniyelik monitör 50 saniyede bir kontrol edildi. Worker'a aynı anda 10 iş yaptırınca sağlıklı site yine her 30 saniyede, tick'ten 1–2 saniye sonra kontrol ediliyor — bekleyen bir HTTP isteği Rust'ta neredeyse bedava."

### Aşama 5 eki 2 — `laravel dev`'e scheduler ve deney verisinin temizliği
**Kavram:** Geliştirme süreç yöneticisi (`concurrently`), üst süreç / alt süreç ayrımı, yeniden derlemenin uzun yaşayan bir sürece nasıl ulaştığı.

**Ne yaptım:**
- `package.json:8` `dev:schedule`: `cargo run --quiet -- schedule:work`, **nodemon'suz** (kullanıcı kararı). `package.json:5` `dev`: `concurrently --names server,queue,schedule,vite` (scheduler sarı önekle).
- Deney monitörleri kullanıcı izniyle silindi (aşağıda).

**Neden nodemon'suz yeni kodu kullanıyor (kaynak + gerçek çalıştırma):** `schedule:work`'ün kendisi yalnızca bir döngü; her dakika başında binary'yi **yolundan** yeni bir `schedule:run` alt süreci olarak başlatıyor (`laravel-rust-schedule-0.4.0/src/schedule/commands.rs:693-706`, `current_exe()`). Görevler ve onların kodu bu alt süreçte çalışıyor. `dev:server`/`dev:queue`'daki nodemon `cargo run` ile yeniden derleyince `target/debug/uptime-monitor` yeni bir dosyayla değiştiriliyor. Böylece bir sonraki dakikanın alt süreci yeni kodu kullanıyor; `schedule:work`'ün yeniden başlaması gerekmiyor.

Doğrulama (`laravel dev` çalışırken, görev adı geçici olarak `dispatch-due-checks-v2` yapıldı, sonra geri alındı):
```
21:21:00  schedule:work PID 30028 (00:20:13 yerel başladı), binary inode 18151991
21:21:05  src/console/mod.rs: name("dispatch-due-checks-v2")
21:21:10  rebuild bitti → binary inode 18152683 (dosya değişti)
          [schedule] dispatch-due-checks     ← 21:21:30 tick'i: alt süreç 21:21:00'da, eski binary'den başlamıştı
21:22:00  yeni alt süreç PID 30477, ebeveyn 30028
          [schedule] dispatch-due-checks-v2  ← yeni kod
          [schedule] dispatch-due-checks-v2
21:22:11  değişiklik geri alındı → 21:22:15 rebuild, inode 18153486
21:23:00  [schedule] dispatch-due-checks     ← eski ada dönüş; schedule:work hâlâ PID 30028
```
Bu sürede check'ler aksamadı: 30 sn'lik monitörün aralıkları 28.5 / 30.3 / 32.1 / 27.3 sn, 60 sn'lik monitörünkü 58.7 / 59.4 sn. Logda `error`/`fail`/`panic` yok.

**Bilinen davranışlar (kabul edildi, çözüm aranmadı):**
- Yeni kod **bir sonraki dakika başında** devreye girer (derlemeden en fazla ~60 sn sonra). O dakikanın kalan 30 sn tekrarı, eski binary'den başlamış alt süreçte çalışır.
- `schedule:work` durdurulurken, yalnızca üst süreç sinyal alırsa kapanış **~1 dk**'ya kadar sürebilir (ölçülen: 54 sn), çünkü çalışan `schedule:run`'ı bekliyor (`commands.rs:686-688`). Bu doğrulamada `laravel dev` durdurulunca her şey ~1 sn'de kapandı: durdurma tüm süreç grubuna gitti, alt süreç de sinyali aldı. Karar (kullanıcı): E6'da `stop_grace_period` ile zorla kapatma arasında seçilecek.
- `dev:schedule` nodemon'suz olduğu için `.env` değişikliği `schedule:work`'ün kendisine yeniden başlatmadan ulaşmaz. Ama her `schedule:run` yeni bir süreç olduğundan görevler `.env`'i her dakika baştan okur. Bu madde çıkarım, ölçülmedi.
- Risk (gözlemlenmedi): rebuild tam dakika başına denk gelirse ve binary o anda diskte yoksa, `spawn_run(...)?` hata döndürür (`commands.rs:678`). Bu durumda `schedule:work` çıkar ve `concurrently --kill-others` tüm `laravel dev`'i kapatır. İki rebuild'de görülmedi; görülürse `laravel dev` yeniden başlatılır.

**Silinen deney verisi** (kullanıcı izniyle, tek transaction, `ON_ERROR_STOP`):
```
 monitor_id | deleted_checks          id |       name       |           url
------------+----------------          ----+------------------+-------------------------
          3 |             18            3 | Askıda A (deney) | http://127.0.0.1:59123/
          4 |             17            4 | Askıda B (deney) | http://127.0.0.1:59123/
```
Silmeden önce: incident 0, `jobs` 0. Check'lerin hataları `timeout` ve `Connection refused (os error 61)` idi (dinleyici kapandıktan sonra). Sonrasında: monitörler 1 ve 2, check sayıları 20 / 35 (Aşama 5'in gerçek geçmişi duruyor). Ek tablolarındaki ölçümler notlarda kalıyor; ham veri silindi.

**Sunumda:** "Zamanlayıcı her 30 saniyede bir yalnızca 'kimin vakti geldi?' diye soruyor ve işi kuyruğa atıyor; HTTP isteğini worker yapıyor. İlk gerçek çalıştırmada 60 saniyelik bir monitör 90 saniyede bir kontrol edildi — çünkü 'vakit' tick'lerin arasına düşüyordu. Çözüm: her vadeyi saatin 30 saniyelik ızgarasına oturtmak; artık bir vade her zaman onu kontrol edecek tick'in ta kendisi."

**Sonraki aşama için not:**
- Aşama 6: durum geçişi `record` içinde kilitli satırın eski `status`'uyla (Aşama 4 notu geçerli). `record` artık `tick` de alıyor.
- Aşama 6: handler'daki sıfırlama `next_check_at = now` (ızgara dışı ama ≤ bir sonraki tick → o tick'te kontrol edilir, sonra ızgaraya oturur) — incident kapatma aynı transaction'a eklenecek.
- Aşama 10 / README: geliştirmede tek komut `laravel dev` (server + queue `--concurrency=10` + schedule + vite); scheduler kod değişikliğini bir sonraki dakikada alır, kapanışı ~1 dk sürebilir (bilinen davranış). Worker gecikmesi `--sleep=3`'ten.
- E1: dev worker artık `--concurrency=10` (yukarıdaki ek). E1'de kalan: `database` sürücüsünün 3 sn'lik bekleme gecikmesi vs. Redis'in bloklayan alımı; 50 monitörle iki sürücü ölçümü (concurrency 10 sabit tutularak). Tek worker bir tick'i 30 sn'den uzun sürerse `a_check_delayed_past_its_tick_is_caught_up_at_the_next_one` davranışı devreye girer — concurrency 1 deneyinde gerçekte görüldü.
- E5: `RunCheck`'e `tick` ve `checked_at − tick` alanlı yapılandırılmış log — ekteki deneyde tick'i `jobs` tablosunu örnekleyerek bulmak gerekti.
- E6: container'da scheduler: `schedule:work` her dakika binary'yi alt süreç olarak başlatıyor (`commands.rs:693-706` `current_exe`) → container'da çalışabilir görünüyor. **Ölçüldü:** SIGTERM'den sonra kapanış 54 sn (alt `schedule:run` dakikayı bitiriyor, `commands.rs:686-688`). Docker'ın varsayılan `stop_grace_period`'u 10 sn → SIGKILL alt süreci de öldürür (`kill_on_drop`), tick yarıda kesilebilir. Seçenekler: `stop_grace_period: 70s`, ya da durdurmadan önce `schedule:interrupt` (paylaşılan cache ile alt sürecin tekrarı keser). Dispatcher kısa ve idempotent olduğu (unique kilit + vade filtresi) için yarıda kesilen tick bir sonrakinde telafi edilir. **Kullanıcı kararı (2026-12-22):** ~1 dk'lık kapanış kabul edildi ve "bilinen davranış" olarak yazıldı. E6'da `stop_grace_period` (≈70 sn, tick tamamlanır) ile zorla kapatma (varsayılan 10 sn → SIGKILL, tick yarıda kalabilir) arasında karar verilecek.
- E6: `worker` servisi `queue:work --concurrency=10`; üretimde N, `DB_MAX_CONNECTIONS` ile birlikte ayarlanmalı (N > havuz → yazmalar havuzda sıraya girer). Deneyin gösterdiği kural: N > aynı tick'te askıda kalabilecek monitör sayısı.

---

## Aşama 6 — Durum geçişi, Incident ve bildirim
**Kavram:** Durum makinesi (yalnızca **geçiş** haberdir), kuyruklu Notification (mail kanalı, `log` mailer), transaction'a bağlı dispatch (commit'ten sonra gönder, rollback'te at), DB kısıtıyla korunan değişmez ("bir monitörde en fazla bir açık incident").

**Ne yaptım:**
- Migration `database/migrations/2026_12_22_080610_add_resolution_and_one_open_rule_to_incidents_table.rs`: `resolution` (`recovered` | `settings_changed` | `paused`, nullable enum); CHECK `incidents_resolution_matches_resolved_at_check` (açık ⇔ `resolution` yok); CHECK `incidents_resolved_after_started_check`; koşullu unique index `incidents_one_open_per_monitor ON incidents (monitor_id) WHERE resolved_at IS NULL` (ham SQL); `cause` `varchar(255)` → `text`.
- `src/models/incident.rs`: `IncidentResolution`, `Incident::open_for`, `close_for`, `duration`; factory'nin `resolved()` durumu artık `resolution` da yazıyor (yeni CHECK yüzünden).
- `src/jobs/run_check.rs`: `record` kilitli satırın **eski** `status`'unu (`was`) saklıyor, check + monitör güncellemesinden sonra `record_transition` çağırıyor; duraklatılmış monitörün geç gelen sonucu atılıyor.
- `src/http/handlers/monitors.rs` `update`: ölçüt değişince açık incident `settings_changed`; aktif → duraklatılmış geçişinde açık incident `paused` ile kapanıyor ve monitör `pending`'e dönüyor — ikisi de **bildirimsiz**, monitör güncellemesiyle **aynı transaction**'da.
- `src/notifications.rs` (`MonitorDown`, `MonitorRecovered`, mail kanalı), `src/mail.rs` (derived mailable'lar + `downtime` biçimlendirici), `resources/views/mail/monitor-{down,recovered}-email.html`; `User: ReceivesMail` (`src/models/user.rs`).

**Geçiş tablosu** (`src/jobs/run_check.rs:99-142`):

| Önceki → yeni | Incident | Bildirim |
|---|---|---|
| `up` → `down`, `pending` → `down` | açılır (`started_at` = check zamanı, `cause` = check hatası) | `MonitorDown` (kuyrukta) |
| `down` → `up` | kapanır, `resolution = recovered` | `MonitorRecovered` (yalnızca gerçekten bir incident kapandıysa) |
| `pending` → `up`, `up` → `up`, `down` → `down` | — | — |
| ayar değişikliği (url/method/expected_status/timeout_ms), açık incident varken | kapanır, `settings_changed`; monitör `pending` | — |
| duraklatma, açık incident varken | kapanır, `paused`; monitör `pending` | — |

**Önemli dosyalar:**
- `src/jobs/run_check.rs:56` duraklatma koruması, `:63` eski durum, `:88` geçiş çağrısı, `:99-142` `record_transition` (`:106` düşüş, `:107` "zaten açık" koruması, `:125` düzelme).
- `src/http/handlers/monitors.rs:102-129` kapanışlar.
- `src/models/incident.rs:12-17` enum, `:36-60` `open_for`/`close_for`.
- Migration (yukarıda), `src/notifications.rs`, `src/mail.rs`, `tests/incidents.rs`.

**Neden böyle / alternatifler:**
- Karar: geçiş `record`'un transaction'ında, monitör satırının `FOR UPDATE` kilidi altında, **kilitli satırın** eski durumuyla. — Alternatif: job'ın taşıdığı monitör anlık görüntüsündeki (`planned.status`) durumla karşılaştırmak. — Neden seçmedik: iki eşzamanlı iş (concurrency 10) aynı eski görüntüyü görüp aynı geçişi iki kez "görebilirdi"; kilit, ikincisini birincinin commit'ini beklemeye ve yeni durumu görmeye zorluyor.
- Karar: bildirim **transaction içinde** `notification::to(&user).queue(..)` ile. — Kaynak: `notifications.md` → Queueing ("transaction içinde queue edilen bildirim commit'ten sonra dispatch edilir, rollback'te atılır"); `mail.md` → Queueing mail. — Alternatif: commit'ten sonra elle göndermek (`record`'un dönüşünde). — Neden seçmedik: framework zaten garanti ediyor; elle yapmak geçiş bilgisini transaction dışına taşımayı gerektirirdi. Bedeli: mail kuyrukta render edilip şifreli saklanıyor, içerik kuyruğa atıldığı anın verisi (doküman da böyle diyor) — kesinti bildirimi için doğru olan bu.
- Karar: `queue`, `send` değil. — Neden: `send` sağlayıcıyı beklerdi; mail sağlayıcısı yavaşsa ya da düşükse check job'ı ve monitör satır kilidi bekler. Kuyrukta her mail ayrı bir iş, kendi retry'ı var (`RunCheck`'in `tries = 1` kararından bağımsız).
- Karar: "zaten açık incident varsa yeniden açma ve bildirim gönderme" kod kontrolü + DB'de koşullu unique index. — Neden ikisi de: `record` dışında yazan biri (seeder, ham SQL) değişmezi bozarsa (`status = up` ama açık incident) kod unique ihlaliyle job'ı düşürmek yerine mevcut incident'ı kullanır; DB ise her yazana karşı son savunma. Eşlik testleri: `an_already_open_incident_is_not_opened_twice`, `the_database_keeps_incidents_consistent`.
- Karar (kullanıcı, 2026-12-22): **duraklatmada açık incident `paused` ile kapanır**, bildirim yok, monitör `pending`. — Alternatif A: açık bırakmak (kesinti süresi duraklatmayı da içerirdi, günler sonra "düzeldi" maili). Alternatif B: `settings_changed`'i yeniden kullanmak (daha az açıklayıcı). Bedeli: duraklatmadan önce ve sonra süren bir kesinti iki incident olarak görünür. Kapsam: yalnızca açık incident kapanınca `pending`; incident'sız bir monitörün duraklatılması durumunu korur (Aşama 4 kuralı, test `other_edits_keep_the_status_and_the_schedule` değişmedi).
- Karar: `record` artık `!monitor.is_active` ise sonucu atıyor. — Neden: duraklatma incident'ı kapattıktan sonra eski ayarla uçuşta olan bir check `pending → down` görüp yeni incident açar ve mail atardı. Test: `a_check_that_finishes_after_a_pause_is_discarded`.
- Karar: `MonitorRecovered` yalnızca gerçekten bir incident kapandıysa. — Neden: Aşama 5 öncesinden kalan, incident'sız `down` satırları (dev DB'de vardı) `down → up`'ta "düzeldi" maili üretmesin; bir kesinti kaydı yoksa düzelme haberi de yok.
- Karar: `cause` → `text`. — *Belirti* (kod okurken bulundu, çalıştırmada görülmeden): `checks.error` `text`, `incidents.cause` `varchar(255)`; bağlantı hatası metni URL'yi içeriyor (URL 2048'e kadar). *Kök sebep:* iki sütun aynı metni tutuyor ama farklı tiplerle oluşturulmuştu. *Etkisi:* uzun URL'de insert hata verir → transaction geri alınır → **check de kaydedilmez**, job düşer. *Düzeltme:* aynı migration'da `table.text("cause").change()`. Test: `a_long_connection_error_is_kept_whole_as_the_cause` (2000+ karakterlik hata). Alternatif: metni 255'e kırpmak — teşhis bilgisini keserdi.
- Karar: Kilit sırası handler ve `record`'da aynı (önce monitör satırı, sonra incident) → deadlock yok. Handler'daki ilk `update!` monitör satırını kilitliyor.
- Karar: Zamanlar mailde UTC (`2026-12-22 08:13:32 UTC`). — Neden: kullanıcıların saat dilimi ayarı yok; scheduler da UTC. Mail metinleri Türkçe (arayüz dili).
  - **"UTC" ibaresi (kullanıcı isteği):** şablonlar saati `{{ started_at }}` / `{{ resolved_at }}` olarak basıyor; değerler `src/mail.rs:57-59` `utc()` ile `"%Y-%m-%d %H:%M:%S UTC"` biçiminde üretiliyor, yani ibare şablonda değil biçimlendiricide — her saat tek bir yerden geçtiği için biri unutulamıyor. Test `shows_times_in_utc` (`tests/incidents.rs`): her saat **HTML ve metin** gövdelerinde geçiyor ve her geçişi " UTC" ile bitiyor; "düzeldi" mailinde başlangıç + bitiş, "erişilemiyor" mailinde başlangıç. Bozma denemesi: `utc()`'den " UTC" silinince iki mail testi kırıldı. Gerçek çalıştırmadaki üç saat de UTC'liydi.

**Kullanılan API'ler ve doğrulama kaynağı:**
- `#[notification] impl` + `fn mail(&self, &User) -> laravel::Result<impl Mailable>`, `notification::to(..).queue(..)`, transaction'da ertelenmiş dispatch — `notifications.md` (Writing, Sending, Queueing).
- `ReceivesMail::mail_address`, `mail::Address::new(..).with_name(..)` — `notifications.md` (Notifiables).
- `#[derive(Mailable)] #[mail(subject = "{field} ...")]`, görünüm adı struct adının kebab-case'i (`MonitorDownEmail` → `mail/monitor-down-email.html`), `laravel::mail.message` düzeni + `mail.panel`/`mail.button` — `mail.md` (Writing mailables, Mail views, Mail components).
- `route!` job içinde `APP_URL` ile mutlak URL — `urls.md` (satır 26).
- `notification::fake()`, `assert_sent_times`, `assert_sent_to_where` (+ `sent.queued()`, `sent.mail()` → `Email::subject/text`), `assert_not_sent`, `assert_nothing_sent` — `notifications.md` (Testing) + `laravel-rust-notifications-0.4.0/src/mail/email.rs:117-129`.
- Schema: `alter`, `enumeration(..).nullable()`, `check(..)`, `col(..).is_null()/is_not_null()/ge(col(..))`, `text(..).change()` — `schema.md:271-288` + `laravel-rust-database-0.4.0/src/db/{builder/expr.rs:775-822, schema/blueprint.rs:227,550,1058}`; koşullu index ham SQL (`tx.query(..).statement()`), Aşama 1 notundaki gibi.
- Typed `Option` sütununda `is_null()`, tekil `update!` — `models.md:534, 1340-1395`.
- `laravel make:migration` — CLI.

**Karşılaşılan hatalar:**
- `cause` uzunluğu (yukarıda; çalıştırmadan önce yakalandı).
- `cargo fmt --check` ilk turda biçim farkı verdi (uzun koşullar, assert'ler) → `cargo fmt --all`; davranış değişikliği yok.

**Testler:** `tests/incidents.rs` (12): `a_failing_http_check_opens_an_incident_and_queues_one_alert` (`RunCheck` + `client::fake` 500 → incident + kuyruklu `MonitorDown`, render edilen mailin konusu, sebebi, UTC zamanı, `/monitors/{id}` bağlantısı), `staying_down_keeps_one_incident_and_one_alert` (3 ardışık düşüş → 1 incident, 1 bildirim), `coming_back_up_closes_the_incident_and_says_so_once` (`resolved_at` = düzelme check'i, `recovered`, "1 dk 0 sn"), `each_outage_gets_its_own_incident` (down/up/down → 2 incident, 2 + 1 bildirim), `a_first_answer_of_up_is_not_a_recovery` (`pending → up` sessiz, `pending → down` incident), `changing_what_is_measured_closes_the_incident_without_a_word` (`settings_changed`, bildirim yok, sonraki düşüş yeni incident + bildirim), `pausing_closes_the_incident_without_a_word` (`paused`, `pending`, devamda `up` sessiz), `a_check_that_finishes_after_a_pause_is_discarded`, `an_already_open_incident_is_not_opened_twice`, `a_long_connection_error_is_kept_whole_as_the_cause`, `the_database_keeps_incidents_consistent` (ikinci açık incident → `incidents_one_open_per_monitor`; birden çok kapalı ve başka monitörde açık serbest; `resolution`'sız kapanış → `incidents_resolution_matches_resolved_at_check`; başlamadan bitmiş → `incidents_resolved_after_started_check`), `downtime_reads_in_hours_minutes_and_seconds`. Saat `travel_to`/`travel(30.seconds())` ile, gerçek bekleme yok.
- **Bozma denemeleri** (her biri yedekten geri yüklendi): duraklatma koruması yok → `a_check_that_finishes_after_a_pause_is_discarded`; "zaten açık" kontrolü yok → `an_already_open_incident_is_not_opened_twice`; ayar değişince kapatma yok → `changing_what_is_measured_..`; duraklatmada `pending` yok → `pausing_closes_..`; `cause` `varchar(255)` → `a_long_connection_error_..`; `pending → down` incident açmıyor → `a_first_answer_..` + `changing_what_is_measured_..`. Altısında da en az bir test kırıldı.
- `cargo test`: **72 passed, 0 failed** (60 → 72).

**Bitti kontrolü:**
- `cargo fmt --all -- --check` ✅, `cargo clippy --all-targets -- -D warnings` ✅, `cargo test` ✅ (72/72).
- `laravel migrate` → `2026_12_22_080610_add_resolution_and_one_open_rule_to_incidents_table` çalıştı; `\d incidents`: `cause text`, `resolution varchar(255)`, `incidents_one_open_per_monitor UNIQUE, btree (monitor_id) WHERE resolved_at IS NULL`, üç CHECK.
- **Gerçek çalıştırma** (`laravel dev`: server + queue `--concurrency=10` + schedule; `MAIL_MAILER=log`): dev DB'ye demo kullanıcı için **"Yerel demo (Aşama 6)" (id 5, `http://127.0.0.1:59200/`, 30 sn, 2000 ms) eklendi**; hedef, açıp kapattığım yerel bir `python -m http.server`.
  ```
   checked_at                    | ok | sonuç
   2026-12-22 08:13:01.766278+00 | t  | 200            ← pending → up: sessiz
   2026-12-22 08:13:32.398051+00 | f  | Connection refused   ← site kapatıldı: up → down
   2026-12-22 08:14:02.591143+00 | f  | Connection refused   ← down → down: sessiz
   2026-12-22 08:14:32.783264+00 | t  | 200            ← site açıldı: down → up
   2026-12-22 08:15:02.961539+00 | t  | 200

   incident 1 | started_at 08:13:32.398051 | resolved_at 08:14:32.783264 | recovered | 00:01:00.385213
  ```
  Worker log'unda tam **2** `Mail logged` satırı (kuyruk işi `laravel.mail.deliver.v1`):
  ```
  subject="Yerel demo (Aşama 6) erişilemiyor" to="Demo <demo@example.com>"
    Sebep: the HTTP request to http://127.0.0.1:59200/ failed: Connection refused (os error 61)
    Başlangıç: 2026-12-22 08:13:32 UTC
    Monitörü aç: http://localhost:8001/monitors/5
  subject="Yerel demo (Aşama 6) yeniden erişilebilir"
    Kesinti süresi: 1 dk 0 sn
    Başlangıç: 2026-12-22 08:13:32 UTC
    Bitiş: 2026-12-22 08:14:32 UTC
  ```
  `jobs` 0, `failed_jobs` 0. Başlattığım süreçler (laravel dev, yerel site) durduruldu; 8001/5173/59200 boş.

**Sunumda:** "Bir site düştüğünde her 30 saniyede bir mail atmıyoruz: yalnızca durum değiştiğinde — düştüğünde bir, düzeldiğinde bir. Bu karar, monitörün satırını kilitleyen tek bir transaction içinde veriliyor; mail de ancak o transaction commit olunca kuyruğa çıkıyor, yani kaydedilmemiş bir kesinti için asla mail gitmiyor. Veritabanı da aynı monitörde iki açık kesinti olmasına izin vermiyor."

**Sonraki aşama için not:**
- Aşama 7: Redis publish'i `record` commit olduktan sonra, yalnızca `Ok(true)` döndüğünde (Aşama 4 notu). Yayına `status` değişikliği de girmeli ki rozet geçişte anında dönsün; geçiş bilgisi şu an `record_transition` içinde kalıyor — publish için `record`'un dönüş değerine (ör. eski/yeni durum) ihtiyaç olabilir.
- Aşama 8: incident listesi `resolution`'ı göstermeli (`recovered` = "düzeldi", `settings_changed` = "ayar değişti", `paused` = "duraklatıldı"); süre `Incident::duration(now)` ile, açıksa "devam ediyor". `incidents(monitor_id, started_at)` indeksi listeye yeter.
- Aşama 9: public sayfada `cause` **gösterilmemeli** (URL'yi içeriyor).
- Aşama 10: uçtan uca senaryoda "Yerel demo (Aşama 6)" (id 5) monitörü yerel siteyle yeniden kullanılabilir (çalışan/çalışmayan ikili).
- E3: eşik ("N ardışık başarısızlık") `record_transition`'daki `(Up | Pending, Down)` kolunu sayaçla koşullayacak; Slack kanalı `MonitorDown`/`MonitorRecovered`'a `slack` metodu + `channels(..)`.
- E5: bildirim işleri ayrı `laravel.mail.deliver.v1` işleri — `failed_jobs`'ta görünürler.

---

## Aşama 7 — Canlı dashboard (Redis pub/sub + Event Stream)
**Kavram:** Server-Sent Events (tek yönlü, uzun yaşayan HTTP yanıtı), Redis pub/sub (yayınla/abone ol, saklama yok), kullanıcıya özel akış (kanal adı oturumdaki kullanıcıdan türetilir, istemciden alınmaz), "commit'ten sonra yayınla".

**Ne yaptım:**
- `src/events/mod.rs`: `CheckCompleted` (monitor_id, status, ok, status_code, response_ms, checked_at); `publish(owner_id)`, `subscribe(&user)` → `Stream<Item = CheckCompleted>`, kanal `"{veritabanı}.monitors.user.{user_id}"`.
- `src/jobs/run_check.rs`: `record` artık `Option<CheckCompleted>` döndürüyor (`None` = sonuç atıldı); `handle` yalnızca `Some` ise ve transaction commit olduktan **sonra** publish ediyor; Redis hatası job'ı düşürmüyor, uyarı log'luyor.
- `GET /dashboard/stream` (`src/http/handlers/dashboard_stream.rs`, `Authenticate` grubunda): önce `subscribed` olayı, sonra her check bir `update` olayı (JSON).
- `Monitor.latest_check` (`#[has_one(latest_of_many = Check::checked_at)]`); dashboard bunu eager load ediyor → sayfa açılışında son süre ve zaman DB'den.
- Frontend: `@laravel/stream-react` (proje bağımlılığı, `^0.3.19`), `resources/js/hooks/useLiveMonitors.ts`, `Dashboard.tsx` (rozet + son yanıt süresi + son kontrol saati + "Canlı / yeniden deneniyor" göstergesi), `types/monitor.ts` (`LatestCheck`, `CheckCompleted`).

**Önemli dosyalar:**
- `src/events/mod.rs:17` olay, `:40` publish, `:50` subscribe, `:65-71` kanal adı.
- `src/jobs/run_check.rs:35` atılan sonuç → yayın yok, `:41` commit sonrası yayın + hata yutma, `:103` `record`'un dönüşü.
- `src/http/handlers/dashboard_stream.rs:16` `subscribed` + güncellemeler.
- `src/models/monitor.rs:52` `latest_check`, `src/http/handlers/dashboard.rs:10` eager load.
- `resources/js/hooks/useLiveMonitors.ts:13` `apply`, `:23` `merge`, `:53` yeniden bağlanma, `:62` `replace: true`, `:66` abonelikten sonra yeniden yükleme.

**Neden böyle / alternatifler:**
- Karar: **SSE**. — Alternatif: Reverb/WebSocket (E2). — Neden seçmedik (şimdilik): veri yalnızca sunucudan tarayıcıya akıyor; SSE düz HTTP, mevcut session cookie'si ve `Authenticate` middleware'iyle yetkilendiriliyor, ek sunucu/port yok. Bedeli: her açık sekme bir HTTP bağlantısı + bir Redis abonelik bağlantısı tutar.
- Karar: kanal **sunucuda**, `Authenticated<User>`'dan kuruluyor; istemci kanal/kullanıcı adı göndermiyor. — Alternatif: `?user=` gibi bir parametre. — Neden seçmedik: başkasının kanalını dinlemek parametreyi değiştirmek kadar kolay olurdu. Test: `other_users_never_see_the_check`.
- Karar: kanal adında **Postgres veritabanının adı** (`current_database()`). — Kök sebep: Redis pub/sub kanalları Redis veritabanı numarasından bağımsız, **sunucu geneli**; kullanıcı id'leri ise yalnızca bir Postgres veritabanı içinde tekil. Paralel testler (her biri kendi kopya DB'sinde, id'ler 1'den başlıyor), dev uygulaması ve aynı Redis'i paylaşan staging/prod birbirinin `monitors.user.1` mesajını görürdü. — Alternatif: `REDIS_DB` ile ayırmak — pub/sub'ı ayırmıyor; env'den elle bir önek — testlerde her teste ayrı önek gerekir. Bedeli: her publish/subscribe'da bir küçük sorgu (`SELECT current_database()`); global önbellek kullanılmadı çünkü testler aynı süreçte farklı DB'lerle koşuyor. Bunu doğrudan kanıtlayan ayrı bir test yok; olmasaydı paralel test koşusunda `other_users_never_see_the_check` / sentinel testleri rastgele kırılabilirdi.
- Karar: yayın **commit'ten sonra**, yalnızca `record` `Some` döndürünce (Aşama 4 notu). — Alternatif: transaction içinde publish. — Neden seçmedik: transaction geri alınırsa tarayıcı DB'de olmayan bir sonucu gösterirdi; ayrıca Redis'in yanıtını beklerken monitör satırı kilitli kalırdı. Test: `a_result_discarded_mid_flight_is_not_published`.
- Karar: **Redis hatası job'ı düşürmez**, `warn` log'u. — Alternatif: `?` ile hatayı yaymak. — Neden seçmedik: check zaten kaydedildi; `tries = 1` olduğu için job `failed_jobs`'a düşer ama yeniden çalıştırmak ikinci bir ölçüm olurdu. Canlı yayın bir "nezaket"; doğruluk kaynağı DB. Test: `a_redis_outage_does_not_lose_the_check` (`REDIS_URL=redis://127.0.0.1:1`).
- Karar: ilk olay `subscribed`; tarayıcı onu alınca `router.reload({ only: ['monitors'] })` yapıyor (ilk bağlanışta da, her yeniden bağlanışta da). — Kök sebep: pub/sub saklamaz; sayfa render'ı ile aboneliğin kurulması arasında ve kopukluk sırasında yayınlananlar kaybolur. Abonelik `subscribe().await` dönünce kurulmuş olduğu için (`laravel-rust-redis-0.4.0/src/redis/subscription.rs` — SUBSCRIBE onayı beklenir), `subscribed`'dan sonra yapılan DB okuması aradaki her şeyi kapsar. Bedeli: sayfa açılışında bir ek kısmi istek. Test: `the_dashboard_starts_from_each_monitors_latest_check` (`reload_only(&["monitors"])` ile aynı prop'lar).
- Karar: `subscribed` olayının verisi `"ready"`, boş değil. — Neden: SSE spesifikasyonunda verisi boş olan olay tarayıcıda dağıtılmaz.
- Karar: reload sonucu ile canlı güncelleme **`last_checked_at`'e göre birleştiriliyor** (`merge`). — Neden: reload'un sorgusu, ondan sonra gelmiş bir güncellemeden eski olabilir; düz atama rozeti bir tick boyunca geri alırdı.
- Karar: `useEventStream` + kendi yeniden bağlanma döngümüz (5 sn), `replace: true`. — Bulgu (paket kaynağı `node_modules/@laravel/stream-react/dist/index.es.js`): hook **her `error` olayında EventSource'u kapatıyor**, tarayıcının yerleşik yeniden bağlanmasını iptal ediyor; ve `replace` kapalıyken gelen her mesajı diziye ekliyor — saatlerce açık bir dashboard'da sınırsız büyür. Yeniden bağlanma URL'yi (`?attempt=n`) değiştirerek yeni bağlantı açıyor. Alternatif: ham `EventSource` — kendi yeniden bağlanması var ama plan `useEventStream` istiyor ve hook'un `</stream>` sözleşmesini de yönetiyor. Mesajlar `message` yerine `onMessage` ile işleniyor: React aynı anda gelen üç olayı tek render'da birleştirince `message` yalnızca sonuncuyu gösterirdi (gerçek çalıştırmada üç olay aynı saniyede geldi).
- Karar: başlangıç değerleri `#[has_one(latest_of_many = Check::checked_at)]` ile, tek ek sorguda. — Alternatif: ham `DISTINCT ON` sorgusu ya da `monitors`'a `last_response_ms` sütunu. — Neden seçmedik: framework ilişkisi N+1'siz ve tipli; yeni sütun aynı bilgiyi iki yerde tutardı.
- Bulgu: **job'daki model alanı kuyrukta yalnızca id olarak saklanır ve `handle`'dan önce DB'den yeniden yüklenir** (`queues.md:379`, `dispatch_sync` dahil). Yani `record`'un "monitör değişti" koruması yalnızca **HTTP isteği sürerken** yapılan değişikliği yakalar — ki asıl yarış zaten o. İlk test denemem monitörü job'dan önce değiştirdiği için kırıldı (aşağıda).

**Kullanılan API'ler ve doğrulama kaynağı:**
- `redis::default_connection()?.publish(ch, value)`, `.subscribe(ch)` → `Subscription` (`Stream<Item = Message>`), `message.json::<T>()`, 30 sn yeniden bağlanma — `redis.md` (Pub / Sub) + `laravel-rust-redis-0.4.0/src/redis/{connection.rs:209,269, subscription.rs}`.
- `EventStream::new(stream)`, `Event::new(name, data)`, `Json<T>` → `EventData`, 15 sn keep-alive, `</stream>` son olayı — `responses.md` (Event streams) + `laravel-rust-http-0.4.0/src/http/sse.rs:85,236,334`.
- `laravel::stream::{once, StreamExt}` — `responses.md` (Streamed responses: "`laravel::stream` re-exports").
- `db::query!(..).scalar::<String>()` — `database.md` (Running a select query).
- `#[has_one(latest_of_many = ..)]`, `.with(..)`, ilişkinin JSON'da alan adıyla görünmesi — `model-relationships.md:228-266, 599, 1810`.
- `task::timeout`, `task::spawn`, `task::spawn_blocking` — `laravel-rust-core-0.4.0/src/task.rs:130,204,236`.
- `AssertablePage::reload_only`, `client::fake().allow_stray_requests(..)` — inertia crate testing + `http-client.md`.
- `useEventStream(url, { eventName, replace, onMessage, onError, onComplete })` — `responses.md` + paket `index.d.ts` / kaynak.
- Test istemcisi gövdeyi sonuna kadar okur (`laravel-rust-0.4.0/src/testing/request.rs` `read_body`) → bitmeyen SSE yanıtı HTTP testinde asılı kalır; bu yüzden akış `CheckCompleted::subscribe` üzerinden doğrudan test edildi, HTTP seviyesinde yalnızca misafir yönlendirmesi; oturumlu akış `curl -N` ile gösterildi.

**Karşılaşılan hatalar:**
- *Belirti:* `a_discarded_result_is_not_published` ilk hâli: "check kaydedilmemeli" beklenirken 1 check. *Kök sebep:* monitörü job'dan **önce** değiştirmiştim; kuyruk modeli `handle`'dan önce yeniden yüklediği için job yeni ayarlarla ölçtü — sonuç doğru şekilde kaydedildi. *Düzeltme:* testi gerçek yarışa çevirdim: ilk isteği ben izin verene kadar bekleten yerel bir TCP sunucusu (`held_server`); istek uçuştayken monitör düzenleniyor, sonra yanıt veriliyor. Uykusuz ve deterministik.
- `update!(checked.clone() { .. })` → E0716 (geçici değer) → değişkeni `mut` yapıp `update!(checked { .. })`.
- `cargo fmt --check` ve `vp check` biçim farkı → `cargo fmt --all`, `vp check --fix`; davranış değişikliği yok.
- Playwright tarayıcı doğrulaması yapılamadı: Chrome kurulu değil; kurmak sistem geneli kurulum olduğu için (1.4) kurulmadı. Tarayıcı kontrolü kullanıcıya bırakıldı.

**Testler:** `tests/live_updates.rs` (6): `guests_cannot_open_the_stream` (302 → `/login`), `a_stored_check_reaches_its_owners_stream` (`RunCheck` + `client::fake` 500 → akıştaki olay DB satırıyla aynı: down, 500, aynı `checked_at`), `other_users_never_see_the_check` (sahip olayı alıyor; başka kullanıcının akışına ilk gelen sentinel), `a_result_discarded_mid_flight_is_not_published` (istek sürerken `timeout_ms` değişti → check yok, ilk gelen sentinel), `a_redis_outage_does_not_lose_the_check` (Redis yokken check kaydedildi, monitör `up`), `the_dashboard_starts_from_each_monitors_latest_check` (en yeni check'in `response_ms`'i, check'siz monitörde `null`; `reload_only(["monitors"])` aynı). Mevcut testler `record`'un yeni dönüş tipine uyarlandı (`is_some()` / `is_none()`).
- **Sentinel tekniği:** "mesaj gelmedi"yi beklemek yerine, ardından bilinen bir işaret mesajı yayınlanıp ilk gelenin o olduğu doğrulanıyor — Redis bir kanalın mesajlarını yayın sırasıyla teslim eder. `task::timeout(5 sn)` yalnızca bir hatayı asılı test yerine başarısızlığa çevirir; normal koşuda beklenmez (dosya 1,3 sn).
- **Bozma denemeleri** (her biri yedekten geri yüklendi, `diff` ile doğrulandı): kanal kullanıcıya özel değil → `other_users_never_see_the_check`; Redis hatası `?` ile yayılıyor → `a_redis_outage_..`; atılan sonuç da yayınlanıyor → `a_result_discarded_mid_flight_..`; `.with(Monitor::latest_check)` yok → `the_dashboard_starts_..`; publish transaction içinde → `a_redis_outage_..` (rollback'teki "hayalet yayın" ayrıca test edilmiyor). Beşinde de en az bir test kırıldı.
- `cargo test`: **78 passed, 0 failed** (72 → 78).

**Bitti kontrolü:**
- `cargo fmt --all -- --check` ✅, `cargo clippy --all-targets -- -D warnings` ✅, `cargo test` ✅ (78/78), `npm run types:check` ✅, `npm run check` ✅.
- Misafir: `curl -i http://localhost:8001/dashboard/stream` → `HTTP/1.1 302 Found`, `location: http://localhost:8001/login`.
- **Gerçek çalıştırma** (`laravel dev`; demo kullanıcı curl ile giriş yaptı, `curl -N` 80 sn dinledi; 40. saniyede yerel `python3 -m http.server 59200` açıldı):
  ```
  HTTP/1.1 200 OK
  content-type: text/event-stream
  cache-control: no-cache
  x-accel-buffering: no

  08:32:51 event: subscribed / data: ready
  08:33:00 update {"monitor_id":5,"status":"down","ok":false,"status_code":null,"response_ms":null,"checked_at":"2026-12-22T08:33:00.321826Z"}
  08:33:00 update {"monitor_id":1,"status":"up","ok":true,"status_code":200,"response_ms":590,...08:33:00.907933Z"}
  08:33:00 update {"monitor_id":2,"status":"up","ok":true,"status_code":200,"response_ms":622,...08:33:00.939895Z"}
  08:33:15 :            ← 15 sn keep-alive
  08:33:30 :
  08:33:31 update {"monitor_id":5,"status":"down",...08:33:31.029885Z}   ← site tam bu saniyede açılıyordu
  08:33:31 update {"monitor_id":2,"status":"up",...,"response_ms":116,...}
  08:33:46 :
  08:34:01 :
  08:34:01 update {"monitor_id":5,"status":"up","ok":true,"status_code":200,"response_ms":5,...08:34:01.235755Z}  ← down → up
  08:34:01 update {"monitor_id":1,...}  08:34:01 update {"monitor_id":2,...}
  ```
  `checks` tablosunda aynı aralıkta **8 satır = akışta 8 olay**, `checked_at`'ler mikro saniyesine kadar aynı. Incident 2 (monitör 5): `08:33:00.321826 → 08:34:01.235755`, `recovered`; log'da iki mail ("erişilemiyor", "yeniden erişilebilir"); `live update not published` uyarısı 0. Başlatılan süreçler (laravel dev, yerel site) durduruldu; 8001/5173/59200 boş.
- **Tarayıcıda (kullanıcı için):** `http://localhost:8001/login` → `demo@example.com` / `demo-pass-123` → `/dashboard`. Başlığın altında yeşil nokta + "Canlı" görünmeli; her monitör satırının sağında son yanıt süresi (ör. "110 ms") ve son kontrol saati var. Sayfayı yenilemeden 30 sn içinde saatler ilerlemeli. "Yerel demo (Aşama 6)" hedefi kapalıyken rozet "Erişilemiyor" (kırmızı) ve "yanıt yok"; terminalde `python3 -m http.server 59200 --bind 127.0.0.1` açılınca bir sonraki tick'te rozet kendiliğinden "Çalışıyor"a (yeşil) dönmeli. `laravel dev` kod değişikliğiyle yeniden başlarsa gösterge kısa süre "Bağlantı koptu, yeniden deneniyor…" (sarı) olup ~5 sn sonra "Canlı"ya dönmeli.

**Sunumda:** "Worker bir kontrolü veritabanına yazdıktan sonra Redis'e kısa bir mesaj bırakıyor; dashboard açık olan her sekme yalnızca kendi kullanıcısının kanalını dinleyen bir SSE bağlantısıyla bu mesajı anında alıyor. Redis mesajı saklamadığı için sayfa her bağlandığında durumu bir kez veritabanından tazeliyor — canlı akış hız, veritabanı doğruluk için."

**Sonraki aşama için not:**
- Aşama 8: detay sayfası `useLiveMonitors([monitor], 'monitor')` ile aynı akışı kullanabilir — hook dizi alıyor; tek monitör için küçük bir sarmalayıcı yeter. Sayfa `latest_check`'i yüklemeli; `reload({ only: ['monitor'] })` grafik/uptime prop'larını yeniden hesaplatmasın diye ayrı prop'larda tutulmalı. Grafik canlı güncellenecekse `CheckCompleted` zaten `response_ms` + `checked_at` taşıyor.
- Aşama 10: dashboard'a eklenecek 24 saat uptime %/ortalama süre, canlı olaylarla güncellenmeyecekse `subscribed` sonrası reload ile tazeleniyor; prop adları buna göre seçilmeli.
- E2: `CheckCompleted` zaten `src/events`'te; `#[derive(Event)] #[event(broadcast(private = ..))]` eklenebilir. Karşılaştırmada SSE'nin bedeli: sekme başına bir Redis abonelik bağlantısı + bir HTTP bağlantısı; `useEventStream`'in hata anında kapanması.
- E4: `/dashboard/stream` için rate limit (her yeniden bağlanma bir Redis bağlantısı açıyor; 5 sn'lik istemci beklemesi yalnızca kendi istemcimiz için garanti).
- E6: SIGTERM'de event stream'ler hemen kapanır (`deployment.md`) → istemci 5 sn sonra yeniden bağlanır ve reload yapar; deploy sırasında kayıp yok.
- Bağımsız: `npm audit` 1 orta seviye uyarı — `semver` 7.8.5, `nodemon`'un bağımlılığı (dev). Bu aşamayla ilgisiz; ayrı commit'te `npm audit fix` değerlendirilebilir.

---

### Aşama 7 eki — Oturum bitince akış 401, istemci denemeyi bırakır (kullanıcı isteği, 2026-12-22)
**Soru 1: A'nın check'i B'nin akışına gelmiyor mu?** Test zaten vardı: `other_users_never_see_the_check` (`tests/live_updates.rs:108`). A'nın monitörü kontrol ediliyor, A'nın akışına olay geliyor, B'nin akışına ilk gelen sentinel oluyor. Akış yalnızca check sonuçlarını (`CheckCompleted`) taşıdığı için "monitör güncellemesi" bu. Bozma denemesinde (kanal kullanıcıya özel değil) bu test kırılmıştı.

**Soru 2: oturum bitince sonsuz deneme var mıydı?** Evet. *Belirti* (çalışan dev'de `curl -H 'Accept: text/event-stream'`): `302 → /login`; yönlendirme izlenince `200 text/html`. *Kök sebep:* `Authenticate` yalnızca JSON bekleyen isteğe 401 döndürür (`authentication.md:388`); EventSource `text/event-stream` ister, yönlendirmeyi izler, HTML'i hatalı akış sayar. EventSource durum kodunu JavaScript'e göstermediği için istemci bunu kopan bağlantıdan ayıramıyordu ve 5 sn'de bir sonsuza kadar deniyordu. *Düzeltme:*
- `GET /dashboard/stream` `Authenticate` grubunun dışına alındı (`src/routes/web.rs`); handler `Option<Authenticated<User>>` alıyor, misafire `laravel::abort(401)` (`src/http/handlers/dashboard_stream.rs`). Kaynak: `authentication.md:323` (`Option<Authenticated<User>>`), `laravel-rust-core-0.4.0/src/error.rs:986` (`abort`).
- İstemci: bağlantı kopunca (`onError`/`onComplete`) `afterStreamDrop` (`resources/js/hooks/afterStreamDrop.ts`) aynı URL'yi bir kez `fetch` ile yokluyor (`Accept: text/event-stream`, session cookie'siyle). 401 → `signed-out`: deneme durur, gösterge kırmızı "Oturum sona erdi…", `router.visit('/login')`. Diğer her şey (200, 5xx, ağ hatası) → 5 sn sonra yeniden. Çalışan bir akışın gövdesi hemen iptal ediliyor ki yoklama ikinci bir uzun bağlantı tutmasın.
- Karar: yoklama yalnızca kopmadan sonra. — Alternatif A: her denemeden önce ayrı bir `/session` uç noktası. — Neden seçmedik: yeni bir rota ve her yeniden bağlanmada fazladan istek. Alternatif B: `EventSource` yerine tamamen `fetch` tabanlı akış (durum kodunu doğrudan görür). — Neden seçmedik: `useEventStream`'i ve `</stream>` sözleşmesini bırakmak demek. Bedeli: oturum açıkken kopmada sunucuda kısa süreli bir abonelik açılıp kapanır.
- Frontend testi için `vp test` (Vite+'ın içindeki Vitest, `vite-plus/test`; yeni bağımlılık yok) ve `npm test` script'i (`vp test run`) eklendi.

**Testler:**
- Rust (`tests/live_updates.rs`): `guests_cannot_open_the_stream` (302 bekliyordu) yerine `a_guest_gets_401_instead_of_the_login_page` (401, `location` yok) ve `a_session_that_ended_gets_401` (gerçek giriş → çıkış → çıkış yanıtının cookie'leriyle akış 401; oturum hâlâ geçerli olsaydı akış bitmeyeceği için `task::timeout(5 sn)` bunu asılı kalma yerine başarısızlığa çeviriyor). İkisi de düzeltmeden önce çalıştırıldı ve **kırmızıydı** (`expected status 401, got 302`).
- Vitest (`resources/js/hooks/afterStreamDrop.test.ts`, 4): 401 → `signed-out`; 200 → `retry` ve gövde kapatıldı; 502 ve ağ hatası → `retry`; istek EventSource gibi (`Accept`, `credentials: 'same-origin'`). Bozma: `cancel` silinince "closes the probe" kırıldı; 401 ayrımı silinince "stops when the session is gone" kırıldı.
- Hook'un kendisi (`useLiveMonitors`'un `retry`'ı → `router.visit('/login')`) bileşen testiyle sınanmıyor: projede jsdom/React Testing Library yok. Karar mantığı saf fonksiyonda test edildi; bağlantı kısmı aşağıdaki gerçek çalıştırma ve tarayıcı kontrolüyle doğrulanıyor.
- `cargo test`: **79 passed** (78 → 79: bir test değişti, bir test eklendi), `npm test`: **4 passed**.

**Gerçek çalıştırma** (çalışan `laravel dev`):
```
misafir                          → HTTP/1.1 401 Unauthorized
giriş (demo)                     → 302
oturum açıkken                   → event: subscribed / data: ready
çıkış                            → 302
eski oturum cookie'siyle akış    → HTTP/1.1 401 Unauthorized   (location yok)
```
**Tarayıcıda:** `/dashboard` açıkken başka bir sekmeden "Çıkış" yapın, sonra dashboard sekmesinde bir kopma olsun (ör. `src/` altında bir dosyayı kaydedip sunucuyu yeniden derletin). Gösterge kısa süre sarı, ardından kırmızı "Oturum sona erdi…" olmalı ve sayfa `/login`'e gitmeli. Ağ sekmesinde `/dashboard/stream?attempt=…` istekleri durmalı.

**Bilinen sınırlar** (Final'deki teknik özetin "Bilinen sınırlar" bölümüne girecek):
- **Açık her sekme bir Redis aboneliği ve bir uzun HTTP bağlantısı tutar.** `subscribe` her çağrıda ayrı bir Redis bağlantısı açıyor (`laravel-rust-redis-0.4.0/src/redis/subscription.rs`, `get_async_pubsub`); 1.000 açık sekme = sunucuda 1.000 açık HTTP bağlantısı + Redis'te 1.000 istemci bağlantısı (Redis `maxclients` varsayılanı 10.000). Aynı kullanıcının sekmeleri bağlantıyı paylaşmıyor. Ölçeklenince süreç başına tek abonelik (`psubscribe("{db}.monitors.user.*")`) + bellek içi dağıtım ya da E2'deki Reverb değerlendirilmeli.
- Pub/sub mesaj saklamaz: kopukluk sırasında yayınlananlar kaybolur; `subscribed` sonrası DB'den yeniden yükleme ile telafi ediliyor (yukarıda).
- Oturum yalnızca bağlanırken kontrol ediliyor: açık bir akış, oturum sona erse bile kopana kadar sahibinin kendi check sonuçlarını taşımaya devam eder. Başkasının verisi sızmaz; bir sonraki yeniden bağlanmada 401.
- Yeniden bağlanma 5 sn sabit, üstel geri çekilme yok; sunucu uzun süre kapalıysa her sekme 5 sn'de bir dener (E4 rate limit notu).

**Dev DB notu (kullanıcı, 2026-12-22):** kullanıcı denemek için dev DB'ye kendi sitesini bir monitör olarak ekledi. **Silinmeyecek, değiştirilmeyecek.** Gerçek çalıştırmalardaki sayımlarda (`checks`, olay sayısı) bu monitörün satırları da görünebilir; karşılaştırmalarda monitör id'sine göre filtrelenmeli.

---

## Aşama 8 — Monitor detay sayfası
**Kavram:** Zaman serisini veritabanında toplulaştırma (`date_bin` + `generate_series`, `FILTER`), indeksli aralık sorgusu ve `EXPLAIN`, sayfalama, Inertia lazy prop + partial reload, grafik.

**Ne yaptım:**
- `src/models/check.rs`: `Check::response_buckets(monitor_id, now)` → son 24 saat, saate hizalı 5 dk'lık **288 kova** (boş kovalar dahil); kova başına `checks`, `failures`, `avg_ms`, `max_ms`. `Check::uptime(monitor_id, now)` → 24 saat ve 7 gün, tek sorguda. `Uptime::new` yüzdeyi aşağı yuvarlıyor.
- `src/http/handlers/monitors.rs` `show`: `monitor` (+ `latest_check`), `chart`, `uptime`, `incidents` prop'ları; son üçü `inertia::lazy`. `incident_page`: en yeniden eskiye, sayfa başına 10, `IncidentRow` (süre sunucunun saatiyle, açıksa şimdiye kadar).
- Frontend: `recharts ^3.11.3` (proje bağımlılığı), `resources/js/components/ResponseChart.tsx` (ortalama + en yüksek çizgisi, tooltip, başarısızlık şeridi, tablo görünümü), `pages/monitors/Show.tsx` (uptime kutucukları, grafik, sayfalı kesinti listesi, canlı rozet/son kontrol), `types/monitor.ts`, `resources/css/app.css` (grafik renk değişkenleri, açık/koyu).

**Önemli dosyalar:**
- `src/models/check.rs:28` `ResponseBucket`, `:39` `Uptime`, `:64` `BUCKETS`, `:69` kova sorgusu, `:100` uptime sorgusu, `:135` aşağı yuvarlama.
- `src/http/handlers/monitors.rs:84` `show`, `:95-97` lazy prop'lar, `:163` `IncidentRow`, `:175` `incident_page`.
- `resources/js/components/ResponseChart.tsx:20` izole nokta, `:75` başarısızlık şeridi, `:104` tablo, `:140` grafik.
- `resources/js/pages/monitors/Show.tsx:67` yalnızca `incidents`'ı yükleyen sayfa linkleri, `:129` `useLiveMonitors([monitor], 'monitor')`, `:138` durum değişince `incidents` + `uptime` yeniden yükleme.

**Neden böyle / alternatifler:**
- Karar: **toplulaştırma Postgres'te**. — Alternatif: ham satırları gönderip tarayıcıda gruplamak. — Neden seçmedik: 30 sn aralıkta 24 saat = 2.880 satır (7 gün = 20.160) ağdan geçer, istemci her açılışta aynı hesabı yapar; veritabanı aynı indeks taramasıyla 288 satıra indiriyor (aşağıda `EXPLAIN`: 0,5 ms).
- Karar: kovalar **`generate_series` ile boşlar dahil** (her zaman 288). — Alternatif: yalnızca dolu kovaları döndürmek. — Neden seçmedik: grafik iki dolu kova arasındaki boşluğu düz çizgiyle birleştirirdi; "o sırada veri yok" (duraklatma, kesinti, worker kapalı) görünmez olurdu. Recharts `null`'da çizgiyi keser (`connectNulls` varsayılanı kapalı — Context7 /recharts/recharts).
- Karar: kova sınırları **saate hizalı** (`date_bin(..., first)`, `first` 5 dk'ya yuvarlanmış). — Alternatif: `now - 24h`'tan başlatmak. — Neden seçmedik: her yenilemede kova sınırları kayar, aynı veri farklı görünür. Bedeli: pencere 23 sa 55 dk + dolmakta olan son kova.
- Karar: **süreler yalnızca başarılı check'lerden** (`avg(...) FILTER (WHERE ok)`); başarısızlıklar sayılıyor. — Alternatif: tüm yanıt sürelerinin ortalaması. — Neden seçmedik: hızlı bir 500 hata sayfası ortalamayı düşürür ("site hızlandı" gibi görünür); timeout'un süresi yok. Test bunu bozma denemesiyle yakalıyor.
- Karar: **başarısız kovalar ayrı bir durum şeridinde** (kırmızı = başarısız var, yeşil = hepsi başarılı, gri = veri yok; etiketli lejant + her hücrede `title`). — Alternatif: çizgi üzerinde kırmızı nokta. — Neden seçmedik: yalnızca başarısızlık içeren kovanın ortalaması yok (`null`), yani üzerine nokta konacak yer yok — tam da en önemli kova görünmezdi. Renk tek başına anlam taşımıyor (etiket + tooltip + tablo).
- Karar: **ortalama ve en yüksek aynı ms ekseninde**, iki ayrı eksen yok; renkler dataviz referans paletinin ilk iki kategorik slotu (mavi/turuncu, açık ve koyu mod için ayrı adımlar, palet dosyasında iki modda doğrulanmış), başarısızlık için ayrılmış "critical" durum rengi. Tooltip'te kova aralığı, iki süre, kontrol ve başarısız sayısı; `<details>` içinde tablo görünümü.
- Karar: grafik kütüphanesi **Recharts**. — Alternatifler: Chart.js (canvas, imperatif API, React sarmalayıcısı gerekir), uPlot (çok küçük ve hızlı ama imperatif, tooltip/legend elle), elle SVG (bağımlılık yok ama eksen/tooltip/erişilebilirlik işi). — Neden Recharts: React bileşenleriyle bildirimsel, SVG (koyu mod CSS değişkenleriyle), `null` boşluklarını yerleşik destekliyor, 288 nokta onun için küçük. Bedeli: detay sayfasının chunk'ı **≈120 kB gzip** (`npm run build`: `Show-*.js 423 kB / 119.8 kB gzip`); kod bölme sayesinde dashboard ve diğer sayfalar etkilenmiyor.
- Karar: **uptime = başarılı check / toplam check**, aşağı yuvarlanmış (2.879/2.880 → %99,96, asla %100 değil); check yoksa `percent: null` → "Veri yok". — Sınırları: (1) check sayısına dayanır, zamana değil — monitör duraklatılmışken ya da worker kapalıyken geçen süre ne "up" ne "down" sayılır; (2) aralığı değişen monitörde kısa aralıklı dönem daha ağır basar; (3) tek bir başarısız check (ör. anlık ağ hatası) incident açmasa bile oranı düşürür. Pencereler kayan (`now - 24h`, `now - 7d`).
- Karar: `chart`, `uptime`, `incidents` **`inertia::lazy`**. — Kök sebep: canlı akış her (yeniden) abone olduğunda `router.reload({ only: ['monitor'] })` yapıyor, sayfa linkleri `only={['incidents']}`; düz prop'larla bu isteklerin her biri üç sorgunun hepsini yeniden çalıştırırdı (Inertia yanıttan süzer ama hesaplama yine yapılırdı). — Test bunu yanıt şekliyle değil, **çalışan SQL'leri dinleyerek** kanıtlıyor (`db::listen`).
- Karar: durum canlı değişince **`incidents` + `uptime` yeniden yükleniyor**, grafik yüklenmiyor. — Alternatif: her `update` olayında grafiği yeniden yüklemek ya da son kovayı istemcide güncellemek. — Neden seçmedik: durum geçişi incident açıp kapattığı için liste değişmeli; grafik 5 dk'lık kovalarla zaten yavaş değişiyor, her 30 sn'de sekme başına bir toplulaştırma sorgusu gereksiz. Sayfada "Sayfa açılışındaki veridir" yazıyor.
- Karar: sayfalama **offset (`paginate(10)`)**, sayfa düğmeleri Türkçe ("Önceki / Sayfa 1 / 2 / Sonraki"). — Alternatif: cursor sayfalama. — Neden seçmedik: bir monitörün incident sayısı küçük, "Sayfa x / y" kullanıcıya daha anlaşılır. Paginator'ın kendi `links` etiketleri İngilizce (`&laquo; Previous`), bu yüzden `prev_page_url`/`next_page_url` kullanıldı. Sıralama `started_at DESC, id DESC` (belirleyici). İndeks: `incidents(monitor_id, started_at)`.
- Karar: yeni indeks **yok**. Mevcut `checks(monitor_id, checked_at)` iki sorguda da kullanılıyor (aşağıda). `ok`'u indekse eklemek (covering index) heap erişimini azaltırdı ama bu hacimde gereksiz.

**`EXPLAIN` (dev DB, `docker compose exec postgres psql`):**
- Dev DB olduğu gibi (246 satır): `Seq Scan on checks` — bu boyutta tablo 4 sayfa, Postgres için sıralı tarama indeksli taramadan ucuz; doğru karar.
- Gerçekçi hacim: **geri alınan bir transaction içinde** 5 monitör × 7 gün × 30 sn sentetik satır (toplam 101.051), `ANALYZE`, `EXPLAIN (ANALYZE)`, `ROLLBACK` (sonrasında yine 246 satır; dev verisine dokunulmadı — tek iz: `checks_id_seq` ilerledi, sequence'lar geri alınmaz):
  ```
  Kova sorgusu:   Bitmap Index Scan on checks_monitor_id_checked_at_index (actual rows=2970)
                  Index Cond: (monitor_id = 2) AND checked_at >= now()-24h AND checked_at <= now()
                  → HashAggregate 289 → Hash Left Join generate_series · Execution Time: 0.545 ms
  Uptime sorgusu: Bitmap Index Scan on checks_monitor_id_checked_at_index (actual rows=20249)
                  Index Cond: (monitor_id = 2) AND checked_at > now()-7d ... · Execution Time: 1.910 ms
  ```

**Kullanılan API'ler ve doğrulama kaynağı:**
- `db::query!(..).select_as::<T>()` / `.select_one_as()`, `#[derive(db::FromRow)]`, `Timestamp` ↔ `timestamptz` — `database.md` (Mapping rows to structs, Dates and timestamps); `u64` bağlama `laravel-rust-database-0.4.0/src/db/value.rs:296`.
- `paginate(n)`, `Paginator::map`, JSON alanları (`data`, `current_page`, `last_page`, `total`, `prev_page_url`, `next_page_url`) — `pagination.md` + `laravel-rust-database-0.4.0/src/pagination/mod.rs:33,258,561-583`.
- `inertia::lazy(async move || ..)` ("yalnızca yanıta dahil edilince değerlendirilir") — `inertia.md` (Lazy and other props).
- `monitor.load(Monitor::latest_check)` — `model-relationships.md:788-858`.
- `AssertablePage::reload_only`, `first`, `scope`, `etc` — `inertia.md` (Testing pages).
- `db::listen` — `database.md` (Listening for queries); uygulamanın kendi veritabanı yöneticisine kaydoluyor (`laravel-rust-database-0.4.0/src/db.rs:621`, `manager()`), yani her test uygulamasına özel.
- `TimestampRound` ile 5 dk'ya yuvarlama — Aşama 5'teki `tick_round` ile aynı API (`laravel::time`).
- Recharts 3.11: `LineChart responsive`, `Line connectNulls` (varsayılan kapalı), `Tooltip content` (`TooltipContentProps`) — Context7 `/recharts/recharts` + `npm view recharts` (peer: React 19 destekli).

**Karşılaşılan hatalar:**
- `pair[1].starts_at - pair[0].starts_at == 5.minutes()` → E0308 (`SignedDuration` vs `Span`) → `pair[0].starts_at + 5.minutes()` ile karşılaştırma.
- Testte `30.days()` → panik: "operations on `jiff::Timestamp` don't support calendar units" — *kök sebep:* gün bir takvim birimi (yaz saati geçişlerinde 23/25 saat olabilir), `Timestamp` yalnızca saat ve altını kabul eder → `(30 * 24).hours()`. (Kod tarafında da `7 * 24` saat kullanılıyor.)
- Gerçek çalıştırmada `X-Inertia` isteği boş döndü → `409 Conflict` + `x-inertia-version`: asset sürümü gönderilmemişti → başlık eklendi. Uygulama hatası değil.
- `cargo fmt` / `vp check --fix` biçim düzeltmeleri; davranış değişikliği yok.
- `partial_reloads_..` testinin ilk hâli yalnızca prop'un yanıtta olmadığını kontrol ediyordu; Inertia eager prop'u da partial reload'da süzdüğü için `lazy`'yi silmek testi kırmazdı → çalışan SQL'leri dinleyen kontrol eklendi.

**Testler:** `tests/monitor_details.rs` (7):
- `the_chart_averages_healthy_responses_in_five_minute_buckets` — 288 kova, ilk/son kova zamanı, 5 dk adım; karışık kova (2 başarılı + 1 başarısız → 3/1, ort 200, max 300; başarısızın yanıt süresi ortalamaya girmiyor), yalnızca timeout içeren kova (`avg/max = None`), boş kova, pencere dışındaki ve başka monitörün check'i dahil değil.
- `uptime_is_the_share_of_passing_checks_per_window` — 24 saat 3/4 = %75, 7 gün 7/8 = %87,5, sınırlar (tam 24 saat/7 gün önce dahil değil), check'siz monitör `None`.
- `uptime_rounds_down_so_a_failure_never_shows_as_100` — 2879/2880 → 99,96; 99999/100000 → 99,99.
- `the_page_shows_the_chart_uptime_and_incidents_newest_first` — `assert_inertia`: bileşen, `monitor.latest_check`, 288 kova, `uptime.day`, incident sırası, açık incident'ın süresi şimdiye kadar (10 dk 50 sn) ve `resolution: null`, `settings_changed` 30 dk.
- `incidents_page_by_ten` — 11 incident → 10 + 1, ikinci sayfadaki en eskisi.
- `partial_reloads_skip_the_other_props` — `reload_only(["monitor"])` ve `["incidents"]`: diğer prop'lar yanıtta yok **ve** sorguları çalışmadı (`db::listen`).
- `another_user_sees_nothing_of_the_monitor` — 404 ve yanıtta incident'ın `cause`'u yok.
- **Bozma denemeleri** (her biri yedekten geri yüklendi, `diff` temiz): ortalamaya başarısızlar dahil → chart testi; boş kovalar düştü (`LEFT JOIN` → `JOIN`) → chart + page testleri; yüzde en yakına yuvarlandı → yuvarlama testi; `chart` eager → partial reload testi; incident'lar eskiden yeniye → page + sayfalama testleri. Beşinde de en az bir test kırıldı.
- `cargo test`: **86 passed, 0 failed** (79 → 86). `npm test`: 4 passed.

**Bitti kontrolü:**
- `cargo fmt --all -- --check` ✅, `cargo clippy --all-targets -- -D warnings` ✅, `cargo test` ✅ (86/86), `npm run types:check` ✅, `npm run check` ✅, `npm run build` ✅, `npm test` ✅.
- Yukarıdaki `EXPLAIN`: indeks iki sorguda da kullanılıyor.
- **Gerçek çalıştırma** (kullanıcının açık `laravel dev`'i, `localhost:8001`; bu oturumda başlatılmadı, durdurulmadı — 12:00:26'da güncel kodla yeniden derlenmişti): demo kullanıcı curl ile giriş yaptı, `X-Inertia` ile prop'lar:
  ```
  /monitors/2  Laravel (30 sn)  up   chart 288 kova (18 dolu, 09:05 → 09:00 UTC)  uptime gün 94/94 %100
               son kovalar: 08:50 10 check ort 134 max 193 · 08:55 10 check ort 198 max 491 · 09:00 3 check ort 422
  /monitors/5  Yerel demo       down uptime 54 kontrolde 4 başarılı → %7,4   incidents 3:
               08:34:31 açık (1615 sn) · 08:33:00 recovered 60 sn · 08:13:32 recovered 60 sn
  partial reload (X-Inertia-Partial-Data: monitor) → yalnızca ['monitor']
  intruder GET /monitors/5 → 404      misafir GET /monitors/5 → 302 /login
  ```
- **Tarayıcıda (kullanıcı için):** `http://localhost:8001/login` → `demo@example.com` / `demo-pass-123` → dashboard'da "Yerel demo (Aşama 6)"ya tıklayın (`/monitors/5`). Görülmesi gerekenler: üstte iki kutucuk ("Uptime · son 24 saat" ≈ %7, "son 7 gün"); "Yanıt süresi · son 24 saat" grafiğinde mavi (ortalama) ve turuncu (en yüksek) çizgiler, solda boşluk (monitör o saatlerde yoktu); altındaki şeritte kırmızı hücreler (başarısız kontrollü kovalar), yeşil ve gri hücreler; grafiğin üzerinde gezinince kova aralığı ve değerler; "Tablo olarak göster"; "Kesintiler (3)" listesinde en üstte kırmızı "Devam ediyor". Terminalde `python3 -m http.server 59200 --bind 127.0.0.1` açın: 30 sn içinde rozet sayfa yenilenmeden "Çalışıyor"a dönmeli, kesinti satırı "Düzeldi" olmalı ve 24 saatlik uptime artmalı (grafik sayfa yenilenince güncellenir). `/monitors/1` ("Laravel") sayfasında kesinti yok: "Kesinti kaydı yok." Koyu modda (macOS koyu görünüm) çizgiler daha açık tonlarda olmalı.
- Playwright ile ekran görüntüsü alınmadı (Aşama 7'deki gibi Chrome kurulu değil; sistem geneli kurulum gerektiriyor). Görsel kontrol kullanıcıya bırakıldı.

**Sunumda:** "Grafik için 2.880 satırı tarayıcıya göndermiyoruz: Postgres aynı indeksle son 24 saati 5 dakikalık 288 kovaya indiriyor, veri olmayan kovaları da boş bırakıyor ki grafik bir kesintiyi düz çizgiyle örtmesin. Canlı akış sayfanın yalnızca 'monitor' kısmını tazeliyor; grafik ve uptime tembel prop oldukları için o isteklerde hiç hesaplanmıyor — testte çalışan SQL'leri dinleyerek bunu kanıtlıyoruz."

**Sonraki aşama için not:**
- Aşama 9 (status sayfası): `Uptime::new` ve günlük çubuklar için `Check::response_buckets`'a benzer bir **günlük** toplulaştırma (`date_bin('1 day')` ya da `date_trunc('day')`, UTC) gerekecek; `checks(monitor_id, checked_at)` yeter. Public prop'larda `cause`, `url`, `error`, `latest_check` **olmamalı** — `monitor` modelini doğrudan prop yapmak yerine ayrı bir serileştirme yapısı kullanılmalı (`latest_check` artık `error` alanıyla URL'yi de taşıyor).
- Aşama 10 (dashboard): `Check::uptime` tek monitör için; dashboard'da N+1 olmaması için aynı `FILTER` sorgusu `monitor_id = ANY(...)`/`GROUP BY monitor_id` ile çok monitörlü hâle getirilmeli, ortalama süre de aynı geçişte (`avg(response_ms) FILTER (WHERE ok AND checked_at > day_ago)`). `Uptime::new` yeniden kullanılabilir.
- E4: veri saklama (30 gün) 7 günlük uptime'ı etkilemez; ama 90 günlük status çubukları için `daily_uptime` özeti şart (plan zaten öyle).
- Bağımsız: `npm audit` hâlâ yalnızca eski `semver` uyarısı (recharts yeni uyarı getirmedi).

---

## Aşama 9 — Herkese açık status sayfası
**Kavram:** Kimlik doğrulama gerektirmeyen public rota, veri sızıntısını önleme (alan alan serileştirme), kısa süreli cache + açık geçersizleştirme, rate limit; çoka-çok ilişki (join row) ve kuralın DB'de bileşik foreign key ile tutulması.

**Ne yaptım:**
- Migration'lar: `status_pages` (user_id, slug unique varchar(64), title, is_public, timestamptz) + slug biçim CHECK'i; `status_page_monitor` (status_page_id, monitor_id, **user_id**, position) + iki bileşik FK + ertelenmiş `UNIQUE (status_page_id, position)`; `monitors(id, user_id)` unique (FK hedefi).
- `src/models/status_page.rs`: `StatusPage` modeli (`belongs_to_many` + `StatusPageMonitor` join row), `is_valid_slug`, `unique_slug_from`, `sync_monitors`, `monitor_ids`; `PublicStatusPage::find` (3 sorgu: sayfa, monitörler + açık incident, 90 günlük günlük uptime); `StatusPagePolicy`; `StatusPageFactory`.
- Handler'lar: `status_pages.rs` (yönetim: index/create/store/edit/update/destroy; `show` yok), `public_status_pages.rs` (`GET /status/{slug}`).
- Rotalar: `/status/{slug}` misafire açık + `Throttle::per_minute(60).bucket("status-page")`; `resource!(status_pages)` `Authenticate` içinde.
- Frontend: `pages/status/Show.tsx` (kendi sade düzeni, giriş linki yok), `pages/status-pages/{Index,Create,Edit}.tsx`, `components/StatusPageForm.tsx` (sıralı seçim: ↑ ↓ Çıkar / + Ekle), `components/UptimeBars.tsx` (90 çubuk, lejant, tablo görünümü), `types/status-page.ts`, `AppLayout`'a "Durum sayfaları" linki, CSS'e `--status-warning`.
- `Uptime`'a `Deserialize` eklendi (cache JSON'dan geri okuyor).

**Önemli dosyalar:**
- `database/migrations/2026_12_22_090908_create_status_page_monitor_table.rs:8` `monitors(id, user_id)` unique, `:21` ve `:25` bileşik FK'ler, `:37` ertelenmiş sıra kısıtı; `..._090900_create_status_pages_table.rs:15` FK hedefi, alttaki slug CHECK'i.
- `src/models/status_page.rs:33` join row, `:45` `CACHE_SECONDS`, `:49` `is_valid_slug`, `:60` slug üretimi, `:96` `sync_monitors`, `:120` `PublicStatusPage`, `:141` `PublicState`, `:177` `find`, `:204` duraklatılmış → `paused`, `:224` günlük toplulaştırma, `:269` policy.
- `src/http/handlers/public_status_pages.rs:12` biçim kontrolü, `:17` `cache::remember`, `:23` bulunamayan = hata (cache'lenmez).
- `src/http/handlers/status_pages.rs:23/:39` slug kuralları, `:148` ve `:158` `cache::forget`, `:183` `ensure_owned`, `:201` `ValidSlug`.
- `src/routes/web.rs:22-23` public rota + throttle, `:31` yönetim kaynağı.

**Neden böyle / alternatifler:**
- Karar: **public prop'u alan alan kuran ayrı yapı** (`PublicStatusPage` → `PublicMonitor { name, state, outage_since, days }`). — Alternatif: `Monitor` modelini ya da `#[serde(skip)]` ile süzülmüş hâlini göndermek. — Neden seçmedik: modele yarın eklenecek bir kolon (ör. bir token) otomatik olarak public sayfaya düşerdi; burada **izin listesi** var, sızıntı için birinin bilerek alan eklemesi gerekir. Test, `scope(..)`'u `.etc()` olmadan kullanıyor: listede olmayan herhangi bir anahtar testi kırar (bozma denemesiyle doğrulandı). Gösterilmeyenler: URL (iç altyapı/host adı), check hata mesajı ve incident `cause`'u (URL'yi ve bağlantı ayrıntısını içeriyor — Aşama 6 notu), iç ID'ler (sıralı; yönetim uçlarını tahmin ettirir), aralık/timeout ayarları.
- Karar: duraklatılmış monitör **`paused`** gösterilir. — Kök sebep: duraklatmada açık incident yoksa `status` son değerinde (`up`) kalıyor; ziyaretçiye "Çalışıyor" demek ölçmediğimiz bir şeyi iddia etmek olurdu.
- Karar: "açık incident var mı" yerine **`outage_since`** (açık incident'ın başlangıcı). — Bilgi aynı (null değilse var), ziyaretçi için daha kullanışlı; başlangıç zamanı altyapı sızdırmıyor.
- Karar: **"yalnızca kendi monitörün" kuralı iki katmanda**. Formda `ensure_owned` (tek `COUNT` sorgusu, hata `monitor_ids` alanına); DB'de pivot'taki `user_id` ile iki bileşik FK: `(status_page_id, user_id) → status_pages(id, user_id)` ve `(monitor_id, user_id) → monitors(id, user_id)` — iki sahip farklıysa satır **hangi kod yazarsa yazsın** reddedilir. — Alternatifler: `each(exists(Monitor::id, filter = ...))` (öğe başına bir sorgu ve oturumdaki kullanıcıyı filtreye vermek için `rules` hook'u gerekirdi), DB'de trigger (çalışır ama şemada görünmez, test etmesi zor). — Bedeli: pivot'ta tekrar eden `user_id` ve iki ek unique index.
- Karar: sıra kısıtı **`DEFERRABLE INITIALLY DEFERRED`**. — Kök sebep: `sync` satırları tek tek günceller; iki monitörün yer değiştirmesinde ara adımda iki satır aynı `position`'da olur → anında kontrol edilen unique hata verirdi. Ertelenmiş kısıt commit'te kontrol edilir (`sync` `db::transaction` içinde). Şema builder ertelenmiş unique üretmediği için ham SQL. Test: `reordering_swaps_positions_in_one_save`.
- Karar: public rota **modeli bağlamıyor**, slug'ı `Params<String>` ile alıyor. — Alternatif: `/status/{status_page:slug}` route-model binding. — Neden seçmedik: binding her istekte (cache'ten önce) DB'ye giderdi; cache'in amacı yoğun public sayfanın DB'ye gitmemesi. Biçimi bozuk slug cache'e ve DB'ye hiç ulaşmadan 404.
- Karar: **cache 30 sn (bir tick)**, `cache::remember`; **yalnızca bulunan sayfa** cache'lenir. — Neden 30 sn: sayfadaki hiçbir şey bir tick'ten sık değişemez. Neden bulunamayan cache'lenmez: `remember` hata döndüren closure'ı saklamıyor (docs/cache "Retrieve and store"); uydurma slug'lar cache'i doldurmaz (`database` store'da her biri bir satır olurdu). Bulunamayan istekleri rate limit sınırlıyor.
- Karar: güncelleme ve silmede **`cache::forget`**. — Alternatif: yalnızca TTL'ye güvenmek. — Neden seçmedik: sahibi sayfayı gizlediğinde 30 sn daha herkese açık kalırdı. Monitör adı/durumu değişince TTL yeterli (en fazla 30 sn eski; sayfada "en fazla 30 sn gecikmeli" yazıyor). Slug değişince eski anahtar silinir.
- Karar: rate limit **IP başına 60/dk, kendi bucket'ı**. — Gerekçe: giriş gerektirmeyen sayfa en kolay yük bindirilen sayfa; cache isabetlerini değil isabetsizlikleri (ve uydurma slug taramasını) sınırlamak için. Token bucket: 60'ı hızla harcayan istemci saniyede bir istek geri kazanır. Ayrı bucket, başka throttle'larla sayacı paylaşmamak için.
- Karar: **90 gün, UTC günleri, ham `checks`'ten** tek sorguda (sayfadaki tüm monitörler × 90 gün, `generate_series` ile boş günler dahil). — Gerçekçi hacimde (aşağıda) 167 ms → cache'in somut gerekçesi. Alternatif: `daily_uptime` özet tablosu — E4'ün işi (30 günlük saklama gelince 90 günlük çubuklar için zorunlu). Gün sınırı UTC: zamanlama kuralı UTC ve ziyaretçilerin saat dilimi farklı; sayfada "Çubuklar UTC günleridir" yazıyor.
- Karar: çubuk renkleri **durum renkleri**: %100 iyi (yeşil), %99 ve üstü uyarı (sarı), %99 altı kritik (kırmızı), check yok = "Veri yok" (gri). Dataviz referans paletinin sabit status adımları; sarı açık yüzeyde 3:1'in altında, bu yüzden renk tek başına anlam taşımıyor: her çubukta `title` (gün, %, başarılı/toplam), etiketli lejant, `<details>` tablo görünümü, monitör satırında yazılı durum rozeti. Yüzde `Uptime::new` ile aşağı yuvarlanmış (bir başarısızlık asla %100 görünmez); toplam % de istemcide aynı kuralla.
- Karar: slug **isteğe bağlı**; boşsa başlıktan (`title.ascii().slug()`, "Demo Şirket Durumu" → `demo-sirket-durumu`), alınmışsa `-2`, `-3`… — Bilinen sınır: iki eşzamanlı oluşturma aynı üretilmiş slug'ı seçerse ikincisi unique ihlaliyle 500 alır (nadir, veri bozulmaz). Biçim kuralı üç yerde aynı: `StatusPage::is_valid_slug`, form kuralı `ValidSlug` (aynı fonksiyonu çağırır), DB CHECK `^[a-z0-9]+(-[a-z0-9]+)*$` + uzunluk; eşlik testi 14 örnekle üçünü karşılaştırıyor. `#[transform(lowercase)]` ile "Acme-Status" → `acme-status`.
- Karar: yönetimde **`show` yok**; liste, düzenleme formu ve public sayfanın kendisi yeterli. Başkasının sayfası 404 (`deny_as_not_found`, MonitorPolicy ile aynı gerekçe).

**Bilinen sınırlar:**
- **Gün sınırı UTC.** Çubuklar UTC günleridir (`(checked_at AT TIME ZONE 'UTC')::date`); Türkiye'den (UTC+3) bakan biri için "bir gün" 03:00'te başlar, yani yerel 00:00-03:00 arasındaki bir kesinti önceki günün çubuğunda görünür. Sayfada açıkça yazıyor: lejantın altında "Çubuklar UTC günleridir", tablo başlığı "Gün (UTC)", tooltip tarihleri UTC'ye göre biçimleniyor (`timeZone: 'UTC'`), yani tarayıcının saat dilimi tarihi kaydırmıyor. Alternatif (sayfa sahibine saat dilimi seçtirmek) cache anahtarına ve E4'teki özet tablosuna saat dilimi eklemeyi gerektirir; MVP'de yapılmadı.
- 90 günlük çubuklar ham `checks`'ten; E4'teki temizlikten sonra özet tablosu şart (aşağıda not).
- Cache süresince (≤30 sn) monitör adı/durumu eski görünebilir; gizleme/silme/slug değişikliği ise anında.
- Üretilmiş slug'da yarış: iki eşzamanlı oluşturma aynı slug'ı seçerse biri 500 alır.

**Gerçekçi hacimde günlük toplulaştırma (`EXPLAIN ANALYZE`, geri alınan transaction):** 3 monitör × 90 gün × 30 sn = **777.600** sentetik satır, `ANALYZE`, sorgu, `ROLLBACK` (öncesi/sonrası 433 satır; tek iz `checks_id_seq`).
```
Parallel Seq Scan on checks c (rows=259344 × 3 loops) → HashAggregate → 270 satır (3 × 90)
Planning Time: 0.459 ms · Execution Time: 167.049 ms
```
Burada sıralı tarama doğru seçim: sentetik tabloda sayfadaki monitörler satırların ~%100'ü. Gerçekte başka monitörler de varsa planlayıcı `checks(monitor_id, checked_at)` indeksine geçer (Aşama 8'de gösterildi). Her iki durumda da istek başına yüzlerce ms → 30 sn cache ile bu sorgu dakikada en fazla 2 kez çalışır.

**Kullanılan API'ler ve doğrulama kaynağı:**
- `Throttle::per_minute(n).bucket(..)`, `TooManyAttempts`, `with_ip`, `x-ratelimit-*` — `rate-limiting.md`.
- `cache::remember(&str, ttl, closure)` (hata cache'lenmez), `cache::forget(&str)` — `cache.md` + imza `laravel-rust-cache-0.4.0/src/cache.rs:467,494` (anahtar `&str`, `String` değil).
- `#[belongs_to_many]`, `#[join_row(table = ..)]`, `joined!`, `sync` (join row değerleriyle, var olan satırları da günceller) — `model-relationships.md:167-260, 982-1070, 1074-1135, 1291-1331`; `joined` = `laravel::model::joined` (`laravel-rust-database-0.4.0/src/model/mod.rs:101`).
- `with_count` + `.count()` — `model-relationships.md:706`.
- `table.foreign([..]).references(tablo, [..]).cascade_on_delete()`, `table.unique([..])`, `table.primary([..])` — `laravel-rust-database-0.4.0/src/db/schema/blueprint.rs:495-541,1339`.
- `db::table(..).filter(col(..)).order_by(col(..).asc()).pluck(..)` — `queries.md:38-105`.
- `Params<String>` — `routing.md:202`; `laravel::abort(404)` → `Error` — `laravel-rust-core-0.4.0/src/error.rs:986`.
- `Str::ascii`, `Str::slug`, `take` — `strings.md` ("A slug keeps accented letters… call `ascii` first").
- `#[transform(lowercase)]`, `unique(.., ignore = route)`, `invalid!`, `bail`/`max_items`/`distinct` — `validation.md:225-246, 1347-1416, 884-920, 1793-1814`.
- `civil::Date` ↔ Postgres `date` (FromRow) — `database.md` "Dates and timestamps"; `MonitorStatus` (derive `Enum`) metin kolonundan çözülüyor — `database.md:552`.

**Karşılaşılan hatalar:**
- `max_items(MAX_MONITORS)` → derleme hatası "expected `max_items(10)`" → *kök sebep:* doğrulama makrosu yalnızca literal kabul ediyor → `max_items(50)`, sabitin yanına "eşleşir" yorumu.
- `cache::remember(String, ..)` / `forget(String)` → E0308 → imza `&str` → `&StatusPage::cache_key(..)`.
- `destroy`'da `page.delete()` sonrası `page.slug` → E0382 (delete `self`'i tüketiyor) → anahtar silmeden önce hesaplanıyor.
- Artımlı derlemede **rustc ICE** ("unstable fingerprints for evaluate_obligation") → derleyicinin önerdiği `cargo clean -p uptime-monitor` → temiz derleme geçti. Kod hatası değil; bedeli bir tam yeniden derleme (paket adı bağımlılıklarla da eşleştiği için 3,3 GiB silindi).
- İlk test koşusunda 3 test "page file yok" ile düştü → framework `assert_inertia().component(..)` için `resources/js/pages/..tsx` dosyasının varlığını da kontrol ediyor → sayfalar yazılınca geçti.
- `cargo fmt` / `vp check --fix` biçim düzeltmeleri; davranış değişikliği yok.

**Testler:** `tests/status_pages.rs` (16):
- `a_guest_sees_names_and_states_but_no_internals` — misafir 200; yanıtta URL/hata/cause yok (`assert_dont_see`); `.etc()`'siz scope ile prop anahtarları tam liste; sayfa sırası (ad/ID değil); `up`/`down` + `outage_since`/`paused`; 90 gün; bugünün çubuğu.
- `daily_bars_count_checks_per_utc_day_and_keep_empty_days` — UTC gün sınırları (00:00:00 ve 23:59:59), ilk gün dahil/öncesi hariç, boş gün `percent: None`, başka monitörün ve sayfada olmayan monitörün check'leri sayılmıyor, `pending`.
- `private_unknown_and_malformed_slugs_are_not_found` — kapalı sayfa 404 ve başlığı yanıtta yok; bilinmeyen ve bozuk slug 404.
- `a_second_visit_within_the_ttl_runs_no_queries` — ikinci ziyarette **hiç SQL çalışmıyor** (`db::listen`); ad değişikliği 29 sn'de görünmüyor, 31 sn'de görünüyor.
- `unpublishing_takes_effect_at_once` — cache'li sayfa gizlenince hemen 404.
- `the_public_page_is_rate_limited_per_visitor` — 60 istek, 61. `429` + `TooManyAttempts`; başka IP etkilenmiyor; 2 sn sonra yeniden izin.
- `the_owner_creates_a_page_with_monitors_in_order`, `reordering_swaps_positions_in_one_save`, `another_users_monitor_cannot_be_added` (başkasının ve var olmayan monitör → `assert_invalid(["monitor_ids"])`, hiçbir şey yazılmadı), `form_rules_reject_bad_slugs_duplicates_and_repeats`, `another_user_gets_not_found_for_every_action`, `the_owner_deletes_a_page_and_it_leaves_at_once` (pivot cascade, monitör kalıyor, cache temiz), `guests_cannot_manage_pages`, `the_policy_hides_other_users_pages` (policy doğrudan).
- DB eşlik: `the_database_keeps_monitors_on_their_owners_pages` (ham INSERT, iki sahip varyantı da FK ile reddedildi), `the_slug_rule_is_the_same_in_code_and_database` (14 örnek: kod = DB).
- **Bozma denemeleri** (her biri yedekten geri yüklendi, `diff` temiz): TTL 0 → cache testi; public monitöre fazladan alan → no-internals testi; `ensure_owned` atlandı → sahiplik testi (DB FK 500'e dönüşüyor, form hatası değil); güncellemede `forget` yok → unpublish testi; `paused` eşlemesi kaldırıldı → no-internals testi; `LEFT JOIN` → `JOIN` (boş günler düştü) → iki test. Altısında da en az bir test kırıldı.
- `cargo test`: **102 passed, 0 failed** (86 → 102). `npm test`: 4 passed.

**Bitti kontrolü:**
- `cargo fmt --all -- --check` ✅, `cargo clippy --all-targets -- -D warnings` ✅, `cargo test` ✅ (102/102), `npm run types:check` ✅, `npm run check` ✅, `npm run build` ✅ (public sayfa chunk'ı `Show-*.js 5.5 kB / 2.0 kB gzip` — Recharts'ı çekmiyor), `npm test` ✅.
- `laravel migrate`: 2 migration; `\d status_pages` / `\d status_page_monitor` ile kısıtlar gösterildi (bileşik FK'ler, `DEFERRABLE` unique, slug CHECK).
- **Gerçek çalıştırma** (kullanıcının açık `laravel dev`'i, `localhost:8001`, 12:16:43'te yeni kodla yeniden derlenmişti; bu oturumda başlatılmadı/durdurulmadı), curl:
  ```
  demo: POST /status-pages {"title":"Demo Şirket Durumu","slug":"","is_public":"on","monitor_ids":["2","5","1"]}
        → 302 /status-pages; liste: slug demo-sirket-durumu, 3 monitör; pivot position 0,1,2 = 2,5,1
  intruder: aynı istek monitor 5 ile → 302 geri + errors.monitor_ids "Yalnızca kendi monitörlerinizi ekleyebilirsiniz."
  misafir GET /status/demo-sirket-durumu → 200, x-ratelimit-limit: 60, remaining: 59
        HTML'de: 127.0.0.1:59200 0, laravel.com 0, "id" 0, "cause" 0, "error" 0 ("url" 1 = Inertia'nın kendi sayfa adresi)
        Laravel (30 sn) up · Yerel demo (Aşama 6) down outage_since 08:34:31 bugün 4/88 → %4,54 · Laravel up
        anahtarlar: days, name, outage_since, state
  cache: 09:18:41 → generated_at 09:18:28 · 09:18:51 → 09:18:28 · 09:19:16 → 09:19:16 (yenilendi)
        cache tablosu: status-page:demo-sirket-durumu, expiration 09:19:46 (30 sn), 15 kB
  GET /status/yok-boyle-sayfa → 404
  ```
- **Tarayıcıda (kullanıcı için):** giriş yapmadan (ör. gizli pencerede) `http://localhost:8001/status/demo-sirket-durumu` aç. Görülmesi gerekenler: başlık "Demo Şirket Durumu"; kırmızı "1 sistemde kesinti var" şeridi (yerel demo sunucusu kapalıyken); üç satır bu sırayla: "Laravel (30 sn)" yeşil "Çalışıyor", "Yerel demo (Aşama 6)" kırmızı "Kesinti var" + "Kesinti … itibarıyla sürüyor", "Laravel"; her birinde 90 çubuk — çoğu gri ("Veri yok"), sağda son 1-2 gün renkli; çubuğun üzerinde gezinince gün, % ve başarılı/toplam; altta lejant ve "Tablo olarak göster". Sayfada hiçbir URL yok. Giriş yapmış hâlde üst menüden "Durum sayfaları" (`/status-pages`): sayfayı düzenle, monitörleri ↑ ↓ ile sırala, "Herkese açık"ı kaldırıp kaydet → public adres hemen 404. Terminalde `python3 -m http.server 59200 --bind 127.0.0.1` açarsan en geç ~1 dk içinde (30 sn tick + 30 sn cache) şerit yeşile döner.
- Playwright ile ekran görüntüsü alınmadı (Chrome kurulu değil; sistem geneli kurulum gerektiriyor). Görsel kontrol kullanıcıya bırakıldı.

**Sunumda:** "Status sayfası giriş istemiyor, bu yüzden üç savunması var: ziyaretçiye giden veri izin listesiyle alan alan kuruluyor — URL, hata mesajı, iç ID'ler hiç serileştirilmiyor; sayfa 30 saniye cache'leniyor ve testte ikinci ziyarette tek SQL çalışmadığını gösteriyoruz; IP başına dakikada 60 istek sınırı var. 'Yalnızca kendi monitörünü ekleyebilirsin' kuralını formun yanında veritabanı da bileşik foreign key ile tutuyor."

**Sonraki aşama için not:**
- Aşama 10 (dashboard özeti): `PublicStatusPage::daily_uptime`'daki "sayfadaki tüm monitörler tek sorguda" kalıbı dashboard'a uyar: `monitor_id IN (SELECT id FROM monitors WHERE user_id = ..)` + `GROUP BY monitor_id`, `count(*) FILTER (WHERE ok AND checked_at > day_ago)` ve `avg(response_ms) FILTER (WHERE ok ...)`; `Uptime::new` yeniden kullanılır. Uçtan uca senaryoda status sayfası `demo-sirket-durumu` hazır (dev DB, demo kullanıcı, id 1).
- **E4 (veri saklama) — zorunlu:** 90 günlük çubuklar şu an ham `checks`'ten okunuyor (777k satırda 167 ms). Check temizliği (30 günden eski satırlar) geldikten sonra çubuklar **günlük özet tablosundan (`daily_uptime`) okunmalı**; aksi hâlde 31-90. günler "Veri yok" olur. Özet tablosu `(monitor_id, date)` birincil anahtarlı (UTC günü, `checks`, `ok`); temizlik görevi silmeden önce o günleri özete yazar. `PublicStatusPage::daily_uptime` tamamlanmış günleri özetten, bugünü (ve henüz özetlenmemiş günleri) ham `checks`'ten okur. Test: zaman yolculuğuyla temizlik sonrası 90 günlük çubukların değişmediği.
- E4 (rate limit): monitör oluşturma ve stream için ayrı bucket'lar; `Throttle` misafirde IP'ye, girişlide kullanıcıya göre sayıyor.
- **E6 (Coolify/Traefik) — zorunlu:** proxy arkasında uygulama her isteği Traefik'in IP'sinden görür (`request.ip()` = proxy adresi; framework `X-Forwarded-For`'u güvenilir proxy'den gelmedikçe yok sayıyor — `middleware.md` "Trusting proxies"). Sonuç: status sayfasının IP başına 60/dk sınırı **tüm ziyaretçiler için tek bir ortak sayaç** olur — bir kişi herkesi 429'a sokar. `src/app.rs`'te `middleware.trust_proxies([...])` ile Traefik'in Docker ağı (ör. Coolify ağının CIDR'i; bilinmiyorsa `"*"`, ama önde ayrıca CDN varsa tüm proxy ağları listelenmeli) ayarlanmalı, değer env'den (`TRUSTED_PROXIES`) okunmalı. **Test edilmeli:** güvenilir proxy IP'sinden gelen ve farklı `X-Forwarded-For` taşıyan iki istemcinin ayrı sayaçları olduğu (biri 429 alırken diğeri 200); güvenilmeyen bir kaynaktan gelen sahte `X-Forwarded-For`'un yok sayıldığı (sayaç yine kaynak IP'ye yazılır). Deploy sonrası gerçek ortamda da iki farklı ağdan `x-ratelimit-remaining` başlıklarının bağımsız düştüğü gösterilmeli.
- E6 (cache): cache store üretimde `database`; public sayfa isabeti yine tek bir `cache` satırı okuması. `CACHE_STORE=redis`'e geçmek (E1 ile birlikte) bu okumayı Postgres'ten alır.

---

## Aşama 10 — MVP kapanışı
**Kavram:** Uçtan uca doğrulama; N+1 sorgu önleme (tek sorguda tüm monitörlerin özeti); aynı tanımın iki ekranda tutarlı kalması.

**Ne yaptım:**
- `Check::day_summaries(user_id, now)`: kullanıcının **tüm** monitörleri için son 24 saatin uptime'ı (`Uptime::new`, aşağı yuvarlama) ve yalnızca başarılı check'lerin ortalama süresi, **tek sorguda** (`monitors LEFT JOIN checks … GROUP BY m.id`). Son 24 saatte check'i olmayan monitör de dönüyor ("veri yok").
- Dashboard: `summaries` prop'u (`inertia::lazy`, monitör ID'sine göre), satırda "%99,96 · ort. 134 ms · 24 sa" (`DayStats`); herhangi bir monitörün durumu canlı değişince yalnızca `summaries` yeniden yükleniyor.
- Uçtan uca senaryo gerçek sunucuda (aşağıda). README'ye MVP bölümü (özellikler, gereksinimler, kurulum, testler, adresler).
- Aşama 9 notlarına kullanıcı istekleri eklendi: E6 trusted proxies (+ test), E4 özet tablosu, UTC gün sınırı "Bilinen sınırlar" altında; çubuk tooltip'ine "(UTC)".

**Önemli dosyalar:**
- `src/models/check.rs:57` `DaySummary`, `:142` `day_summaries`, `:151` pencere (`> now-24h AND <= now`, `:118` `uptime`'ın `day` penceresiyle aynı).
- `src/http/handlers/dashboard.rs:22` lazy `summaries`.
- `resources/js/pages/Dashboard.tsx:41` `DayStats`, `:74` durum değişince `summaries` reload, `:117` satırdaki kullanım.
- `tests/dashboard.rs`, `README.md`.

**Neden böyle / alternatifler:**
- Karar: **tek `GROUP BY` sorgusu**. — Alternatif: monitör başına `Check::uptime` + ortalama sorgusu (N+1). — Neden seçmedik: 20 monitörlük dashboard 40 ek sorgu olurdu; test, 1 ve 8 monitörlü iki kullanıcıda dashboard'un **aynı sayıda** SQL çalıştırdığını doğruluyor (bozma denemesinde döngülü sürüm bu testi kırdı).
- Karar: `FROM monitors LEFT JOIN checks`, `checks`'ten başlamak değil. — Neden: check'i olmayan monitör de sonuçta olsun (frontend'de eksik anahtarı ayrıca ele almak gerekmesin); `count(c.id)` boş join'de 0 sayıyor (`count(*)` 1 sayardı).
- Karar: **pencere ve yuvarlama detay sayfasıyla aynı**; ortak bir fonksiyona çıkarmak yerine eşlik testi (`the_summary_agrees_with_the_detail_pages_uptime`). — Alternatif: `Check::uptime`'ı çok monitörlü yapıp detay sayfasında da kullanmak. — Neden seçmedik: detay sorgusu 7 günü de aynı geçişte sayıyor; dashboard'a gereksiz 7 günlük tarama eklenirdi. İki sorgu, bir test.
- Karar: `summaries` **lazy**; canlı akışın her (yeniden) aboneliğindeki `reload({ only: ['monitors'] })` özet sorgusunu çalıştırmaz (test SQL'leri dinleyerek doğruluyor). Özet **yalnızca durum değişince** yenileniyor. — Alternatif: her check olayında yenilemek. — Neden seçmedik: 30 sn aralıklı N monitör = dakikada 2N istek/sekme; 24 saatlik oran tek check'le çok az oynar. Bedeli: aynı durumda geçen saatler boyunca ortalama süre sayfa yenilenene kadar eski kalır.
- **Kayan 24 saat ≠ UTC günü** (gerçek çalıştırmada görüldü): "Laravel (30 sn)" dashboard'da 147 check, status sayfasının bugünkü çubuğunda 107 — aradaki 40 check dünkü (21 Aralık) çubukta. Hata değil, iki farklı tanım: dashboard ve detay sayfası "son 24 saat" (kayan), status sayfası "takvim günü (UTC)". Arayüzde her ikisi de etiketli ("24 sa", "UTC günleri").

**`EXPLAIN ANALYZE` (geri alınan transaction, 5 monitör × 7 gün × 30 sn = 100.800 sentetik satır):** `Seq Scan on checks` (pencere satırların ~%15'i; bu oranda sıralı tarama doğru seçim) · **Execution Time: 6.627 ms**. Öncesi/sonrası 492 satır.

**Kullanılan API'ler ve doğrulama kaynağı:** Bu aşamada yeni framework API'si yok: `db::query!(..).select_as()`, `#[derive(db::FromRow)]`, `inertia::lazy`, `db::listen`, `reload_only`, `missing` — hepsi Aşama 8'de doğrulandı. `HashMap<u64, _>` JSON'da string anahtarlı nesne olarak serileşiyor (serde_json; test `summaries.{id}` yoluyla okuyor). `laravel key:generate --help`: `.env`'e yazar, `--show` yazmadan basar (README için).

**Karşılaşılan hatalar:**
- Testte `equals(format!(..), ..)` / `missing(format!(..))` → E0308 (`&str` bekleniyor) → `&format!(..)`.
- Senaryodaki arka plan görevi "exit code 144" ile bitti → benim `kill`'im (SIGTERM, 128+16); beklenen.

**Testler:** `tests/dashboard.rs` (4): `the_dashboard_shows_each_monitors_last_24_hours` (4 check/3 başarılı → %75, ort 200 — başarısızın süresi hariç, tam 24 saat önceki hariç; check'siz monitör `percent: null`, `avg_ms: null`; başka kullanıcının monitörü yok), `the_summary_agrees_with_the_detail_pages_uptime`, `the_dashboard_runs_the_same_queries_for_one_monitor_or_many`, `the_live_reload_of_monitors_skips_the_summary_query`.
- **Bozma denemeleri** (geri yüklendi, `diff` temiz): monitör başına döngü (N+1) → sorgu sayısı testi; ortalamaya başarısızlar dahil → ilk test; `summaries` eager → reload testi. Üçü de hedeflediği testi kırdı.
- `cargo test`: **106 passed, 0 failed** (102 → 106). `npm test`: 4 passed.

**Uçtan uca senaryo (gerçek sunucu: kullanıcının açık `laravel dev`'i — sunucu, `queue:work --concurrency=10`, `schedule:work`; 12:26'da güncel kodla yeniden derlenmişti; bu oturumda başlatılmadı/durdurulmadı):** iki monitör: **"Laravel (30 sn)"** (id 2, `https://laravel.com`, çalışan) ve **"Yerel demo (Aşama 6)"** (id 5, `http://127.0.0.1:59200/`). Monitör 5'i iki yönde geçirmek için geçici bir yerel site (`python3 -I -m http.server 59200 --bind 127.0.0.1`, boş bir scratch dizininden) bu oturumda açılıp PID ile kapatıldı.
```
09:26:44  başlangıç: id 2 up · id 5 down, açık incident 3 (08:34:31'den beri)
09:27:0x  yerel site açıldı
09:27:02.357  check id 5: 200, 8 ms, ok        → incident 3 kapandı (recovered, 09:27:02.357)
09:27:02.398  [queue] laravel.mail.deliver.v1 → subject="Yerel demo (Aşama 6) yeniden erişilebilir"
              "Kesinti süresi: 52 dk 30 sn · Başlangıç 08:34:31 UTC · Bitiş 09:27:02 UTC"
09:27:02.557  check id 2: 200, 206 ms, ok
09:27:19  yerel site kapatıldı (PID 50145)
09:27:32.650  check id 5: ok=f, "…127.0.0.1:59200/ failed: Connection refused (os error 61)" → incident 5 açıldı
09:27:32.697  [queue] mail → subject="Yerel demo (Aşama 6) erişilemiyor"
09:27:32.754  check id 2: 200, 100 ms, ok   (30 sn tick'te, iki monitör aynı turda)
09:27:47  /dashboard          id 2 up   24 sa 147/147 %100   ort 188 ms
                              id 5 down 24 sa 5/107   %4,67  ort 8 ms   (summaries: 1,2,5,6,7 — tüm monitörler)
          /monitors/5         down · uptime.day 5/107 %4,67 (dashboard ile aynı)
                              incident 5 açık (14 s) · incident 3 recovered 3150 s
          /status/demo-sirket-durumu (misafir)  generated_at 09:27:47
                              Laravel (30 sn) up · Yerel demo down outage_since 09:27:32.65 · Laravel up
                              bugün: 107/107, 5/107 %4,67, 54/54
```
Zincirin her halkası görüldü: scheduler (30 sn tick) → kuyruk → worker HTTP isteği → `checks` satırı → durum geçişi → incident aç/kapa → kuyruklu mail (log) → dashboard (canlı + özet) → detay → public status sayfası.

**Bitti kontrolü:**
- `cargo fmt --all -- --check` ✅, `cargo clippy --all-targets -- -D warnings` ✅, `cargo test` ✅ (106/106), `npm run types:check` ✅, `npm run check` ✅, `npm run build` ✅ (`Dashboard-*.js 3.7 kB / 1.4 kB gzip`), `npm test` ✅.
- Uçtan uca senaryo çıktısı yukarıda. README MVP bölümü güncel (komutlar `laravel key:generate --help` ve `compose.yaml` imajlarıyla doğrulandı).
- **Tarayıcıda (kullanıcı için):** `http://localhost:8001/dashboard` (demo) — her satırda rozetin solunda yeni bir sütun: üstte koyu "%100,00" / "%4,67", altında "ort. 188 ms · 24 sa"; üzerine gelince "Son 24 saat: 5 / 107 kontrol başarılı". Terminalde `python3 -m http.server 59200 --bind 127.0.0.1` açın: ≤30 sn'de "Yerel demo" rozeti sayfa yenilenmeden yeşile döner ve aynı anda yüzde/ortalama sütunu da güncellenir (durum değişti → `summaries` yeniden yüklendi).

**Sunumda:** "Dashboard her monitör için son 24 saatin uptime'ını ve ortalama süresini gösteriyor — monitör sayısı ne olursa olsun tek SQL ile; testte 1 ve 8 monitörlü iki kullanıcıda çalışan sorgu sayısının aynı olduğunu kanıtlıyoruz. Sonra tüm zinciri canlı gösteriyoruz: yerel siteyi kapatıyorum, 30 saniye içinde incident açılıyor, mail kuyruktan çıkıyor, dashboard, detay ve herkese açık status sayfası aynı anda kırmızı."

**Sonraki aşama için not:**
- E1 (Redis kuyruğu): uçtan uca senaryo yukarıdaki aynı adımlarla tekrarlanabilir (id 5 + geçici yerel site); ölçüm için 50 monitörü **ayrı bir test kullanıcısına** factory/seeder ile ekle, demo kullanıcının ve kullanıcının kendi monitörlerine (id 6, 7) dokunma.
- E2: dashboard'da `summaries` için "live prop" adayı değil (ağır, nadiren değişir); `monitors` adayı.
- Final: README'nin alt kısmındaki Laravel iskelet metni (About/Learning/…) Final aşamasında projeye ait bölümlerle değiştirilecek.

---

## E4 — Güvenlik ve dayanıklılık
**Kavram:** SSRF koruması (DNS çözümlemesinden sonra IP denetimi), rate limiting, veri saklama politikası (özetle, sonra sil).

**Ne yaptım:**
- **SSRF — üç kapı**, hepsi `src/services/check_targets.rs`'te, tek bir kural (`is_public`) üzerinden:
  1. *URL ön kontrolü* (`blocked_reason`): URL doğrudan IP içeriyorsa (`127.0.0.1`, `[::1]`, `2130706433`, `0x7f.0.0.1` — URL ayrıştırıcı hepsini 127.0.0.1'e normalleştiriyor) ya da `localhost`/`*.localhost` ise istek hiç atılmıyor. Hem formda (`PublicTarget` kuralı) hem check'te.
  2. *Çözümleyici* (`PublicOnlyResolver`): bağlanılacak her ad sistem DNS'iyle çözülüyor, özel/ayrılmış adresler atılıyor; adres kalmazsa bağlantı kurulmuyor. DNS rebinding'i ve yönlendirme hedefindeki adları yakalayan kapı bu (form anındaki DNS cevabına güvenilmiyor).
  3. *Yönlendirme politikası* (`redirect_policy`): en fazla 10 adım ve IP-literal bir hedefe yönlendirme reddi (IP-literal hedefte çözümleyici çalışmaz).
- Engellenen kontrol `CheckResult::Blocked` → monitör `down`, `checks.error` = `blocked: <host> is a local, private or reserved address` (hangi kapı yakalarsa yakalasın aynı önek). Formda: "Bu adres izlenemez: yerel, özel ağ ya da ayrılmış adreslere istek gönderilmez."
- Geliştirmede kapatılabilir: `MONITOR_ALLOW_PRIVATE_TARGETS` (`src/config/monitoring.rs`, varsayılan `false`). Dev `.env`'de `true` (Aşama 6/10'daki yerel port demosu için), `.env.example`'da `false`; testler `.env`'den bağımsız olarak `false` ile koşuyor (`src/testing.rs`).
- `CheckClient` (`#[singleton]`) — kendi `reqwest` istemcisi: `no_proxy()` (sistemdeki `HTTP_PROXY` korumayı atlatmasın) + çözümleyici + yönlendirme politikası. `RunCheck::handle` onu `Inject<CheckClient>` ile alıyor.
- **Rate limit:** monitör oluşturma 10/dk (`monitor-create`), canlı akış 60/dk (`dashboard-stream`). Status sayfası 60/dk Aşama 9'dan.
- **Saklama:** `daily_uptime` tablosu (monitor_id, date, checks, ok; PK (monitor_id, date); CHECK `checks > 0 AND 0 <= ok <= checks`). `PruneChecks` job'ı her gün 00:10 UTC, tek transaction'da: (a) biten UTC günlerini özetle (en yeni özetin ertesi gününden başlayarak), (b) bugünden önceki 30 tam günden eski check'leri sil — **yalnızca günü özetlenmiş olanları**. Status sayfası özetlenmiş günleri `daily_uptime`'dan, gerisini ham `checks`'ten okuyor (Aşama 9 notu).

**Önemli dosyalar:**
- `src/services/check_targets.rs:23` `is_public` (`:26` IPv4-mapped IPv6 → IPv4 kuralı), `:36` `blocked_reason`, `:47` `redirect_policy`, `:63` `PublicOnlyResolver`, `:109` link-local (bulut metadata adresi 169.254.169.254).
- `src/services/check_runner.rs:39` `#[singleton]`, `:45-60` istemci yapılandırması, `:64-70` ön kontrol, `:105` çözümleyici/yönlendirme hatası → `Blocked`, `:113` `blocked_cause` (hata zincirinde `Blocked` arama).
- `src/http/handlers/monitors.rs:23,43` `PublicTarget`, `:244` kural. `src/routes/web.rs:29,36` throttle'lar.
- `src/models/check.rs:89` `RETENTION_DAYS`, `:185` `summarize_and_prune`, `:232` derleme anı kontrolü (saklama ≥ 7 gün; detay sayfası 7 günlük uptime'ı ham check'ten okuyor). `src/jobs/prune_checks.rs`, `src/console/mod.rs:27`.
- `src/models/status_page.rs:235-251` özet + ham check birleşimi. Migration `2026_12_22_093833_create_daily_uptime_table.rs`.
- Testler: `tests/security.rs`, `tests/retention.rs`.

**Neden böyle / alternatifler:**
- Karar: **IP denetimi çözümlemeden sonra, bağlantının kendisinde** (özel resolver). — Alternatif: yalnızca formda URL'nin host'unu çözüp kontrol etmek. — Neden seçmedik: kayıttan sonra DNS cevabı değişebilir (rebinding) ve `https://zararsiz.com` → `302 http://169.254.169.254/` yönlendirmesi form kontrolünü tamamen atlar. Form kontrolü yalnızca kullanıcıya erken ve anlaşılır hata vermek için.
- Karar: **kapalı liste yerine "public değilse reddet"** — `std` yardımcıları + RFC 6890 ayrılmış blokları (100.64/10, 198.18/15, 240/4, fc00::/7, 64:ff9b::/96, …); IPv4-mapped IPv6 (`::ffff:127.0.0.1`) IPv4 kuralıyla. — Alternatif: yalnızca loopback + RFC 1918. — Neden seçmedik: CGNAT, NAT64 ve mapped adresler bilinen atlatma yolları.
- Karar: **`no_proxy()`**. — Neden: proxy kullanılırsa DNS'i proxy çözer, bizim çözümleyicimiz devre dışı kalır.
- Karar: geliştirme anahtarı **env**, varsayılan kapalı; testler sabit `false`. — Alternatif: `APP_ENV=local`'de otomatik açmak. — Neden seçmedik: yanlış ayarlanmış bir `APP_ENV` korumayı sessizce kapatırdı; açık bir anahtar niyeti gösterir. Belirti → kök sebep → düzeltme: dev `.env`'e `true` yazınca iki güvenlik testi kırıldı → test uygulaması `.env`'i okuyor → `src/testing.rs`'e `MONITOR_ALLOW_PRIVATE_TARGETS=false` sabiti.
- Karar: oluşturmada **rate limit** (10/dk). — Alternatif: kullanıcı başına monitör üst sınırı. — Neden seçmedik (şimdilik): aşamanın istediği rate limit; üst sınır ürün kararı. Bilinen sınır: dakikada 10 ile saatler içinde çok sayıda monitör açılabilir.
- Karar: **önce özetle, sonra sil; sil yalnızca `EXISTS` özetle**, aynı transaction. — Alternatif: sabit tarih çizgisinden kör silme. — Neden seçmedik: özet yazılamayan (ya da sonradan geç gelen) bir günün verisi kaybolurdu; test geç gelen eski bir check'in silinmediğini doğruluyor.
- Karar: özetleme **en yeni özetin ertesi gününden** başlıyor (her gece 1 gün okunur, 30 değil); `ON CONFLICT DO UPDATE` ile yeniden çalıştırma güvenli. Bedeli: özetlenmiş bir güne 00:10'dan sonra gelen gecikmiş check özete girmez (ham check 30 gün durur, sonra silinmez — `EXISTS` var ama sayı eksik kalır). 30 sn tick'te pratikte yalnızca 00:00–00:10 arası olası.
- Karar: **00:10 UTC**, `without_overlapping`. — Neden: gün sınırının hemen ardından, gece yarısı kuyruktaki son check'lerin yazılmasına pay bırakarak.
- Karar: **tek `DELETE`**. — Alternatif: parça parça (LIMIT'li döngü). — Neden seçmedik: ilk çalıştırma dışında her gece yalnızca 1 günlük satır siliniyor (monitör başına 2880). Bilinen sınır: çok büyük bir ilk temizlik uzun kilit tutabilir.

**Kullanılan API'ler ve doğrulama kaynağı:**
- `reqwest 0.13.5` (laravel `client::reqwest` re-export'u): `Client::configure_transport`, `ClientBuilder::{dns_resolver, redirect, no_proxy}`, `dns::{Resolve, Name, Resolving, Addrs}` (`src/dns/resolve.rs:15-55`), `redirect::Policy::custom` — crate kaynağı.
- `#[singleton]`, `Inject<T>` job parametresi — `laravel-rust-core` container kaynağı + docs/container. `#[derive(Section)]` + `#[env(.., default = ..)]` — docs/configuration.
- `Throttle::per_minute(n).bucket(..)`, `TooManyAttempts` — Aşama 2/9'da doğrulandı.
- `schedule.job(..).daily_at("00:10").without_overlapping()` — `laravel-rust-schedule` kaynağı; `schedule:list` çıktısı aşağıda.
- `client::fake().allow_stray_requests([..]).prevent_stray_requests()` gerçek ağa geçiriyor — Aşama 4/7'de doğrulandı; `app.job(X).await.assert_succeeded()` — docs/testing.

**Karşılaşılan hatalar:**
- rustc ICE ("unstable fingerprints", artımlı derleme) yeniden çıktı → artımlı derleme önbelleği → **hiçbir şey silmeden** `CARGO_INCREMENTAL=0 cargo …` ile derlendi (Aşama 9'da izinsiz `cargo clean -p` yapmıştım; bu kez yapmadım).
- `blocked_cause` E0106 (dönüş referansının ömrü) → açık `'a`.
- Mevcut iki test yerel soket kullandığı için SSRF'e takıldı: `a_server_slower_than_the_timeout_marks_the_monitor_down` (hata mesajı farklıydı) ve `a_result_discarded_mid_flight_is_not_published` — ikincisi **sonsuza kadar asıldı** (sunucuya ulaşmayı sınırsız `recv()` ile bekliyordu; tam test koşusu ~10 dk takıldı, süreci PID ile durdurdum). Düzeltme: ikisine `MONITOR_ALLOW_PRIVATE_TARGETS=true` ile test fabrikası; bekleme `recv_timeout(5 s)` — artık asılmak yerine düşer.
- macOS'ta `timeout` komutu yok (exit 127) → `perl -e 'alarm …'`.

**Testler:** `tests/security.rs` (9): `only_public_unicast_addresses_are_allowed` (29 reddedilen / 8 izin verilen adres tablosu), `urls_naming_local_hosts_are_blocked_before_any_lookup`, `names_that_resolve_only_to_local_addresses_get_no_address` (çözümleyici doğrudan), `a_check_never_connects_to_a_local_address` (gerçek yerel soket: `127.0.0.1` ve `localhost` için `blocked:` hatası ve sokete **hiç bağlantı gelmedi**), `development_may_allow_local_targets`, `the_form_refuses_local_and_private_urls`, `development_may_save_local_urls`, `creating_monitors_is_limited_per_user` (10 → 11. 429, başka kullanıcı etkilenmiyor, 6 sn sonra tekrar), `the_stream_endpoint_is_rate_limited`.
`tests/retention.rs` (4): `finished_days_are_summarized_and_old_checks_go` (00:10 UTC'de: 4 gün özet, bugün yok; 21 Kasım 23:59:59 silindi, 22 Kasım 00:00:00 kaldı), `a_second_run_finds_nothing_to_do` (4/3 → 0/0; ertesi gece 1 gün), `checks_without_a_summary_are_never_deleted`, `the_status_page_shows_the_same_90_days_after_pruning` (temizlik öncesi/sonrası 90 gün birebir aynı).
- **Bozma denemeleri (10/10 yakalandı, dosyalar geri yüklendi):** link-local serbest → 3 test; ön kontrol kapalı → `a_check_never_connects…`; çözümleyici filtrelemiyor → `names_that_resolve…`; form kuralı yok → form testi; oluşturma / stream limiti yok → ilgili testler; `EXISTS` koruması yok → 4 test; saklama 1 gün kısa → 3; bugün de özetleniyor → 2; status sayfası özeti okumuyor → status testi.
- `cargo test`: **119 passed, 0 failed** (106 → 119).

**Gerçek çalıştırma (kullanıcının `laravel dev`'i, 8001; bu oturumda başlatılmadı/durdurulmadı):**
```
form (demo oturumu, curl)  url=http://169.254.169.254/latest/meta-data/  → 302 /monitors/create
                           url=http://localhost:6379/                    → 302 /monitors/create
                           url=http://[::ffff:169.254.169.254]/          → errors.url = "Bu adres izlenemez: …"
                           SELECT count(*) … name='SSRF deneme'          → 0
worker, monitör 5 (http://127.0.0.1:59200/):
  09:52:36  "…failed: Connection refused"        (eski kod: gerçekten bağlanmayı denedi)
  09:53:30  "blocked: 127.0.0.1 is a local, private or reserved address"   (yeni kod, anahtar yok = false)
  09:55:03  "…failed: Connection refused"        (.env'e MONITOR_ALLOW_PRIVATE_TARGETS=true sonrası)
schedule:list  prune-checks  10 0 * * *  next 2026-12-23 00:10:00 (UTC)
```
Temizlik geliştirme DB'sinde **elle çalıştırılmadı** (izin gerekir; dev DB'deki en eski check 30 günden yeni olduğu için şu an hiçbir şey silmezdi, yalnızca biten günleri özetlerdi).

**Bitti kontrolü:** `cargo fmt --all -- --check` ✅, `cargo clippy --all-targets -- -D warnings` ✅, `cargo test` ✅ (119/119). `127.0.0.1` / `169.254.169.254` reddi test edildi; rate limit testleri; temizlik + özet zaman yolculuğuyla (`travel_to` 2026-12-22T00:10Z, ertesi gece) test edildi. Frontend değişmedi.

**Sunumda:** "Uptime aracı, kullanıcının verdiği adrese sunucudan istek atar — yani biri `169.254.169.254` yazarsa bulut sunucumuzun gizli anahtarlarını isteyebilir. Kontrolü DNS çözümlemesinden *sonra*, bağlantının kendisinde yapıyoruz; testte gerçek bir yerel soket açıp sokete hiç bağlantı gelmediğini kanıtlıyoruz. Veri tarafında ise ham check'leri 30 gün tutuyor, silmeden önce günlük özete yazıyoruz — status sayfasının 90 günlük çubukları temizlikten önce ve sonra birebir aynı."

**Sonraki aşama için not:**
- E6: container içinde `MONITOR_ALLOW_PRIVATE_TARGETS` **verilmemeli** (varsayılan `false`); compose'da yazılmasın. Aşama 9 notundaki trusted proxies maddesi geçerli: rate limit'ler (oluşturma, stream, status) Traefik arkasında proxy IP'sine göre sayar — status sayfası ve misafir stream IP'ye göre çalıştığı için en çok onlar etkilenir.
- E6: container'da Postgres/Redis servis adları (`postgres`, `redis`) özel ağ adresine çözülür — bunlar check hedefi değil, uygulamanın kendi bağlantıları; SSRF kuralı yalnızca `CheckClient`'ta.
- Final bilinen sınırları: yönlendirme politikası gerçek bir yönlendirmeyle entegrasyon testi görmedi (dışarıda bir public host gerekir; kural `blocked_reason` testleriyle kapsanıyor); tek `DELETE`; kullanıcı başına monitör üst sınırı yok; gecikmiş check özete girmez.

---

## E6 — Tek komutla tam yığın: Docker (Coolify uyumlu)
**Kavram:** Multi-stage build, container orkestrasyonu, healthcheck'e bağlı başlatma sırası, 12-factor yapılandırma; proxy arkasında gerçek istemci IP'si.

**Ne yaptım:**
- `Dockerfile` üç aşama: *assets* (`node:24.24.0-trixie-slim`, `npm ci` + `npm run build`), *builder* (`rust:1.100.1-trixie`, `cargo build --release --locked`, BuildKit cache mount'ları), *runtime* (`debian:trixie-20261218-slim`: binary + `public/` + `resources/views/` + `storage/`, `ca-certificates`, `curl`, `tini`, kullanıcı `app` uid 10001).
- `.dockerignore`: `target/`, `node_modules/`, `.env*`, `.git/`, `public/build/` ve **`public/hot`** (Vite dev işareti; imaja girseydi sayfalar asset'leri `localhost:5173`'ten isterdi).
- `compose.yaml`: `x-app` ortak blok (imaj, ortam, bağımlılıklar) ile `migrate` (`migrate --force`, `restart: "no"`, imajı tek o build eder), `app` (`expose: 8000`, `/up` healthcheck), `worker` (`queue:work --concurrency=10`), `scheduler` (`schedule:work`); her servise açık `stop_grace_period`. `compose.override.yaml`: `app` → `127.0.0.1:8080`, `APP_URL` yerel.
- **Trusted proxies** (Aşama 9 notu): `TRUSTED_PROXIES` (`src/config/proxies.rs`, `separator = ","`), `src/app.rs:28` `try_trust_proxies` — hatalı değerde uygulama başlamaz. Compose varsayılanı özel Docker ağları.
- `docs/deploy-coolify.md`: Coolify adımları, env tablosu, `APP_KEY` üretimi, verilmemesi gereken `MONITOR_ALLOW_PRIVATE_TARGETS`, proxy, deploy sırası.

**Önemli dosyalar:** `Dockerfile:5,14,22-24,29,46,51`; `compose.yaml:9-36` (ortak blok), `:42-43` migrate, `:53,67,75,80,97` grace süreleri, `:29` proxy; `src/app.rs:24-31`; `src/config/proxies.rs`; `tests/proxies.rs`; `docs/deploy-coolify.md`.

**Neden böyle / alternatifler:**
- Karar: **tek imaj, dört komut**. — Alternatif: servis başına imaj. — Neden seçmedik: aynı binary; tek build, sürüm uyumsuzluğu olmaz.
- Karar: **cache mount** (registry + `target/`). — Alternatif: önce yalnızca manifest kopyalayıp sahte `main.rs` ile bağımlılık katmanı. — Neden seçmedik: workspace/lib+bin düzeninde kırılgan; cache mount sıfır hile. Bedeli: cache CI'da kalıcı değilse soğuk build. Ölçüm: **soğuk 158 sn** (367 crate, cargo 2 dk 13 sn) → **kaynak değişince 19 sn** (1 crate, cargo 16 sn) → değişiklik yoksa 2 sn.
- Karar: **`schedule:work`** (cron + `schedule:run` döngüsü değil). Kaynak (`laravel-rust-schedule` `commands.rs:647-690`): `long_running`, SIGTERM'i yakalar (`trap_stop`), her dakika başında kendi binary'sinden `schedule:run` alt süreci başlatır; container'da çalışır (`current_exe`). Cron ve ek entrypoint betiği gerekmez.
- Karar: **PID 1 = `tini -g`**. Sorun: Docker SIGTERM'i yalnızca PID 1'e gönderir; `schedule:run` alt süreci (dakika altı tur yüzünden tüm dakika yaşar) sinyal almaz ve `schedule:work` onu bekler. Ölçüm (aynı anda alt süreç çalışırken, `/proc` ile doğrulandı): `-g` ile **0,2 sn, exit 0**; `-g` olmadan **exit 137 (SIGKILL)**. Böylece deploy'da `schedule:interrupt` gerekmez (o, sinyal alamayan cron kurulumları için).
- Karar: **`stop_grace_period` her serviste açık.** Bulgu: bu makinedeki Docker Compose **v5.1.0**, değer verilmeyen container'lara `StopTimeout=1` yazıyor (dev Postgres dahil) → 1 sn sonra SIGKILL. Değerler: `app` 25 sn (`SERVER_SHUTDOWN_TIMEOUT` 20), `worker` 60 sn (SIGTERM'de çalışan job'ları bitirir; `RunCheck` timeout 45 sn; `PruneChecks` kesilirse transaction geri alınır, `tries = 3`), `scheduler` 10 sn (ölçülen 0,2 sn), `postgres` 30 sn (temiz kapanış/checkpoint), `redis` 10 sn. Ölçüm: `stop scheduler` 0,2 sn exit 0, `stop worker` 0,2 sn exit 0.
- Karar: imajı **yalnızca `migrate` build eder**, diğerleri `pull_policy: never`. Belirti → kök sebep → düzeltme: ortak bloktaki `build` ile 4 hedef aynı etikete yazdı (`image "uptime-monitor:latest": already exists`) → tek build hedefi.
- Karar: **`TRUSTED_PROXIES` varsayılanı özel ağlar** (`10/8,172.16/12,192.168/16`). — Alternatif: `*` (çağıran her proxy). — Neden seçmedik: `app` yanlışlıkla doğrudan açılırsa internetten gelen herkes başlık uydurabilirdi; özel ağ yalnızca Docker ağındaki Traefik'i kapsar. Testte: uydurma başlıkla limitten kaçılamıyor.
- Karar: `MONITOR_ALLOW_PRIVATE_TARGETS` compose'da **hiç yok** (varsayılan `false`) — E4 notu.
- Karar: deneme Coolify gibi: `-p uptime-e6 -f compose.yaml --env-file <ayrı dosya>` (kullanıcı isteği) — override yok, boş volume'lar, dev DB'ye dokunulmadı.

**Kullanılan API'ler ve doğrulama kaynağı:** `MiddlewareConfig::{trust_proxies, try_trust_proxies}` — `laravel-rust-http` `middleware/pipeline.rs:1027-1075` (en yakın güvenilmeyen `X-Forwarded-For` girdisi); `TestRequest::with_ip` — `testing/request.rs:448`; `#[env(.., separator = ",")]` (kırpar, boşları atar) — `laravel-rust-core` `config/mod.rs:109-123`; `Config::section` — `config/mod.rs:405`; `schedule:work`/`schedule:run` SIGTERM davranışı — `laravel-rust-schedule` `commands.rs:120-250,647-690`; `queue:work` kapanışta çalışan job'ları bekler — `laravel-rust-queue` `commands.rs:70-195`; `SERVER_HOST`/`SERVER_SHUTDOWN_TIMEOUT` — `laravel-rust-core` `config/server.rs`; log varsayılanı `stderr` — `config/logging.rs:60-100`; CLI bayrakları `migrate --force`, `queue:work --concurrency`, `key:generate --show` — binary `--help`.

**Karşılaşılan hatalar:**
- `docker compose build` 1 sn'de: `header key "x-docker-expose-session-sharedkey" contains value with non-printable ASCII characters` → BuildKit oturum başlığını proje yolundan türetiyor, yolda `ı` (`Takip_Ekranı`) var → ASCII adlı bir symlink üzerinden build (`COMPOSE_BAKE=false` işe yaramadı). Coolify kendi (ASCII) dizininde build eder; **bu Mac'te** `docker compose up --build` için symlink gerekir (bilinen sınır).
- 4 build hedefi aynı etiket → yukarıda.
- zsh değişkeni kelimelere bölmüyor (`$DC config` → "no such file") → küçük sarmalayıcı betik.
- **Açıklanamayan boşluk:** denemede 10:19:30–10:22:30 arası 7 tur check yazılmadı (ID'ler kesintisiz → yazılıp geri alınan da yok; `failed_jobs` 0). Benim deneylerime (geçici `-g`'siz scheduler'ı SIGKILL) denk geldi; eski container log'ları yeniden oluşturmada kayboldu. **Tekrarlanmadı:** dokunulmamış yığında 9/9 tur, aynı SIGKILL deneyi tekrarlanınca 9/9 tur, her turda monitör başına tam 1 check. Sebep kanıtlanmadı; E6/Final'de "gözlendi, tekrarlanmadı" olarak kalır.
- Güvenlik kontrolü `docker rm` içeren bir komutu durdurdu → silmeyi ayrı yapmak yerine yeni container adı; temizlik `down -v --remove-orphans` ile.

**Testler:** `tests/proxies.rs` (4): `behind_a_trusted_proxy_each_client_has_its_own_limit`, `without_trusted_proxies_every_client_shares_the_proxys_limit` (çözülen sorunu belgeler), `a_client_cannot_escape_its_limit_by_forging_the_header`, `the_real_client_is_the_nearest_untrusted_address`. Bozma: proxy güveni kapatılınca 2 güven testi kırıldı, 2 güvensizlik testi doğru biçimde geçti. `cargo test`: **123 passed, 0 failed** (119 → 123).

**Gerçek çalıştırma (`-p uptime-e6`, yalnızca `compose.yaml`, ayrı env dosyası, boş volume'lar):**
```
up --build -d         8 sn (imaj hazır)   ps: postgres/redis/app healthy · migrate Exited (0)
migrate               "14 migrations ran." · \dt → 15 tablo (checks, daily_uptime, monitors, status_pages, …)
exec app curl -i localhost:8000/up   → HTTP/1.1 200 OK
kayıt + 2 monitör (container içinden HTTP formlarıyla): register → /dashboard, monitors/1, monitors/2
10:14:32.937  İç servis  (http://app:8000/up)   blocked: app is a local, private or reserved address
10:14:33.526  Laravel (dış)                    200  609 ms
10:15:00.619 / 10:15:00.737                    blocked / 200 116 ms
10:15:30.823 / 10:15:30.933                    blocked / 200 110 ms   (30 sn tick)
printenv MONITOR_ALLOW_PRIVATE_TARGETS  app/worker/scheduler → tanımsız (exit 1) → false
/app: public resources storage uptime-monitor · .env yok · public/hot yok
id → uid=10001(app) gid=999(app)   · imaj 257 MB (binary 63 MB) · Entrypoint tini -g
config --no-interpolate → yalnızca ${APP_KEY:?…}, ${POSTGRES_PASSWORD:?…}; yerine konmuş config'te ports/published/host_ip: 0
gerçek APP_KEY/POSTGRES_PASSWORD (deneme ve dev) compose.yaml/Dockerfile/.dockerignore/deploy rehberinde: yok
imaj Env: PATH, APP_ENV, APP_DEBUG, SERVER_HOST, SERVER_PORT (gizli değer yok)
stop scheduler 0,2 sn exit 0 · stop worker 0,2 sn exit 0 · -g'siz karşılaştırma exit 137
```
**Temizlik (kullanıcı izniyle, yalnızca `uptime-e6`):** container'lar `uptime-e6-{app,worker,scheduler,migrate,postgres,redis}-1`, `e6-sched-no-group`, `e6-sched-no-group-2`; volume'lar `uptime-e6_pgdata`, `uptime-e6_redisdata`; ağ `uptime-e6_default`. Dev projesi (`uptime-monitor-postgres-1`, `-redis-1`, `uptime-monitor_pgdata`, `_redisdata`) dokunulmadı, 15 saattir ayakta. Kalan: `uptime-monitor:latest` imajı, üç taban imaj ve BuildKit önbelleği (silinmedi).

**Bitti kontrolü:** fmt ✅, clippy ✅, `cargo test` ✅ (123/123); yukarıdaki çıktı. `compose.override.yaml` birleşimi `docker compose config` ile: `app` 127.0.0.1:8080, postgres 127.0.0.1:55432, redis 127.0.0.1:56379 (override'lı tam yığın bu oturumda ayrıca çalıştırılmadı — kullanıcı isteği Coolify benzeri denemeydi).

**Sunumda:** "Aynı imaj dört rolde çalışıyor; tek komut migration'ı bekliyor, sonra web, worker ve scheduler'ı başlatıyor. Container içinde bile iç servis adresi `blocked:` yazıyor. Ve küçük ama gerçek bir ayrıntı: Docker sinyali yalnızca ilk sürece yollar — `tini -g` olmadan scheduler SIGKILL'le ölüyordu, şimdi 0,2 saniyede temiz kapanıyor."

**Sonraki aşama için not (Final):**
- Mimari diyagramda container sınırları: `app`, `worker`, `scheduler`, `migrate` (tek imaj), `postgres`, `redis`; Traefik önde.
- Bilinen sınırlar: Türkçe karakterli yolda yerel `docker build` (symlink), açıklanamayan 7 turluk boşluk (tekrarlanmadı), scheduler yeniden başlarken o dakikanın kalan turu atlanır (kaçırılan turlar geri doldurulmaz), tek scheduler kopyası.
- README: iki çalıştırma yolu (dev: Docker'da Postgres/Redis + `laravel dev`; tam yığın: `docker compose up --build -d` → `http://127.0.0.1:8080`) ve `docs/deploy-coolify.md` bağlantısı.

---

## Final — Teknik özet ve README
**Ne yaptım:** `docs/teknik-ozet.md` (8 bölüm: mermaid mimari + sequence diyagramı, adım adım yolculuk, 17 satırlık karar tablosu, kavram → dosya tablosu, test kapsamı, bilinen sınırlar, 5 dk sunum akışı + B planı, 13 soru-cevap). README: özellikler (E4 dahil), mimari özeti, iki çalıştırma yolu (dev + tam yığın), Laravel iskelet metni kaldırıldı.
**Kaynak:** yalnızca bu notlardaki kararlar/ölçümler ve kod; test açıklamaları test adlarıyla karşılaştırıldı.
**Bitti kontrolü:**
- Mermaid: `mermaid@11.17.2` + `jsdom` scratch klasörde (proje dışı, global değil), `mermaid.parse` → blok 1 `flowchart-v2` geçerli, blok 2 `sequence` geçerli; bozuk örnek blokta doğrulayıcı `Parse error` + exit 1 verdi.
- Teknik özetteki dosya yolları: 54 yol, eksik yok.
- `cargo fmt --check` ✅, `clippy -D warnings` ✅, `cargo test` ✅ 123/123, `npm test` ✅ 4/4.
- README "Çalıştırma 2" bu Mac'te birebir çalıştırıldı (kullanıcı isteği): `laravel dev` durduruldu (pid 39017, `concurrently --kill-others`), `~/uptime-monitor` symlink'i açıldı, `docker compose up --build -d` 9 sn. Proje adı symlink'ten de `uptime-monitor` (`compose.yaml`'daki `name:`, Aşama 0'dan beri) → aynı volume `uptime-monitor_pgdata` (oluşturulma 2026-12-21). `migrate`: "No pending migrations found." Veri önce/sonra aynı: kullanıcılar demo + intruder, monitörler 1, 2, 5, 6, 7, status sayfası `demo-sirket-durumu`; check sayısı 1355 → 1359 (container worker'ı yazıyor). `http://127.0.0.1:8080`'de demo girişi → Dashboard'da 5 monitör; misafir status sayfası 3 monitör × 90 gün. Container'da yerel demo (id 5) `blocked:` (bayrak yok), dış siteler 200. `postgres`/`redis` container'ları E6'daki `stop_grace_period` yüzünden yeniden oluşturuldu, veri volume'da kaldı. Sonra `docker compose stop app worker scheduler` ve `laravel dev` yeniden başlatıldı (8001 `/up` 200, id 5 yine gerçek bağlantı deniyor). Ek bir düzeltme gerekmedi; README bu davranışlara göre yazıldı.

---

## ▶ Devam noktası (2026-12-22)
**Son tamamlanan:** Final — teknik özet + README. Plan tamamlandı. Commit'ler: Aşama 9 `389cca7`, Aşama 10 `0e82d21`, plan sırası `22c9cb3`, E4 `720e4da`, E6 `17bb2fa`, Final (commit bekliyor). Push yapılmadı.
**Kullanıcı kararı (2026-12-22):** duraklatmada açık incident `paused` ile kapanır, bildirim yok, monitör `pending`.
**Kapsam kararı (kullanıcı, 2026-12-22):** eklentilerden **yalnızca E4 ve E6**, sonra Final. **E1, E2, E3, E5 atlandı** (`AGENTS_1.2.md` 3. bölüm güncellendi). Sonuç: kuyruk `database`'de kalır, canlı güncelleme yalnızca SSE (Reverb yok), eşik/Slack yok, `failed` hook'u yok. Önceki notlardaki E1/E2/E3/E5 maddeleri geçersiz; Final'de "bilinen sınırlar / değerlendirilip yapılmayanlar" olarak anılabilir.
**Sıra:** E4 → E6 → Final — hepsi bitti. Plan dışı yeni iş için kullanıcıdan talimat bekle.
**Bu Mac'te tam yığın:** proje yolu `ı` içerdiği için BuildKit hata veriyor → ASCII bir symlink'ten çalıştır (E6 notu).

**Yeni oturumda ilk adımlar:**
1. `AGENTS_1.2.md`'yi baştan sona oku (`CLAUDE.md` onu otomatik yükler).
2. `docker compose ps` → postgres/redis `healthy` değilse `docker compose up -d postgres redis`.
3. `git log --oneline -3` ve `git status` ile durumu doğrula (son commit Final, ağaç temiz). Kullanıcı "devam" demeden bir sonraki aşamaya başlama.

**Ortam özeti:** uygulama `http://localhost:8001`, Postgres `127.0.0.1:55432`, Redis `127.0.0.1:56379` (8000/5432/6379 başka bir projede: `hello-laravel`, dokunma). Dev DB'de kullanıcılar: `demo@example.com` / `demo-pass-123` (monitörler: "Laravel" 60 sn (id 1), "Laravel (30 sn)" (id 2), "Yerel demo (Aşama 6)" (id 5) → `http://127.0.0.1:59200/`, hedef yalnızca elle açılan yerel bir `python3 -m http.server 59200` — kapalıyken `down` yazar; Aşama 10 senaryosundan sonra id 5'te açık incident 5 var), `intruder@example.com` / `intruder-pass-1`. Demo'nun status sayfası: `/status/demo-sirket-durumu` (id 1; monitörler 2, 5, 1 sırasıyla; herkese açık). `laravel dev` sunucu + `queue:work` + `schedule:work` + Vite başlatıyor (scheduler kod değişince yeniden derlenmiyor), yani dev açıkken bu monitörler gerçekten kontrol edilir ve geçişler log'a mail yazar. Toplam 123 Rust testi + 4 Vitest (`npm test`) yeşil. Dev DB'de kullanıcının kendi eklediği monitörler var (id 6 "Hocanı Seç", id 7 "Youtube"): **dokunma**.

**Kullanıcının bu projede yerleşen tercihleri:**
- Her aşama sonunda önce `git status` ile dosya listesi, sonra onayla yerel commit; push yalnızca kullanıcı söyleyince.
- Aşamayla ilgisiz değişiklikler (biçimlendirme vb.) ayrı commit'e.
- Kurallar mümkünse DB seviyesinde de (CHECK, unique/koşullu index, bileşik FK) ve kod ile DB'nin aynı kuralı tuttuğunu doğrulayan test.
- Tüm zaman kolonları `timestamptz` (`timestamp_tz` / `timestamps_tz`); zaman her yerde `laravel::now()`.
- Testlerde gerçek bekleme yok; zaman `app.travel(...)` ile atlatılır.
- `AGENTS_1.2.md` kullanıcının dosyası: değiştirmeden önce sor.
- Rustc ICE'de `target/` silinmez (izin gerekir); `CARGO_INCREMENTAL=0` ile derlenir.
