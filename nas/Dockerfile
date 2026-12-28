FROM rust:1.88-bookworm AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock build.rs ./
COPY src src
COPY scripts scripts
COPY nas/Cargo.toml nas/Cargo.lock nas/
COPY nas/src nas/src
COPY nas/web nas/web
RUN cargo build --release --locked --manifest-path nas/Cargo.toml

FROM debian:bookworm-slim
COPY --from=build /app/nas/target/release/allmedia /usr/local/bin/allmedia
USER 65534:65534
EXPOSE 8787
ENTRYPOINT ["allmedia", "serve", "--bind", "0.0.0.0:8787"]
CMD ["--dir", "/media"]
