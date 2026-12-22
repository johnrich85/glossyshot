# Rust toolchain for building and testing. Rust version: keep in step with rust-toolchain.toml.
FROM rust:1.100.1-bookworm

ARG UID=1000
ARG GID=1000

RUN rustup component add clippy rustfmt \
    && rustup target add x86_64-unknown-linux-musl

RUN groupadd -g ${GID} app \
    && useradd -m -u ${UID} -g ${GID} app \
    && mkdir -p /target \
    && chown -R app:app /usr/local/cargo /target

USER app
WORKDIR /app
ENV CARGO_TARGET_DIR=/target
