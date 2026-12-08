SHELL := /bin/bash
.DEFAULT_GOAL := help

CARGO ?= cargo
NPM ?= npm
WEB_DIR := web
CONTRACT_PKG := polaris-escrow
BACKEND_PKG := polaris-backend
WASM_TARGET := wasm32-unknown-unknown

.PHONY: help
help: ## Show available targets
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) \
		| sort \
		| awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-18s\033[0m %s\n", $$1, $$2}'

.PHONY: fmt
fmt: ## Format the Rust workspace
	$(CARGO) fmt --all

.PHONY: fmt-check
fmt-check: ## Verify Rust formatting in CI mode
	$(CARGO) fmt --all -- --check

.PHONY: lint
lint: ## Run Clippy across all Rust targets
	$(CARGO) clippy --workspace --all-targets --all-features -- -D warnings

.PHONY: test
test: ## Run the full Rust test suite
	$(CARGO) test --workspace

.PHONY: test-contract
test-contract: ## Run only the Soroban contract tests
	$(CARGO) test --package $(CONTRACT_PKG)

.PHONY: test-backend
test-backend: ## Run only the backend tests
	$(CARGO) test --package $(BACKEND_PKG)

.PHONY: build-wasm
build-wasm: ## Build the optimized contract WASM artifact
	$(CARGO) build --package $(CONTRACT_PKG) --target $(WASM_TARGET) --release

.PHONY: web-install
web-install: ## Install web dependencies from the lockfile
	cd $(WEB_DIR) && $(NPM) ci

.PHONY: web-check
web-check: ## Typecheck and lint the web client
	cd $(WEB_DIR) && $(NPM) run typecheck && $(NPM) run lint

.PHONY: web-build
web-build: ## Build the production web bundle
	cd $(WEB_DIR) && $(NPM) run build

.PHONY: check
check: fmt-check lint test web-check web-build ## Run every check CI runs locally
