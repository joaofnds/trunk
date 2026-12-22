#!/bin/sh
# Cargo starts every binary it builds through this (.cargo/config.toml). A test gets none
# of the developer's git configuration, home or editor, whichever command, editor or tool
# asked cargo for it. The environment variables stop git. libgit2 ignores them and looks
# under HOME and XDG_CONFIG_HOME, so HOME names no folder, where it finds nothing and a
# test that writes to its home fails instead of writing to the developer's.
case "$1" in
*/deps/*)
	exec env -u GIT_EDITOR -u EDITOR -u VISUAL -u XDG_CONFIG_HOME \
		HOME=/nonexistent GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 "$@"
	;;
esac

exec "$@"
