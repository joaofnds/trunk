import { describe, expect, it } from "vitest";
import { BuiltDraft } from "./built-draft.js";

const PACKAGES = [
	"Trunk-1.2.3-1.x86_64.rpm",
	"Trunk_1.2.3_aarch64.app.tar.gz",
	"Trunk_1.2.3_aarch64.dmg",
	"Trunk_1.2.3_amd64.AppImage",
	"Trunk_1.2.3_amd64.deb",
	"Trunk_1.2.3_x64-setup.exe",
	"Trunk_1.2.3_x64_en-US.msi",
];

describe("release-packages.sh", () => {
	it("passes a release of the packages this run built", async () => {
		const draft = await BuiltDraft.holding(...PACKAGES);

		const run = draft.check();

		expect(run.stderr).toBe("");
		expect(run.status).toBe(0);
	});

	it.each(PACKAGES)("refuses a release whose %s was replaced", async (name) => {
		const draft = await BuiltDraft.holding(...PACKAGES);
		await draft.replace(name);

		const run = draft.check();

		expect(run.status).not.toBe(0);
		expect(run.stderr).toContain(`${name} on the release is not a package`);
	});

	it("passes a release that also holds the feed of its updates", async () => {
		const draft = await BuiltDraft.holding(...PACKAGES);
		await draft.updateFrom("Trunk_1.2.3_aarch64.app.tar.gz");
		draft.addFeed("v1.2.3");

		const run = draft.check();

		expect(run.status).toBe(0);
	});

	it("refuses a release that holds no package", async () => {
		const draft = await BuiltDraft.holding();

		const run = draft.check();

		expect(run.status).not.toBe(0);
		expect(run.stderr).toContain("v1.2.3 holds no package to publish");
	});
});
