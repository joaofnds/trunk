import { writeFileSync } from "node:fs";

/** The UID macOS gives the first account a person signs in to. */
const FIRST_UID = 501;

/** Writes `names` to `path` as dscl prints the accounts of a Mac where each
 *  signs in with a password, which a Trunk built with `test-util` reads in
 *  place of dscl when `TRUNK_ACCOUNTS` names the file. */
export function writeAccounts(path: string, names: readonly string[]): void {
	const records = names
		.map(
			(name, index) =>
				`<dict><key>dsAttrTypeStandard:AuthenticationAuthority</key><array><string>;ShadowHash;</string></array><key>dsAttrTypeStandard:RecordName</key><array><string>${name}</string></array><key>dsAttrTypeStandard:UniqueID</key><array><string>${FIRST_UID + index}</string></array></dict>`,
		)
		.join("");
	writeFileSync(
		path,
		`<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><array>${records}</array></plist>\n`,
	);
}
