.PHONY: doctor test lint

# Checks that the tools used by `make test` and `make lint` are installed.
doctor:
	@scripts/doctor.sh

test:
	bats --recursive tests

lint:
	git ls-files -z '*.sh' '*.bats' | xargs -0 --no-run-if-empty shellcheck
	git ls-files -z '*.sh' | xargs -0 --no-run-if-empty shfmt -d -i 2 -ci
	actionlint
	markdownlint-cli2 "**/*.md"
	typos
	scripts/ci/guard.sh
	@if command -v lychee >/dev/null; then lychee --offline --no-progress .; else echo "lint: lychee not installed, link check skipped (CI runs it)"; fi
