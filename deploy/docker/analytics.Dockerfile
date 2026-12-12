FROM rust:latest AS build

RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY . .
RUN cd analytics_apps && cargo build --locked -p analytics-features --release --bin analytics-server

FROM debian:latest
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10002 ring \
    && useradd --uid 10002 --gid ring --no-create-home --shell /usr/sbin/nologin ring
COPY --from=build --chown=ring:ring /src/analytics_apps/target/release/analytics-server /app/analytics-server
USER ring:ring
ENV ANALYTICS_BIND_ADDR=0.0.0.0:3100 \
    RING_LOG_FORMAT=json
EXPOSE 3100
ENTRYPOINT ["/app/analytics-server"]