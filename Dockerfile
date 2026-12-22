# One image for every service: the server (no arguments), migrate, queue:work, schedule:work.
# Images are pinned so a rebuild next month produces the same environment.

# --- 1. assets: the Vite build, served from public/build -----------------------------------------
FROM node:24.24.0-trixie-slim AS assets
WORKDIR /app
COPY package.json package-lock.json .npmrc ./
RUN --mount=type=cache,target=/root/.npm npm ci --no-audit --no-fund
COPY vite.config.ts tsconfig.json ./
COPY resources ./resources
RUN npm run build

# --- 2. builder: the release binary --------------------------------------------------------------
FROM rust:1.100.1-trixie AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock build.rs rustfmt.toml ./
COPY .cargo ./.cargo
COPY src ./src
COPY database ./database
# The registry and target/ live in BuildKit caches, so a source change rebuilds only this crate,
# not its ~500 dependencies. The binary is copied out because a cache mount isn't in the image.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && install -D target/release/uptime-monitor /out/uptime-monitor

# --- 3. runtime: the binary and the files it reads at run time ------------------------------------
FROM debian:trixie-20261218-slim AS runtime
# ca-certificates: checks call HTTPS sites. curl: the compose healthcheck. tini: see ENTRYPOINT.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl tini \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --user-group --uid 10001 --home-dir /app --no-create-home app
WORKDIR /app
COPY --from=builder /out/uptime-monitor ./uptime-monitor
COPY public ./public
COPY --from=assets /app/public/build ./public/build
COPY resources/views ./resources/views
COPY --chown=app:app storage ./storage

ENV APP_ENV=production \
    APP_DEBUG=false \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000
USER app
EXPOSE 8000

# tini as PID 1 hands SIGTERM to the whole process group (-g): schedule:work starts a schedule:run
# child every minute, and that child must stop too, or `docker stop` waits for SIGKILL.
ENTRYPOINT ["/usr/bin/tini", "-g", "--", "/app/uptime-monitor"]
