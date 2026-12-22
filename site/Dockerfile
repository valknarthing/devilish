# Base images are pinned by digest (the tag is kept for readers); bump them on purpose with
#   docker buildx imagetools inspect node:24-slim   (and nginx:alpine)
# Stage 1: build. The words and media of the game (src/data, public/media) are committed, so the build
# needs only the site's own sources.
FROM node:24-slim@sha256:f3690d9da7fcdea20facb2f14f08cbd0f6e442164d8b4bae44f11e850597b48f AS builder
RUN npm install -g pnpm@11.21.0
WORKDIR /app
COPY package.json pnpm-lock.yaml ./
RUN pnpm install --frozen-lockfile
COPY . .
# Public address (no trailing slash). Optional: enables canonical links, the sitemap and absolute Open Graph URLs.
ARG SITE_URL=
ENV SITE_URL=${SITE_URL}
RUN pnpm build

# Stage 2: serve
FROM nginx:alpine@sha256:7fc0fb4af7bf006aeb31aea88069976060f8f0a0a86b667126742cc17f4e31ae
COPY --from=builder /app/dist /usr/share/nginx/html
COPY nginx.conf /etc/nginx/conf.d/default.conf
COPY security-headers.conf /etc/nginx/snippets/security-headers.conf
EXPOSE 80
CMD ["nginx", "-g", "daemon off;"]
