#!/bin/sh
# Stands in for the tools a build for another system calls, the C compiler, the
# archiver, the resource compiler and pkg-config, and writes each output empty
# (`just clippy-linux`, `just clippy-windows`).

# How embed-resource tells llvm-rc from the other resource compilers.
[ "${2:-}" = "/?" ] && echo "Resource Converter"

previous=""
for argument; do
	case "$argument" in
		-Fo*) : >"${argument#-Fo}" ;;
		-out:*) : >"${argument#-out:}" ;;
		# How openssl-sys reads the version of the headers it builds against.
		-E) echo RUST_VERSION_OPENSSL_0x30000000L ;;
		--modversion) echo 999.0.0 ;;
	esac
	case "$previous" in
		-o | /fo) : >"$argument" ;;
	esac
	previous="$argument"
done
