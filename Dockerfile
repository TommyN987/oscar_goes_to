# One image holds the binary and the built SPA (spec rule 2.4.1).

FROM node:26.13.1-trixie-slim AS spa
WORKDIR /build/frontend
# No lifecycle scripts: installing pnpm needs none, so none from the registry may run.
RUN npm install --global --ignore-scripts pnpm@12.21.0
COPY frontend/package.json frontend/pnpm-lock.yaml frontend/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY frontend/ ./
RUN pnpm run build

FROM rust:1.99.1-slim-trixie AS binary
WORKDIR /build
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates/ crates/
# No database is reachable here, so the SQL is checked against the committed metadata in .sqlx.
COPY .sqlx/ .sqlx/
ENV SQLX_OFFLINE=true
# The release image is built with no feature, so it has no fake identity (spec rule 3.4.1).
# Only `just image-test` passes `fake-identity`, for the end-to-end run (spec rule 2.3.4).
ARG CARGO_FEATURES=""
RUN cargo build --release --locked --bin gold-ballot ${CARGO_FEATURES:+--features "$CARGO_FEATURES"}

FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=binary /build/target/release/gold-ballot /app/gold-ballot
COPY --from=spa /build/frontend/build /app/spa
# The season files, which the import job reads from the image built with them (spec rule 4.1.8).
COPY seasons/ /app/seasons/
ENV SPA_DIR=/app/spa
# Cloud Run and Render override PORT; this default serves a plain `docker run`.
ENV PORT=8080
EXPOSE 8080
USER nonroot
ENTRYPOINT ["/app/gold-ballot"]
