ALTER TABLE kernel_audit_log DROP CONSTRAINT IF EXISTS kernel_audit_log_actor_check;
ALTER TABLE kernel_audit_log
  ADD CONSTRAINT kernel_audit_log_actor_check
  CHECK (actor IN ('user','ai','system','portal'));

ALTER TABLE kernel_action_runs DROP CONSTRAINT IF EXISTS kernel_action_runs_actor_check;
ALTER TABLE kernel_action_runs
  ADD CONSTRAINT kernel_action_runs_actor_check
  CHECK (actor IN ('user','ai','system','portal'));

CREATE TABLE kernel_ai_credentials (
  id             uuid PRIMARY KEY,
  tenant_id      uuid NOT NULL REFERENCES kernel_tenants(id),
  provider       text NOT NULL CHECK (provider IN ('anthropic','openai','gemini','ollama','openai_compatible')),
  label          text NOT NULL,
  base_url       text,
  api_key_enc    bytea,
  default_model  text NOT NULL,
  is_default     boolean NOT NULL DEFAULT false,
  is_active      boolean NOT NULL DEFAULT true,
  created_at     timestamptz NOT NULL DEFAULT now(),
  UNIQUE (tenant_id, label)
);

CREATE TABLE kernel_agents (
  id               uuid PRIMARY KEY,
  tenant_id        uuid NOT NULL REFERENCES kernel_tenants(id),
  code             text NOT NULL,
  name             text NOT NULL,
  instructions     text NOT NULL,
  credential_id    uuid REFERENCES kernel_ai_credentials(id),
  model            text,
  allowed_actions  text[] NOT NULL DEFAULT '{}',
  allowed_tools    text[] NOT NULL DEFAULT '{orbiteus__search_objects,orbiteus__get_object,orbiteus__aggregate_objects,orbiteus__search_knowledge}',
  can_delegate_to  text[] NOT NULL DEFAULT '{}',
  max_steps        integer NOT NULL DEFAULT 8 CHECK (max_steps BETWEEN 1 AND 30),
  schedule_cron    text,
  schedule_tz      text NOT NULL DEFAULT 'UTC',
  schedule_prompt  text,
  run_as_user_id   uuid REFERENCES kernel_users(id),
  active           boolean NOT NULL DEFAULT true,
  is_system        boolean NOT NULL DEFAULT false,
  created_at       timestamptz NOT NULL DEFAULT now(),
  UNIQUE (tenant_id, code)
);

CREATE TABLE kernel_agent_runs (
  id               uuid PRIMARY KEY,
  tenant_id        uuid NOT NULL REFERENCES kernel_tenants(id),
  agent_id         uuid NOT NULL REFERENCES kernel_agents(id),
  user_id          uuid NOT NULL,
  conversation_id  uuid,
  parent_run_id    uuid REFERENCES kernel_agent_runs(id),
  trigger          text NOT NULL CHECK (trigger IN ('chat','manual','schedule','delegation')),
  status           text NOT NULL CHECK (status IN ('queued','running','succeeded','failed','cancelled')),
  prompt           text NOT NULL,
  messages         jsonb NOT NULL DEFAULT '[]',
  output           text,
  error            jsonb,
  tokens_in        integer NOT NULL DEFAULT 0,
  tokens_out       integer NOT NULL DEFAULT 0,
  created_at       timestamptz NOT NULL DEFAULT now(),
  finished_at      timestamptz
);
CREATE INDEX kernel_agent_runs_conv_idx ON kernel_agent_runs (tenant_id, conversation_id, created_at);
CREATE INDEX kernel_agent_runs_user_idx ON kernel_agent_runs (tenant_id, user_id, created_at DESC);

CREATE TABLE kernel_share_links (
  id            uuid PRIMARY KEY,
  tenant_id     uuid NOT NULL REFERENCES kernel_tenants(id),
  object        text NOT NULL,
  record_id     uuid NOT NULL,
  permissions   text[] NOT NULL,
  token_hash    text NOT NULL UNIQUE,
  label         text,
  created_by    uuid NOT NULL REFERENCES kernel_users(id),
  expires_at    timestamptz NOT NULL,
  revoked_at    timestamptz,
  last_used_at  timestamptz,
  created_at    timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE kernel_comments (
  id           uuid PRIMARY KEY,
  tenant_id    uuid NOT NULL REFERENCES kernel_tenants(id),
  object       text NOT NULL,
  record_id    uuid NOT NULL,
  author_kind  text NOT NULL CHECK (author_kind IN ('user','portal')),
  author_id    uuid,
  author_name  text NOT NULL,
  body         text NOT NULL CHECK (length(body) <= 5000),
  created_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX kernel_comments_record_idx ON kernel_comments (tenant_id, object, record_id, created_at);

CREATE TABLE kernel_password_resets (
  id          uuid PRIMARY KEY,
  user_id     uuid NOT NULL REFERENCES kernel_users(id) ON DELETE CASCADE,
  token_hash  text NOT NULL UNIQUE,
  expires_at  timestamptz NOT NULL,
  used_at     timestamptz,
  created_at  timestamptz NOT NULL DEFAULT now()
);
