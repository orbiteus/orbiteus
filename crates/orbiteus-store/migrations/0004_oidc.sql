CREATE TABLE kernel_user_identities (
  id             uuid PRIMARY KEY,
  user_id        uuid NOT NULL REFERENCES kernel_users(id) ON DELETE CASCADE,
  issuer         text NOT NULL,
  subject        text NOT NULL,
  email          text NOT NULL,
  created_at     timestamptz NOT NULL DEFAULT now(),
  last_login_at  timestamptz,
  UNIQUE (issuer, subject)
);
