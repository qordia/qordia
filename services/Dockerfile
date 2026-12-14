# The image of one of the services: docs/state-service.md and docs/admin-service.md. Build it from
# the root of the repository, with the service's crate as `SERVICE`.
FROM rust:1.99.0-trixie AS build
ARG SERVICE
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p "$SERVICE" && mv "target/release/$SERVICE" /service

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3t64 \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /service /usr/local/bin/service
USER nobody
ENV QORDIA_LISTEN=0.0.0.0:8787
EXPOSE 8787
CMD ["service"]
