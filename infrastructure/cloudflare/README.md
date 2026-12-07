# Cloudflare Frontend & Tunnel Configuration

- Frontend static assets (`apps/web/dist`) deploy to **Cloudflare Pages** (`apps/web/public/_redirects`) or **Cloudflare Workers Static Assets** (`apps/web/wrangler.jsonc`).
- API traffic is routed through **Cloudflare Zero Trust Tunnel (`cloudflared`)** to the OCI compute host (`127.0.0.1:8080`) without exposing application or database ports publicly.
- Turnstile verification (`TURNSTILE_SECRET_KEY` / `VITE_TURNSTILE_SITE_KEY`) and Cloudflare R2 artifact storage (`R2_*`) are configured via environment variables.
