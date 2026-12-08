# --- build the editor
FROM node:22-alpine AS ui
WORKDIR /ui
COPY ui/package.json ui/package-lock.json* ./
RUN npm install
COPY ui/ ./
RUN npm run build

# --- build the server (the editor is embedded at compile time)
FROM rust:1-bookworm AS server
WORKDIR /app
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
COPY --from=ui /ui/dist ./ui/dist
RUN cargo build --release

# --- small runtime image
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=server /app/target/release/ferroflow /usr/local/bin/ferroflow
ENV FERRO_DB=/data/ferroflow.db PORT=7878
VOLUME /data
EXPOSE 7878
CMD ["ferroflow"]
