FROM node:24-bookworm-slim AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
RUN npm run build

FROM rust:bookworm AS builder
WORKDIR /app
COPY . .
RUN cargo build --locked --release --package laravel

FROM debian:bookworm-slim
WORKDIR /app
RUN apt-get update \
    && apt-get install --yes --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/laravel /usr/local/bin/laravel
COPY --from=assets /app/public ./public
COPY resources/views ./resources/views
COPY storage ./storage
ENV SERVER_HOST=0.0.0.0 SERVER_PORT=8080
EXPOSE 8080
CMD ["laravel"]
