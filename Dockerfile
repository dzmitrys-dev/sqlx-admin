FROM rust:1.94-slim AS builder
WORKDIR /app
COPY . .
RUN cargo build -p axum-saas-demo --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/axum-saas-demo /usr/local/bin/axum-saas-demo
ENV PORT=8080
CMD ["axum-saas-demo"]
