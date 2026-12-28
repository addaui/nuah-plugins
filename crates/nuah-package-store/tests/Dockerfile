# The tools a room needs: Python with uv, Node with npm.
FROM ghcr.io/astral-sh/uv:0.14.0 AS uv
FROM node:24-bookworm-slim AS node
FROM python:3.13-slim-bookworm
COPY --from=uv /uv /usr/local/bin/uv
COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules/npm /usr/local/lib/node_modules/npm
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm
