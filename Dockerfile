FROM rust:1-bookworm AS builder

WORKDIR /app
COPY Cargo.toml ./
COPY src ./src
COPY web ./web

RUN cargo build --release

FROM debian:bookworm-slim AS runtime

RUN useradd --create-home --shell /bin/bash aquagrid \
    && mkdir -p /data \
    && chown -R aquagrid:aquagrid /data

COPY --from=builder /app/target/release/aquagrid /usr/local/bin/aquagrid

USER aquagrid
WORKDIR /data

ENV AQUAGRID_ADDR=0.0.0.0:8080
ENV AQUAGRID_DATA_DIR=/data

EXPOSE 8080
VOLUME ["/data"]

CMD ["aquagrid"]
