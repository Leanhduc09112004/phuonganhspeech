# Stage 1: Build release binary
FROM rust:1-slim-bookworm AS builder

RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Cache dependencies first
COPY Cargo.toml Cargo.lock* ./
RUN mkdir -p src static \
    && echo "fn main() {}" > src/main.rs \
    && echo "" > static/index.html \
    && cargo build --release \
    && rm -rf src static

# Copy actual source and build
COPY src ./src
COPY static ./static
RUN touch src/main.rs && cargo build --release

# Stage 2: Minimal runtime image (~30MB)
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
    antiword \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/target/release/phuonganhspeech /usr/local/bin/phuonganhspeech

ENV PORT=3000
EXPOSE 3000

CMD ["phuonganhspeech"]
