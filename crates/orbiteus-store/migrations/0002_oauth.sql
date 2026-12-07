CREATE TABLE kernel_oauth_clients (
  id             uuid PRIMARY KEY,
  client_id      text NOT NULL UNIQUE,
  client_name    text NOT NULL,
  redirect_uris  text[] NOT NULL,
  created_at     timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE kernel_oauth_codes (
  code_hash              text PRIMARY KEY,
  client_id              text NOT NULL REFERENCES kernel_oauth_clients(client_id) ON DELETE CASCADE,
  tenant_id              uuid NOT NULL REFERENCES kernel_tenants(id),
  user_id                uuid NOT NULL REFERENCES kernel_users(id) ON DELETE CASCADE,
  redirect_uri           text NOT NULL,
  code_challenge         text NOT NULL,
  expires_at             timestamptz NOT NULL,
  used_at                timestamptz
);

CREATE TABLE kernel_oauth_grants (
  id                  uuid PRIMARY KEY,
  client_id           text NOT NULL REFERENCES kernel_oauth_clients(client_id) ON DELETE CASCADE,
  tenant_id           uuid NOT NULL REFERENCES kernel_tenants(id),
  user_id             uuid NOT NULL REFERENCES kernel_users(id) ON DELETE CASCADE,
  refresh_hash        text NOT NULL UNIQUE,
  refresh_expires_at  timestamptz NOT NULL,
  rotated_at          timestamptz,
  revoked_at          timestamptz,
  created_at          timestamptz NOT NULL DEFAULT now(),
  last_used_at        timestamptz
);
CREATE INDEX kernel_oauth_grants_user_idx ON kernel_oauth_grants (user_id);
