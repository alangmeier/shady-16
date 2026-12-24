# 1. Web app
FROM debian:bookworm-20261218-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c AS web
# Keep in sync with FLUTTER_VERSION in .github/workflows/ci.yml; pubspec.lock depends on it.
ARG FLUTTER_VERSION=3.50.3
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl git unzip xz-utils \
 && rm -rf /var/lib/apt/lists/* \
 && git clone -q --depth 1 --branch "${FLUTTER_VERSION}" https://github.com/flutter/flutter.git /opt/flutter
ENV PATH=/opt/flutter/bin:$PATH
RUN flutter --disable-analytics && flutter --version
WORKDIR /src/app
COPY app/pubspec.yaml app/pubspec.lock ./
RUN flutter pub get --enforce-lockfile
COPY app/ ./
COPY scripts/check-web-build.sh /src/scripts/
RUN flutter build web --release --no-web-resources-cdn \
 && /src/scripts/check-web-build.sh build/web

# 2. Server
FROM rust:1.100.1-slim-bookworm@sha256:47145dcd375f5f2a29b245a79009b5a341c6001cf42e9bff5f5e5ab9f4abf16a AS server
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY core core
COPY server server
# Git commit reported by /api/health; CI passes it, a local build leaves it empty.
ARG SHADY_COMMIT
RUN SHADY_COMMIT="${SHADY_COMMIT:-}" cargo build --release --locked -p shady-server

# 3. Runtime
FROM debian:bookworm-20261218-slim@sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --home-dir /data shady \
 && mkdir -p /data /config \
 && chown shady /data

COPY --from=server /src/target/release/shady /usr/local/bin/shady
COPY --from=web /src/app/build/web /usr/share/shady/web

ENV SHADY_CONFIG=/config/shady.toml \
    SHADY_DATA_DIR=/data \
    SHADY_WEB_DIR=/usr/share/shady/web \
    SHADY_BIND=0.0.0.0:8080

USER shady
VOLUME ["/data"]
EXPOSE 8080
CMD ["shady"]
