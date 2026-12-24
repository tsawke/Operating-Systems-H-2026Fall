SHELL := /bin/bash
.PHONY: build test run
build:
	cargo osdk build --target-arch=riscv64
test:
	cargo osdk test --target-arch=riscv64
run: test
