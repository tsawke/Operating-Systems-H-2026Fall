SHELL := /bin/bash
.PHONY: users build run
users:
	../scripts/build-user.sh
	../scripts/generate-progs.sh
build: users
	cargo osdk build --target-arch=riscv64 --release
run: users
	cargo osdk run --target-arch=riscv64 --kcmd-args="ostd.log_level=error" --release
