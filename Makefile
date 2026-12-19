.PHONY: doctor test lint

SH_FILES := $(shell git ls-files '*.sh')
BATS_FILES := $(shell git ls-files '*.bats')

# Checks that the tools used by `make test` and `make lint` are installed.
doctor:
	@scripts/doctor.sh

test:
	bats --recursive tests

lint:
	shellcheck $(SH_FILES) $(BATS_FILES)
	shfmt -d -i 2 -ci $(SH_FILES)
	markdownlint-cli2 "**/*.md"
	typos
	scripts/ci/guard.sh
	@if command -v lychee >/dev/null; then lychee --offline --no-progress .; else echo "lint: lychee not installed, link check skipped (CI runs it)"; fi
