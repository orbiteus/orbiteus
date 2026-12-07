ALTER TABLE m_okmod_item
  ADD CONSTRAINT m_okmod_item_tenant_number_key UNIQUE (tenant_id, number);
