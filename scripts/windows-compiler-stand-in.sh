#!/bin/sh
# Stands in for the C compiler, the archiver and the resource compiler of a Windows
# build, writing each output empty (`just clippy-windows`).

# How embed-resource tells llvm-rc from the other resource compilers.
[ "${2:-}" = "/?" ] && echo "Resource Converter"

previous=""
for argument; do
	case "$argument" in
		-Fo*) : >"${argument#-Fo}" ;;
		-out:*) : >"${argument#-out:}" ;;
	esac
	case "$previous" in
		-o | /fo) : >"$argument" ;;
	esac
	previous="$argument"
done
