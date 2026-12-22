# Uptime Monitor

Web sitelerini belirli aralıklarla kontrol eden, sonuçları Postgres'e yazan, durumu canlı bir dashboard'da gösteren, site düştüğünde/düzeldiğinde e-posta gönderen ve herkese açık bir status sayfası sunan uptime izleme uygulaması. Framework: [Laravel for Rust](https://laravel.com/rust/docs) (beta, 0.4). 

- **Teknik özet** (mimari, bir kontrolün yolculuğu, kararlar, test kapsamı, bilinen sınırlar, sunum akışı): [docs/teknik-ozet.md](docs/teknik-ozet.md)
- Aşama aşama geliştirme notları ve kararların gerekçeleri: [docs/gelistirme-notlari.md](docs/gelistirme-notlari.md)
- Coolify'a deploy: [docs/deploy-coolify.md](docs/deploy-coolify.md)

## Ekran görüntüleri

**Dashboard** — monitörler, canlı durum rozeti, son 24 saatin uptime %'si ve ortalama yanıt süresi:

![Dashboard](docs/screenshots/dashboard.png)

**Monitör detayı** — 24 saat / 7 gün uptime, 5 dakikalık kovalarla yanıt süresi grafiği, kesintiler:

![Monitör detayı](docs/screenshots/monitor-detail.png)

**Giriş:**

![Giriş](docs/screenshots/login.png)

## Özellikler

- **Monitörler:** URL (yalnızca `http`/`https`), `GET`/`HEAD`, beklenen HTTP durum kodu, zaman aşımı ve kontrol aralığı (30 sn, 1, 2, 5, 10 dk). Her kullanıcı yalnızca kendi monitörlerini görür (başkasınınki `404`).
- **Zamanlanmış kontroller:** scheduler 30 sn'de bir vadesi gelen monitörleri kuyruğa atar, worker HTTP isteğini yapar ve sonucu `checks` tablosuna yazar.
- **Kesintiler ve bildirim:** `up → down` geçişi incident açar ve "erişilemiyor" e-postası gönderir; `down → up` incident'ı kapatır ve "yeniden erişilebilir" e-postası gönderir. Aynı durum tekrarlandığında e-posta gitmez.
- **Canlı dashboard:** durum rozeti, son yanıt süresi ve son 24 saatin uptime %'si + ortalama yanıt süresi. Check sonuçları Redis pub/sub + Server-Sent Events ile sayfa yenilenmeden gelir.
- **Monitör detayı:** son 24 saatin 5 dakikalık yanıt süresi grafiği, 24 saat / 7 gün uptime, sayfalı kesinti listesi.
- **Herkese açık status sayfası:** `/status/{adres}`. Giriş gerektirmez; monitör adı, durumu ve 90 günlük (UTC) günlük çubuklar gösterilir. URL, hata mesajı ve iç ID gösterilmez. Sayfa 30 sn cache'lenir ve IP başına dakikada 60 istekle sınırlıdır.
- **Güvenlik:** kontroller yerel, özel ağ ve ayrılmış adreslere (`127.0.0.1`, `10.x`, `169.254.169.254`, `localhost`…) istek göndermez; bu kural DNS çözümlemesinden sonra da uygulanır (SSRF koruması). Monitör oluşturma dakikada 10, canlı akış dakikada 60 istekle sınırlı.
- **Veri saklama:** ham check'ler 30 gün tutulur; her gece 00:10 UTC'de biten günler `daily_uptime` tablosuna özetlenir, status sayfasının 90 günlük çubukları özetten okunur.
- **Tek komutla tam yığın:** Dockerfile + `compose.yaml` (migrate, app, worker, scheduler, Postgres, Redis), Coolify uyumlu.

## Mimari özeti

Scheduler 30 saniyede bir vadesi gelen monitörleri kuyruğa (`jobs` tablosu) atar → worker HTTP isteğini yapar, sonucu ve durum geçişini (incident + mail) tek transaction'da Postgres'e yazar → Redis pub/sub'a yayınlar → dashboard bunu Server-Sent Events ile alır. Ayrıntı ve diyagramlar: [docs/teknik-ozet.md](docs/teknik-ozet.md).

## Gereksinimler

| Araç | Sürüm | Not |
| --- | --- | --- |
| Rust | 1.99+ | geliştirildiği sürüm: 1.100 |
| Node.js | 22.18+, 24.11+ veya 26+ | frontend (Inertia + React + Vite) |
| Docker + Docker Compose | Compose v2 | Postgres 18 ve Redis 8 container'da çalışır; bilgisayara kurulmaz |
| [Laravel installer](https://laravel.com/rust/docs/installation) | — | `laravel` komutu; yoksa `cargo run -- <komut>` |

## Çalıştırma 1: geliştirme (Docker'da Postgres/Redis + `laravel dev`)

```sh
cp .env.example .env
# .env: POSTGRES_PASSWORD'e bir parola yazın ve DATABASE_URL içindeki <POSTGRES_PASSWORD>'u aynı değerle değiştirin
laravel key:generate
npm install

docker compose up -d postgres redis   # compose.override.yaml port'ları yalnızca 127.0.0.1'e açar
docker compose ps                     # ikisi de "healthy" olmalı
laravel migrate
laravel dev                           # sunucu + queue:work + schedule:work + Vite
```

`laravel dev` dört süreci birlikte başlatır: web sunucusu, kuyruk worker'ı (`queue:work --concurrency=10`), scheduler (`schedule:work`) ve Vite. Sunucu ile worker kod değişince yeniden derlenir; scheduler derlenmez, onun koduna dokunduysanız `laravel dev`'i yeniden başlatın. Yerelde e-postalar gönderilmez, log'a yazılır (`MAIL_MAILER=log`).

Yerel bir siteyi (örn. `http://127.0.0.1:59200/`) izlemek için `.env`'de `MONITOR_ALLOW_PRIVATE_TARGETS=true` olmalı. Bu ayar yalnızca geliştirme içindir; üretimde verilmez.

Docker servislerini veriyi koruyarak durdurmak için: `docker compose stop`.

## Çalıştırma 2: tam yığın (her şey container'da)

Bu yol **geliştirmeyle aynı veritabanını** kullanır: demo kullanıcı, monitörler ve status sayfası `http://127.0.0.1:8080`'de de görünür. İki worker'ın aynı kuyruğu işlememesi için önce `laravel dev`'i durdurun (Ctrl+C).

```sh
# Proje yolunda ASCII olmayan bir karakter varsa (Takip_Ekranı) BuildKit
# "x-docker-expose-session-sharedkey … non-printable ASCII" hatası verir: bir kez ASCII bir symlink açın.
ln -s ~/Desktop/Takip_Ekranı ~/uptime-monitor
cd ~/uptime-monitor

docker compose up --build -d          # migrate bitince app, worker, scheduler başlar
docker compose ps                     # postgres/redis/app "healthy", migrate "Exited (0)"
open http://127.0.0.1:8080            # demo@example.com / demo-pass-123

docker compose stop app worker scheduler   # bitince; postgres/redis ve veri kalır
cd ~/Desktop/Takip_Ekranı && laravel dev    # geliştirmeye dönmek için
```

- **Proje adı yoldan bağımsızdır:** `compose.yaml`'daki `name: uptime-monitor`, symlink'ten çalıştırıldığında da aynı container'ları ve volume'ları (`uptime-monitor_pgdata`, `uptime-monitor_redisdata`) kullanır. Değişen compose ayarlarında Compose `postgres`/`redis` container'larını yeniden oluşturabilir; veri volume'da kalır.
- Değerler (`APP_KEY`, `POSTGRES_*`) `.env`'den okunur. Container'lar Postgres'e ve Redis'e servis adlarıyla (`postgres`, `redis`) bağlanır.
- Container'larda `MONITOR_ALLOW_PRIVATE_TARGETS` yoktur. Bu yüzden yerel hedefli monitörler (örn. "Yerel demo", `127.0.0.1:59200`) burada `blocked:` yazar ve `down` görünür; `laravel dev`'e dönünce yine kontrol edilirler.
- Coolify için `compose.override.yaml` kullanılmaz ve proje boş bir veritabanıyla başlar; adımlar ve ortam değişkenleri: [docs/deploy-coolify.md](docs/deploy-coolify.md).

## Testler ve kontroller

```sh
cargo test                                  # Rust testleri (her test kendi kopya veritabanında: refresh_database)
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
npm test                                    # Vitest
npm run types:check && npm run check        # TypeScript + lint/biçim
npm run build                               # üretim asset'leri
```

Testler Postgres'in ayakta olmasını ister (`docker compose up -d postgres redis`). Test veritabanı kopyaları için `.env`'deki kullanıcının veritabanı oluşturma yetkisi olmalı; container'daki `POSTGRES_USER` bu yetkiye sahip.

## Ekranlar ve adresler

Bu makinede başka bir proje 8000, 5432 ve 6379 portlarını kullandığı için bu proje kaydırılmış portlarla çalışır. Hepsi yalnızca `127.0.0.1`'e açıktır.

| Ekran / servis | Adres | Giriş |
| --- | --- | --- |
| Giriş / kayıt | <http://localhost:8001/login>, `/register` | — |
| Dashboard (canlı) | <http://localhost:8001/dashboard> | gerekli |
| Monitör ekle / detay / düzenle | `/monitors/create`, `/monitors/{id}`, `/monitors/{id}/edit` | gerekli (yalnızca sahibi) |
| Status sayfası yönetimi | <http://localhost:8001/status-pages> | gerekli (yalnızca sahibi) |
| Herkese açık status sayfası | `http://localhost:8001/status/{adres}` | **gerekmez** |
| Sağlık kontrolü | <http://localhost:8001/up> | — |
| Tam yığın (container) | <http://127.0.0.1:8080> | — |
| Vite (geliştirme sunucusu) | <http://localhost:5173> | — |
| Postgres (Docker) | `127.0.0.1:55432` (`.env`: `DATABASE_URL`) | — |
| Redis (Docker) | `127.0.0.1:56379` (`.env`: `REDIS_URL`) | — |

Port ayarları: uygulama `.env` → `APP_URL`, `SERVER_PORT=8001`; Postgres/Redis `compose.override.yaml`.

## Lisans

[LICENSE.md](LICENSE.md)
