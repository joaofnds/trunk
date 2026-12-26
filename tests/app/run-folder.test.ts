import {
	existsSync,
	mkdtempSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { RunFolder } from "./harness/run-folder.js";

describe(RunFolder, () => {
	let built: string;
	let run: RunFolder;
	beforeEach(() => {
		built = mkdtempSync(join(tmpdir(), "trunk-built-"));
		run = RunFolder.create();
	});
	afterEach(async () => {
		await run.remove();
		rmSync(built, { recursive: true });
	});

	it("keeps a program as it was when a build replaces it during the run", () => {
		const program = join(built, "trunk");
		writeFileSync(program, "built before the run");

		const own = run.ownCopyOf(program);
		writeFileSync(program, "built during the run");

		expect(readFileSync(own, "utf8")).toBe("built before the run");
	});

	it("leaves nothing behind once the run is over", async () => {
		const program = join(built, "trunk");
		writeFileSync(program, "built before the run");
		const own = run.ownCopyOf(program);

		await run.remove();

		expect(existsSync(own)).toBe(false);
	});
});
