CREATE TABLE kernel_user_companies (
  tenant_id   uuid NOT NULL REFERENCES kernel_tenants(id),
  user_id     uuid NOT NULL REFERENCES kernel_users(id) ON DELETE CASCADE,
  company_id  uuid NOT NULL,
  PRIMARY KEY (tenant_id, user_id, company_id)
);
CREATE INDEX kernel_user_companies_company_idx ON kernel_user_companies (tenant_id, company_id);
