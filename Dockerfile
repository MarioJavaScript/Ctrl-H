# Un solo programa que sirve la página y los datos.
# data/build/ no está en git: genéralo antes (ver README) y construye desde la raíz del repo.
FROM node:26-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ ./
RUN npm run build

FROM rust:1-slim AS api
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY data/ref/ data/ref/
RUN cargo build --release --locked --bin api

FROM debian:stable-slim
WORKDIR /app
COPY --from=api /app/target/release/api ./
COPY --from=web /web/dist web/dist
COPY data/build/ data/build/
USER nobody
ENV PORT=3000
EXPOSE 3000
CMD ["./api"]
