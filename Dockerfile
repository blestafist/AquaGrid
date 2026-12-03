FROM rust:1-bookworm AS builder

RUN rustup target add wasm32-unknown-unknown \
    && cargo install wasm-bindgen-cli --version 0.2.114 --locked

WORKDIR /app
COPY Cargo.toml ./
COPY src ./src
COPY web ./web

RUN cargo build --release --lib --target wasm32-unknown-unknown \
    && wasm-bindgen --target web --no-typescript --out-dir web --out-name play target/wasm32-unknown-unknown/release/aquagrid.wasm \
    && cargo build --release

FROM debian:bookworm-slim AS runtime

RUN useradd --create-home --shell /bin/bash aquagrid \
    && mkdir -p /data \
    && chown -R aquagrid:aquagrid /data

COPY --from=builder /app/target/release/aquagrid /usr/local/bin/aquagrid
COPY --from=builder /app/web/play.js /app/web/play_bg.wasm /usr/local/share/aquagrid/

USER aquagrid
WORKDIR /data

ENV AQUAGRID_ADDR=0.0.0.0:18083
ENV AQUAGRID_DATA_DIR=/data
ENV AQUAGRID_WASM_DIR=/usr/local/share/aquagrid

EXPOSE 18083
VOLUME ["/data"]

CMD ["aquagrid"]
