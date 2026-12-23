# Multi-stage production build (single container serving Rust API + built React/PixiJS web app)
# Compatible with Render, Fly.io, Railway, and iPhone-only cloud workflows.
# Zero secrets baked into frontend bundle (uses server-side HttpOnly session cookies).

FROM node:20-alpine AS web-builder
WORKDIR /app
COPY package.json package-lock.json* ./
COPY packages/shared-types/package.json packages/shared-types/
COPY apps/web/package.json apps/web/
RUN npm install --no-audit --no-fund
COPY packages/shared-types packages/shared-types
COPY apps/web apps/web
RUN npm run build:web

FROM rust:1-slim-bookworm AS rust-builder
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
COPY migrations migrations
COPY services/simulation/Cargo.toml services/simulation/Cargo.lock services/simulation/
COPY services/simulation/src services/simulation/src
WORKDIR /app/services/simulation
RUN cargo build --release --locked

FROM debian:bookworm-slim AS runtime
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=rust-builder /app/services/simulation/target/release/living-world-simulation /usr/local/bin/living-world-simulation
COPY --from=web-builder /app/apps/web/dist /app/public

ENV HOST=0.0.0.0
ENV PORT=8080
ENV STATIC_DIR=/app/public
ENV COOKIE_SECURE=true
EXPOSE 8080

CMD ["living-world-simulation"]
