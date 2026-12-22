# Coolify'a deploy

Uygulama tek bir imajdan dört servis olarak çalışır: `migrate` (bir kez), `app` (web), `worker` (`queue:work`), `scheduler` (`schedule:work`); yanlarında `postgres` ve `redis`. Hepsi `compose.yaml`'da.

## Coolify'da kaynak oluşturma
1. **New Resource → Docker Compose** (Git deposundan). Compose dosyası: `compose.yaml`.
2. `compose.override.yaml` **kullanılmaz**: yalnızca yerel geliştirme içindir (port'ları `127.0.0.1`'e açar). Coolify yalnızca seçilen dosyayı okur.
3. `compose.yaml`'da host port yoktur. Domain'i Coolify'da **`app` servisine** verin, port **8000** (`expose: 8000`). Traefik istekleri Docker ağı üzerinden iletir; `postgres`, `redis`, `worker`, `scheduler` dışarı açılmaz.

## Ortam değişkenleri
Zorunlular eksikse `docker compose up` başlamaz (`${VAR:?}`).

| Değişken | Zorunlu | Değer |
| --- | --- | --- |
| `APP_KEY` | evet | `./uptime-monitor key:generate --show` (ya da yerelde `laravel key:generate --show`) çıktısı, `base64:…`. Her ortam için ayrı; değişirse oturumlar ve şifreli veriler okunamaz. |
| `APP_URL` | evet | Coolify'da verilen adres, örn. `https://uptime.example.com` (mail'lerdeki bağlantılar). |
| `POSTGRES_USER` | evet | örn. `uptime` |
| `POSTGRES_PASSWORD` | evet | Uzun rastgele bir değer. `DATABASE_URL`'in içine yazıldığı için URL'de özel anlamı olan karakterleri (`@ : / ? #`) kullanmayın; `openssl rand -hex 24` uygundur. |
| `POSTGRES_DB` | evet | örn. `uptime_monitor` |
| `MAIL_MAILER` | hayır | Varsayılan `log` (mail'ler log'a yazılır). Gerçek gönderim için SMTP ayarlarıyla birlikte. |
| `LOG_LEVEL` | hayır | Varsayılan `info`. |
| `TRUSTED_PROXIES` | hayır | Varsayılan `10.0.0.0/8,172.16.0.0/12,192.168.0.0/16`, Coolify'ın Docker ağı. Aşağıya bakın. |

**Verilmemesi gereken:** `MONITOR_ALLOW_PRIVATE_TARGETS`. Yalnızca yerel geliştirme içindir; açılırsa kullanıcılar monitör adresi olarak iç servisleri (`http://postgres:5432`, `http://169.254.169.254/`) yazıp sunucuya istek attırabilir (SSRF). Verilmediğinde değeri `false`'tur.

`DATABASE_URL` ve `REDIS_URL` compose'da servis adlarıyla (`postgres`, `redis`) kurulur; Coolify'da ayrıca girilmez.

## Proxy ve rate limit
Traefik arkasında her istek proxy'nin adresinden gelir. `TRUSTED_PROXIES` ayarlı olmasaydı rate limit'ler (status sayfası, misafir stream'i, giriş) tüm ziyaretçileri tek istemci sayardı. Uygulama yalnızca bu ağlardan gelen `X-Forwarded-For` başlığına inanır; istemci adresi zincirdeki güvenilmeyen en yakın girdidir (`tests/proxies.rs`). Hatalı bir değerde uygulama başlamaz (log: `TRUSTED_PROXIES: …`).

Bu güven, `app`'e yalnızca proxy üzerinden ulaşılabildiği için güvenlidir. `app`'in port'u doğrudan internete açılırsa varsayılanı daraltın.

## Deploy sırası ve yeniden başlatma
- `migrate`, `postgres` sağlıklı olunca bir kez çalışır (`restart: "no"`). `app`, `worker`, `scheduler` ancak `migrate` başarıyla bitince başlar. Başarısız bir migration yeni sürümü başlatmaz.
- `app` sağlığı `/up` ile izlenir.
- `scheduler` **tek kopya** çalışmalı. Dakika altı tur (`every_thirty_seconds`) `schedule:run` içinde döner; `tini -g` SIGTERM'i alt sürece de iletir, böylece deploy'da durdurma birkaç saniye sürer. `schedule:interrupt` gerekmez (o, sinyal alamayan cron tabanlı kurulumlar içindir).
- Veriler `pgdata` ve `redisdata` volume'larındadır. Coolify'da kaynağı silerken volume'ları silmeyi seçmeyin.

## Yerelde aynı kurulumu denemek
```sh
docker compose -p uptime-e6 -f compose.yaml --env-file <ayrı-bir-env-dosyası> up --build -d
```
`-f compose.yaml` override'ı devre dışı bırakır (Coolify'daki gibi); `-p` ayrı container ve volume'lar kullanır, geliştirme veritabanına dokunmaz.
