FROM rust:latest AS build

RUN apt-get update \
    && apt-get install -y --no-install-recommends pkg-config libssl-dev \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add wasm32-unknown-unknown \
    && cargo install cargo-leptos --version 0.3.11 --locked
WORKDIR /src
COPY . .
RUN cd chat_apps && cargo leptos build --cargo-locked --release

FROM debian:latest
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3 \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 ring \
    && useradd --uid 10001 --gid ring --no-create-home --shell /usr/sbin/nologin ring \
    && mkdir -p /app/chat/target/site /var/lib/rust-ai-ring/chat \
    && chown -R ring:ring /app/chat /var/lib/rust-ai-ring/chat
COPY --from=build --chown=ring:ring /src/chat_apps/target/release/chat-features /app/chat/chat-features
COPY --from=build --chown=ring:ring /src/chat_apps/target/site/ /app/chat/target/site/
WORKDIR /app/chat
USER ring:ring
ENV CHAT_BIND_ADDR=0.0.0.0:3000 \
    LEPTOS_SITE_ADDR=0.0.0.0:3000 \
    LEPTOS_SITE_ROOT=/app/chat/target/site \
    RING_LOG_FORMAT=json
EXPOSE 3000
ENTRYPOINT ["/app/chat/chat-features"]
