FROM rust:1-slim-bookworm AS builder

WORKDIR /src
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src
RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime

LABEL org.opencontainers.image.title="cook-docs" \
      org.opencontainers.image.description="Automatically generate Markdown documentation for Cooklang recipes" \
      org.opencontainers.image.source="https://github.com/nicholaswilde/cook-docs" \
      org.opencontainers.image.licenses="Apache-2.0"

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates webp \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /src/target/release/cook-docs /usr/local/bin/cook-docs

WORKDIR /recipes
ENTRYPOINT ["cook-docs"]
