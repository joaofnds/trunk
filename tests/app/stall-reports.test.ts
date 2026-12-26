import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { ageFile } from "./harness/aged-file.js";
import { removeStaleStallReports } from "./harness/stall-reports.js";

const DAY_MS = 24 * 60 * 60 * 1000;

describe(removeStaleStallReports, () => {
	let dir: string | undefined;

	afterEach(() => {
		if (dir) rmSync(dir, { recursive: true });
		dir = undefined;
	});

	it("removes a stall report written more than a day ago", () => {
		dir = mkdtempSync(join(tmpdir(), "stall-reports-test-"));
		const now = Date.now();
		const stale = ageFile(dir, "trunk-app-host-stall-101.txt", 2 * DAY_MS, now);

		removeStaleStallReports(dir, now);

		expect(existsSync(stale)).toBe(false);
	});

	it("keeps a stall report from the last day", () => {
		dir = mkdtempSync(join(tmpdir(), "stall-reports-test-"));
		const now = Date.now();
		const recent = ageFile(
			dir,
			"trunk-app-host-stall-102.txt",
			DAY_MS / 2,
			now,
		);

		removeStaleStallReports(dir, now);

		expect(existsSync(recent)).toBe(true);
	});

	it("keeps an old file that is not a stall report", () => {
		dir = mkdtempSync(join(tmpdir(), "stall-reports-test-"));
		const now = Date.now();
		const other = ageFile(dir, "trunk-app-host-notes.txt", 2 * DAY_MS, now);

		removeStaleStallReports(dir, now);

		expect(existsSync(other)).toBe(true);
	});
});
