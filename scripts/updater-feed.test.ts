import { describe, expect, it } from "vitest";
import { UpdaterDraft } from "./updater-draft.js";

const MAC = "Trunk_1.2.3_aarch64.app.tar.gz";
const LINUX = "Trunk_1.2.3_amd64.AppImage";
const SETUP = "Trunk_1.2.3_x64-setup.exe";
const MSI = "Trunk_1.2.3_x64_en-US.msi";

describe("updater-feed.sh", () => {
	it("adds nothing while no target updates in the app", async () => {
		const draft = await UpdaterDraft.holding(MAC);

		const added = draft.addFeed("v1.2.3", { key: "" });

		expect(added).toBe(true);
		expect(await draft.files()).toEqual([MAC]);
	});

	it("adds nothing to a pre-release", async () => {
		const draft = await UpdaterDraft.holding(MAC);
		await draft.updateFrom(MAC);

		const added = draft.addFeed("v1.2.3-rc.1");

		expect(added).toBe(true);
		expect(await draft.files()).toEqual([MAC]);
	});

	it.each([MAC, LINUX, SETUP, MSI])(
		"adds a feed with %s signed for the release's version",
		async (name) => {
			const draft = await UpdaterDraft.holding(name);
			await draft.updateFrom(name);

			const added = draft.addFeed("v1.2.3");

			expect(added).toBe(true);
			expect(await draft.feed()).toBe(`${name} signed for 1.2.3\n`);
		},
	);

	it("adds a feed of every package the updates come from", async () => {
		const draft = await UpdaterDraft.holding(MAC, LINUX, MSI);
		await draft.updateFrom(MAC, LINUX);

		const added = draft.addFeed("v1.2.3");

		expect(added).toBe(true);
		expect(await draft.feed()).toBe(
			`${MAC} signed for 1.2.3\n${LINUX} signed for 1.2.3\n`,
		);
	});

	it("replaces the feed a run before it added", async () => {
		const draft = await UpdaterDraft.holding(MAC);
		await draft.updateFrom(MAC);
		draft.addFeed("v1.2.3");

		const added = draft.addFeed("v1.2.4");

		expect(added).toBe(true);
		expect(await draft.feed()).toBe(`${MAC} signed for 1.2.4\n`);
	});

	it("leaves the feed of a published release alone", async () => {
		const draft = await UpdaterDraft.holding(MAC);
		await draft.updateFrom(MAC);
		await draft.publish();

		const added = draft.addFeed("v1.2.3");

		expect(added).toBe(false);
		expect(await draft.files()).toEqual([MAC]);
	});

	it("adds no feed when a package is not the one that was built", async () => {
		const draft = await UpdaterDraft.holding(MAC, LINUX);
		await draft.updateFrom(MAC, LINUX);
		await draft.replace(LINUX);

		const added = draft.addFeed("v1.2.3");

		expect(added).toBe(false);
		expect(await draft.files()).toEqual([MAC, LINUX]);
	});

	it("adds no feed when a package is missing from the release", async () => {
		const draft = await UpdaterDraft.holding(MAC);
		await draft.updateFrom(MAC, LINUX);

		const added = draft.addFeed("v1.2.3");

		expect(added).toBe(false);
		expect(await draft.files()).toEqual([MAC]);
	});

	it("adds no feed without the signing key", async () => {
		const draft = await UpdaterDraft.holding(MAC);
		await draft.updateFrom(MAC);

		const added = draft.addFeed("v1.2.3", { key: "" });

		expect(added).toBe(false);
		expect(await draft.files()).toEqual([MAC]);
	});
});
