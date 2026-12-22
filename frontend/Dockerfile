# syntax=docker/dockerfile:1.7
# Spiffo Panel web - build the Vite SPA, serve it with nginx.
#
# The nginx config lives outside the frontend context. Compose passes it as a
# named build context (`additional_contexts: deploy: ./deploy`). Standalone:
#   docker build --build-context deploy=./deploy -f frontend/Dockerfile frontend

FROM node:22.23-alpine AS build

WORKDIR /app

COPY package.json package-lock.json* npm-shrinkwrap.json* ./

RUN if [ -f package-lock.json ]; then \
      npm ci --no-audit --no-fund; \
    elif [ -f npm-shrinkwrap.json ]; then \
      npm ci --no-audit --no-fund; \
    else \
      npm install --no-audit --no-fund; \
    fi

COPY . .

# Vite reads VITE_* variables at build time. The SPA talks to the same origin;
# /api/v1 is the contract base path (nginx proxies /api/ to the API).
ARG VITE_API_BASE=/api/v1
ENV VITE_API_BASE=${VITE_API_BASE}

RUN npm run build

FROM nginx:1.29-alpine AS runtime

LABEL org.opencontainers.image.title="spiffo-web" \
      org.opencontainers.image.description="Spiffo Panel web UI and API gateway"

# hadolint ignore=DL3022
COPY --from=deploy nginx.conf /etc/nginx/nginx.conf
RUN rm -f /etc/nginx/conf.d/default.conf

COPY --from=build /app/dist /usr/share/nginx/html

# Unprivileged runtime: UID/GID 101 in nginx:alpine. Port 8080 needs no caps.
USER nginx
EXPOSE 8080

HEALTHCHECK --interval=30s --timeout=4s --start-period=10s --retries=3 \
    CMD wget -q -O /dev/null http://127.0.0.1:8080/healthz || exit 1

# Skip the stock entrypoint scripts: they rewrite config files, which breaks a
# read-only root filesystem. The config is static and complete.
ENTRYPOINT ["nginx"]
CMD ["-g", "daemon off;"]