use std::path::{Path, PathBuf};

use crate::machines::fixtures::pipes::Hold;

pub(crate) const TRUNK: &str = env!("CARGO_PKG_VERSION");

pub(crate) const MAX_REQUEST_BYTES: usize = 1024;

pub(crate) const HANGS_UP: &str = "hang_up";

pub(crate) const READS_A_MESSAGE: &str = "get_head_commit_message";

pub(crate) const A_MESSAGE_NAMING_AN_ASSET: &str =
    "see trunk-asset://asset/?repo=%2Frepository&rev=head&path=logo.png";

pub(crate) struct Signs {
    pub away: PathBuf,
    pub brief: PathBuf,
    pub silent: PathBuf,
    pub held: Hold,
    pub kept_back: PathBuf,
    pub late: PathBuf,
    pub stuck: PathBuf,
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
owed=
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
{leaves_stuck}	case "$line" in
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
        leaves_stuck = leaves_an_opening_stuck(&signs.stuck),
        keeping = signs.keeping.pipe.display(),
        running = running.display()
    )
}

/// Answers no opening of the repository `stuck` names, until `stuck` is gone and the next
/// command comes.
fn leaves_an_opening_stuck(stuck: &Path) -> String {
    format!(
        r#"	if [ -s '{stuck}' ]; then
		case "$line" in
		*"\"path\":\"$(cat '{stuck}')\""*'"open_repo"'*)
			owed=$id
			continue
			;;
		esac
	elif [ -n "$owed" ]; then
		printf '{{"id":%s,"ok":null}}\n' "$owed"
		owed=
	fi
"#,
        stuck = stuck.display()
    )
}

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
