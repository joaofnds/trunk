import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { FakeGh } from "./fake-gh.js";

const SCRIPT = join(import.meta.dirname, "draft-release.sh");
const TAG = "v1.2.3";

describe("draft-release.sh", () => {
	it("creates a draft for a tag with no release", async () => {
		const gh = await FakeGh.answering("", "42");

		const run = gh.run(SCRIPT, TAG);

		expect(run.status).toBe(0);
		expect(run.stdout).toBe("42\n");
	});

	it("reuses the draft a tag already has", async () => {
		const gh = await FakeGh.answering("41 true", "42");

		const run = gh.run(SCRIPT, TAG);

		expect(run.status).toBe(0);
		expect(run.stdout).toBe("41\n");
	});

	it("refuses a tag whose release is published", async () => {
		const gh = await FakeGh.answering("41 false", "42");

		const run = gh.run(SCRIPT, TAG);

		expect(run.status).toBe(1);
		expect(run.stdout).toBe("");
	});
});
