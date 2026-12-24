SHELL := /bin/bash
PROGRAM ?= efd_resources

.PHONY: run users build_user_programs generate_progs_rs
users:
	python3 scripts/sync-answers.py
	printf %s "$(PROGRAM)" > src/init_process_name.txt
	./scripts/build-users.sh
build_user_programs: users
generate_progs_rs: users
ifeq ($(strip $(PROOF_SOCKET)),)
PROOF_ARGS :=
else
PROOF_ARGS := --qemu-args="-chardev socket,path=$(PROOF_SOCKET),server=on,wait=off,id=a4proof" --qemu-args="-gdb chardev:a4proof" --qemu-args="-S"
endif
run: users
	cargo osdk run --target-arch=riscv64 --release --kcmd-args="ostd.log_level=error" $(PROOF_ARGS)
