.PHONY: test prune-build-cache

# Non-technical / agent path: test then cap target/ (see scripts/prune-build-cache.sh).
test:
	cargo test --workspace
	$(MAKE) prune-build-cache

prune-build-cache:
	sh scripts/prune-build-cache.sh
