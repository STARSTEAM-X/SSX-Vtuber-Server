FROM rust:1-slim-bookworm AS build
WORKDIR /server
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN cargo build --release --locked

FROM debian:bookworm-slim
COPY --from=build /server/target/release/ssx-vtuber-server /usr/local/bin/
CMD ["ssx-vtuber-server"]
