# The storage server with the first-party providers, and their dependencies at the versions
# pnpm-lock.yaml pins. Build it from the root of the repository: docs/storage-server.md.
FROM node:22-trixie-slim@sha256:45721e27b64d8e502e2f73c1662ecc4ec1e21da6c750402cbff7b508b4e42298 AS build
RUN corepack enable
WORKDIR /src
COPY . .
# image/ depends on the server and the providers, and on nothing else. Its deploy is what they
# need to run, in one folder as npm lays it out; our own packages come packed instead, as npm
# takes them.
ARG IMAGE=@qordia/storage-server-image
RUN pnpm install --frozen-lockfile --filter qordia --filter-prod "$IMAGE..." \
    && pnpm --filter-prod "$IMAGE^..." build \
    && pnpm --filter-prod "$IMAGE^..." pack --pack-destination /packs \
    && pnpm --filter "$IMAGE" deploy --prod \
      --config.inject-workspace-packages=true --config.node-linker=hoisted /app \
    && cd /app \
    && rm -rf package.json pnpm-lock.yaml pnpm-workspace.yaml node_modules/@qordia \
      node_modules/.pnpm node_modules/.modules.yaml node_modules/.package-map.json \
      node_modules/.pnpm-workspace-state-v1.json

# Installed as the docs say, so `npm install` adds a provider of your own in an image made from
# this. Offline, so npm fails rather than take a dependency that is not already there.
FROM node:22-trixie-slim@sha256:45721e27b64d8e502e2f73c1662ecc4ec1e21da6c750402cbff7b508b4e42298
WORKDIR /app
COPY --from=build /app .
COPY --from=build /packs /packs
RUN npm install --offline --no-audit --no-fund /packs/*.tgz && npm cache clean --force
USER node
ENV NODE_ENV=production QORDIA_LISTEN=[::]:8787
EXPOSE 8787
CMD ["node", "node_modules/@qordia/storage-server/dist/main.js"]
