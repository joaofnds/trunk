import { describe, expect, it } from "vitest";
import updaterTargets from "../src-tauri/updater-targets.json";
import { ARM, HomebrewTap } from "./homebrew-tap.js";

const targets: readonly string[] = updaterTargets;

describe("homebrew-cask.sh", () => {
	it("writes the cask for a release tag", async () => {
		const tap = await HomebrewTap.empty();

		const status = tap.release("0.63.0");

		const cask = await tap.cask("trunk");
		expect(status).toBe(0);
		expect(cask).toContain('cask "trunk" do');
		expect(cask).toContain('version "0.63.0"');
		expect(cask).toContain(
			"https://github.com/joaofnds/trunk/releases/download/v0.63.0/Trunk_0.63.0_aarch64.dmg",
		);
		expect(cask).toContain(`sha256 "${ARM}"`);
	});

	it("tells Homebrew that the app updates itself exactly while a Mac target does", async () => {
		const tap = await HomebrewTap.empty();

		tap.release("0.63.0");

		const cask = await tap.cask("trunk");
		expect(cask.includes("\n  auto_updates true\n")).toBe(
			targets.some((target) => target.startsWith("darwin-")),
		);
	});

	it("pins the same cask under the release's own token", async () => {
		const tap = await HomebrewTap.empty();

		tap.release("0.63.0");

		const [latest, pinned] = await Promise.all([
			tap.cask("trunk"),
			tap.cask("trunk@0.63.0"),
		]);
		expect(pinned).toBe(
			latest.replace('cask "trunk" do', 'cask "trunk@0.63.0" do'),
		);
	});

	it.each([
		["0.63.9", "0.64.0"],
		["0.9.0", "0.10.0"],
	])("moves the latest cask from %s to %s", async (older, newer) => {
		const tap = await HomebrewTap.empty();
		tap.release(older);

		tap.release(newer);

		expect(await tap.cask("trunk")).toContain(`version "${newer}"`);
	});

	describe("when the tap already serves a newer version", () => {
		it.each([
			["0.64.0", "0.63.9"],
			["0.10.0", "0.9.0"],
		])("keeps the latest cask at %s and pins %s", async (newer, older) => {
			const tap = await HomebrewTap.empty();
			tap.release(newer);

			tap.release(older);

			const [latest, pinned] = await Promise.all([
				tap.cask("trunk"),
				tap.cask(`trunk@${older}`),
			]);
			expect(latest).toContain(`version "${newer}"`);
			expect(pinned).toContain(`version "${older}"`);
		});
	});

	describe("when a version is not MAJOR.MINOR.PATCH", () => {
		it.each([
			["v1#{system(%q(id))}", "0.63.0"],
			['v1"+`id`+"', "0.63.0"],
			["v0.63", "0.63.0"],
			["v0.63.0.1", "0.63.0"],
			["v0.63.0", "0.63.0#{system(%q(id))}"],
			["v0.63.0", ""],
		])(
			"refuses tag %j with tauri version %j and writes nothing",
			async (tag, tauriVersion) => {
				const tap = await HomebrewTap.empty();

				const status = tap.release(tauriVersion, { tag });

				expect(status).not.toBe(0);
				expect(await tap.files()).toEqual([]);
			},
		);
	});

	it.each([{ arm: "" }, { intel: "" }, { arm: "b".repeat(63) }])(
		"refuses the checksum in %j and writes nothing",
		async (checksum) => {
			const tap = await HomebrewTap.empty();

			const status = tap.release("0.63.0", checksum);

			expect(status).not.toBe(0);
			expect(await tap.files()).toEqual([]);
		},
	);
});
