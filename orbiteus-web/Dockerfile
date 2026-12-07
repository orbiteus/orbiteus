FROM node:22-bookworm AS build
WORKDIR /web
COPY orbiteus-web/package.json orbiteus-web/pnpm-lock.yaml* ./
RUN corepack enable && corepack prepare pnpm@9.15.9 --activate && pnpm install --frozen-lockfile || pnpm install
COPY orbiteus-web/ ./
RUN pnpm build

FROM nginx:1.27-alpine
COPY deploy/nginx.web.conf /etc/nginx/conf.d/default.conf
COPY --from=build /web/dist /usr/share/nginx/html
USER nginx
