SHELL := /bin/bash
OSDK_FLAGS := --target-arch=riscv64 --release
.PHONY: users build boot run
users:
	../scripts/build-user.sh
	../scripts/generate-progs.sh
build: users
	cargo osdk build $(OSDK_FLAGS) --kcmd-args="ostd.log_level=error"
boot:
	cargo osdk run $(OSDK_FLAGS) --kcmd-args="ostd.log_level=error"
run: build
	$(MAKE) boot
