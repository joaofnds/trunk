use std::path::{Path, PathBuf};

use crate::machines::fixtures::pipes::Hold;

/// The version the scripts' first message names, this Trunk's own, since a viewer
/// follows no server on another.
pub(crate) const TRUNK: &str = env!("CARGO_PKG_VERSION");

pub(crate) const MAX_REQUEST_BYTES: usize = 1024;

/// The command the script answers by ending the connection.
pub(crate) const HANGS_UP: &str = "hang_up";

/// The command the script answers with `A_MESSAGE_NAMING_AN_ASSET`.
pub(crate) const READS_A_MESSAGE: &str = "get_head_commit_message";

/// A commit message that holds the URL of an asset in `/repository`, written as that
/// repository's server writes one.
pub(crate) const A_MESSAGE_NAMING_AN_ASSET: &str =
    "see trunk-asset://asset/?repo=%2Frepository&rev=head&path=logo.png";

/// Files a test makes to change what the script does from then on.
pub(crate) struct Signs {
    /// While this file is there the script ends every connection before it says
    /// anything, as one to a machine that does not answer ends.
    pub away: PathBuf,
    /// While this file is there a connection ends as soon as it is made.
    pub brief: PathBuf,
    /// While this file is there a connection to the machine it names is taken and
    /// never answered, as one is when what a machine is sent is dropped on the way.
    pub silent: PathBuf,
    /// Where a silent script waits for as long as it runs, whatever becomes of its
    /// own input, by writing until the pipe is full.
    pub held: Hold,
    /// While this file names a repository, a script keeps back its answer to the
    /// command that opens it.
    pub kept_back: PathBuf,
    /// While this file is there a script keeps back its first message.
    pub late: PathBuf,
    /// Where a script waits before it says what it keeps back, by writing more than
    /// the pipe takes, so it says it once a test has read it all.
    pub keeping: Hold,
}

/// The first message names a beat so rare that none falls due inside a test. It
/// holds the pipe at `running` open for as long as it runs.
pub(crate) fn server_script(heard: &Path, running: &Path, signs: &Signs) -> String {
    format!(
        r#"#!/bin/sh
heard='{heard}'
exec 3<>'{running}'
if [ "$(cat '{silent}' 2>/dev/null)" = "$1" ]; then
	echo silent >>"$heard"
	while printf '%1024s' ' '; do :; done 2>/dev/null >'{held}'
	exit 255
fi
if [ -e '{away}' ]; then
	echo refused >>"$heard"
	exit 255
fi
echo connected >>"$heard"
[ -e '{late}' ] && printf '%70000s' ' ' >'{keeping}'
printf '{{"trunk":"{TRUNK}","beatMs":3600000,"maxRequestBytes":{MAX_REQUEST_BYTES}}}\n'
[ -e '{brief}' ] && exit 0
while read -r line; do
	printf '%s\n' "$line" >>"$heard"
	case "$line" in
	*'"{HANGS_UP}"'*) exit 0 ;;
	esac
	if [ -s '{kept_back}' ]; then
		case "$line" in
		*"\"path\":\"$(cat '{kept_back}')\""*'"open_repo"'*) printf '%70000s' ' ' >'{keeping}' ;;
		esac
	fi
	id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
	case "$line" in
	*'"asset"'*) printf '{{"id":%s,"bytes":3,"mime":"text/html"}}\nPNG' "$id" ;;
	*'"{READS_A_MESSAGE}"'*) printf '{{"id":%s,"ok":"%s"}}\n' "$id" '{A_MESSAGE_NAMING_AN_ASSET}' ;;
	*) printf '{{"id":%s,"ok":null}}\n' "$id" ;;
	esac
done
"#,
        heard = heard.display(),
        away = signs.away.display(),
        brief = signs.brief.display(),
        silent = signs.silent.display(),
        held = signs.held.pipe.display(),
        kept_back = signs.kept_back.display(),
        late = signs.late.display(),
        keeping = signs.keeping.pipe.display(),
        running = running.display()
    )
}

/// A server that keeps the answer to a command until it has heard a beat. Its first
/// message names a beat every millisecond.
pub(crate) const BEAT_FIRST_SCRIPT: &str = concat!(
    r#"#!/bin/sh
printf '{"trunk":""#,
    env!("CARGO_PKG_VERSION"),
    r#"","beatMs":1,"maxRequestBytes":1024}\n'
owed=
while read -r line; do
	case "$line" in
	*'"beat"'*)
		if [ -n "$owed" ]; then
			printf '{"id":%s,"ok":null}\n' "$owed"
			owed=
		fi
		;;
	*) owed=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9]*\).*/\1/p') ;;
	esac
done
"#
);

/// A server that answers its first request with a raw reply to a request nothing
/// made, stating more bytes than any machine holds, and then goes on reading. It
/// holds the pipe at `running` open for as long as it runs.
pub(crate) fn unasked_script(running: &Path) -> String {
    format!(
        r#"#!/bin/sh
exec 3<>'{running}'
printf '{{"trunk":"{TRUNK}","beatMs":3600000,"maxRequestBytes":{MAX_REQUEST_BYTES}}}\n'
read -r line
printf '{{"id":999,"bytes":18446744073709551615,"mime":"image/png"}}\n'
while read -r line; do :; done
"#,
        running = running.display()
    )
}
