import { readdirSync, rmSync, statSync } from "node:fs";
import { join } from "node:path";

const PREFIX = "trunk-app-host-stall-";
const KEPT_MS = 24 * 60 * 60 * 1000;

export function stallReportPath(dir: string, pid: number): string {
	return join(dir, `${PREFIX}${pid}.txt`);
}

/** Nothing else removes a stall report, and each is a few hundred kilobytes, so the next
 *  stall removes those older than a day, leaving the ones a run is still being read for. */
export function removeStaleStallReports(dir: string, now: number): void {
	for (const name of readdirSync(dir)) {
		if (!name.startsWith(PREFIX)) continue;

		// Another worker sampling a stall at the same moment may remove it first.
		const path = join(dir, name);
		const written = statSync(path, { throwIfNoEntry: false })?.mtimeMs;
		if (written !== undefined && now - written > KEPT_MS) {
			rmSync(path, { force: true });
		}
	}
}
