# Stage 1: Build
FROM rust:1.88-slim-bookworm AS builder

RUN apt-get update && apt-get install -y pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY migrations/ migrations/

RUN cargo build --release && \
    cp target/release/cesar /app/cesar && \
    cp target/release/seed_admin /app/seed_admin

# Stage 2: Runtime
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*

WORKDIR /app
COPY --from=builder /app/cesar .
COPY --from=builder /app/seed_admin .
COPY --from=builder /app/migrations/ ./migrations/
COPY entrypoint.sh .

RUN chmod +x entrypoint.sh

EXPOSE 3000

ENV DATABASE_MAX_CONNECTIONS=5

ENTRYPOINT ["./entrypoint.sh"]
