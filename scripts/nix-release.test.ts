import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { FakeGh } from "./fake-gh.js";

const SCRIPT = join(import.meta.dirname, "nix-release.sh");
const DOWNLOADS = "https://github.com/joaofnds/trunk/releases/download/v0.63.0";
const MAC = {
	name: "Trunk_0.63.0_aarch64.app.tar.gz",
	url: `${DOWNLOADS}/Trunk_0.63.0_aarch64.app.tar.gz`,
	digest: `sha256:${"a".repeat(64)}`,
};
const LINUX = {
	name: "Trunk_0.63.0_amd64.deb",
	url: `${DOWNLOADS}/Trunk_0.63.0_amd64.deb`,
	digest: `sha256:${"b".repeat(64)}`,
};
const WINDOWS = {
	name: "Trunk_0.63.0_x64-setup.exe",
	url: `${DOWNLOADS}/Trunk_0.63.0_x64-setup.exe`,
	digest: `sha256:${"c".repeat(64)}`,
};

async function describeRelease(...assets: object[]) {
	const gh = await FakeGh.releasing({ tagName: "v0.63.0", assets });

	return gh.run(SCRIPT);
}

describe("nix-release.sh", () => {
	it("gives each Nix system the file of the latest release and its hash", async () => {
		const run = await describeRelease(WINDOWS, LINUX, MAC);

		expect(run.status).toEqual(0);
		expect(JSON.parse(run.stdout)).toEqual({
			version: "0.63.0",
			files: {
				"aarch64-darwin": { url: MAC.url, sha256: "a".repeat(64) },
				"x86_64-linux": { url: LINUX.url, sha256: "b".repeat(64) },
			},
		});
	});

	it("describes the release it is given when a newer one is out", async () => {
		const gh = await FakeGh.releasing(
			{ tagName: "v0.64.0", assets: [] },
			{ tagName: "v0.63.0", assets: [MAC, LINUX] },
		);

		const run = gh.run(SCRIPT, "v0.63.0");

		expect(run.status).toEqual(0);
		expect(JSON.parse(run.stdout).version).toEqual("0.63.0");
	});

	it.each([
		["the macOS file", [LINUX], MAC.name],
		["the Linux file", [MAC], LINUX.name],
		["a hash", [MAC, { ...LINUX, digest: null }], LINUX.name],
		["a SHA-256 hash", [MAC, { ...LINUX, digest: "sha512:ab" }], LINUX.name],
	])("refuses a release without %s", async (_, assets, missing) => {
		const run = await describeRelease(...assets);

		expect(run.status).not.toEqual(0);
		expect(run.stdout).toEqual("");
		expect(run.stderr).toContain(`v0.63.0 has no ${missing} with a SHA-256`);
	});
});
