# The image of one of the services: docs/state-service.md and docs/admin-service.md. Build it from
# the root of the repository, with the service's crate as `SERVICE`.
FROM rust:1.99.0-trixie AS build
WORKDIR /src
COPY . .
# Both at once, as they share most of what is slow to build.
RUN cargo build --release --locked -p qordia-state-server -p qordia-admin-server

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libssl3t64 \
    && rm -rf /var/lib/apt/lists/*
ARG SERVICE
# Without it, the line after would copy the whole folder.
RUN test -n "$SERVICE"
COPY --from=build /src/target/release/$SERVICE /usr/local/bin/service
# With the notices that `node tools/release/notices.mjs $SERVICE` writes for a release, if there.
COPY LICENSE-APACHE LICENSE-MIT NOTICE THIRD_PARTY_NOTICES.tx[t] /usr/share/doc/qordia/
USER nobody
ENV QORDIA_LISTEN=0.0.0.0:8787
EXPOSE 8787
CMD ["service"]
