ALTER TABLE kernel_agents
  ADD COLUMN IF NOT EXISTS owner_user_id uuid REFERENCES kernel_users(id),
  ADD COLUMN IF NOT EXISTS visibility text NOT NULL DEFAULT 'tenant',
  ADD COLUMN IF NOT EXISTS shared_roles text[] NOT NULL DEFAULT '{}';

DO $$
BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_constraint WHERE conname = 'kernel_agents_visibility_check'
  ) THEN
    ALTER TABLE kernel_agents
      ADD CONSTRAINT kernel_agents_visibility_check
      CHECK (visibility IN ('personal','team','tenant'));
  END IF;
END$$;

ALTER TABLE kernel_ai_credentials
  ADD COLUMN IF NOT EXISTS egress_class text NOT NULL DEFAULT 'cloud',
  ADD COLUMN IF NOT EXISTS allow_vendor_train boolean NOT NULL DEFAULT false,
  ADD COLUMN IF NOT EXISTS redact_sensitive boolean NOT NULL DEFAULT true,
  ADD COLUMN IF NOT EXISTS max_tool_result_bytes integer NOT NULL DEFAULT 32768;

DO $$
BEGIN
  IF NOT EXISTS (
    SELECT 1 FROM pg_constraint WHERE conname = 'kernel_ai_credentials_egress_check'
  ) THEN
    ALTER TABLE kernel_ai_credentials
      ADD CONSTRAINT kernel_ai_credentials_egress_check
      CHECK (egress_class IN ('local','private','cloud'));
  END IF;
END$$;

UPDATE kernel_ai_credentials SET egress_class = 'local' WHERE provider = 'ollama';

CREATE TABLE IF NOT EXISTS kernel_eval_suites (
  id          uuid PRIMARY KEY,
  tenant_id   uuid NOT NULL REFERENCES kernel_tenants(id),
  name        text NOT NULL,
  agent_code  text NOT NULL,
  created_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS kernel_eval_cases (
  id             uuid PRIMARY KEY,
  tenant_id      uuid NOT NULL REFERENCES kernel_tenants(id),
  suite_id       uuid NOT NULL REFERENCES kernel_eval_suites(id) ON DELETE CASCADE,
  prompt         text NOT NULL,
  expected_tools text[] NOT NULL DEFAULT '{}',
  must_not_call  text[] NOT NULL DEFAULT '{}',
  source         text NOT NULL DEFAULT 'manual',
  source_run_id  uuid REFERENCES kernel_agent_runs(id),
  created_at     timestamptz NOT NULL DEFAULT now(),
  CHECK (source IN ('manual','from_run','from_confirm_reject'))
);

CREATE TABLE IF NOT EXISTS kernel_eval_results (
  id         uuid PRIMARY KEY,
  tenant_id  uuid NOT NULL REFERENCES kernel_tenants(id),
  suite_id   uuid NOT NULL REFERENCES kernel_eval_suites(id) ON DELETE CASCADE,
  run_at     timestamptz NOT NULL DEFAULT now(),
  passed     boolean NOT NULL,
  report     jsonb NOT NULL DEFAULT '{}'
);
