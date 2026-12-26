import { describe, expect, it } from "vitest";
import { MainCaches } from "./main-caches.js";

describe("prune-caches.sh", () => {
	it("keeps the newest cache of each job", async () => {
		const caches = await MainCaches.saved(
			"v0-rust-visual-Darwin-arm64-e9ca93ae-1dc668f5",
			"v0-rust-macos-Darwin-arm64-e9ca93ae-1dc668f5",
			"v0-rust-visual-Darwin-arm64-e9ca93ae-d4708442",
			"v0-rust-visual-Darwin-arm64-e9ca93ae-aa01bb02",
		);

		const run = caches.prune();

		expect(run.status).toBe(0);
		expect(await caches.keys()).toEqual([
			"v0-rust-macos-Darwin-arm64-e9ca93ae-1dc668f5",
			"v0-rust-visual-Darwin-arm64-e9ca93ae-aa01bb02",
		]);
	});

	it("drops a cache that an older compiler left", async () => {
		const caches = await MainCaches.saved(
			"v0-rust-visual-Darwin-arm64-748145a5-d4708442",
			"v0-rust-visual-Darwin-arm64-e9ca93ae-d4708442",
		);

		caches.prune();

		expect(await caches.keys()).toEqual([
			"v0-rust-visual-Darwin-arm64-e9ca93ae-d4708442",
		]);
	});

	it("keeps the caches of every target and every tool", async () => {
		const keys = [
			"apt-X64-ubuntu22-0c84f011a2e8609d",
			"apt-X64-ubuntu26-373fbaa529f8c0f0",
			"mise-v1-linux-x64-ubuntu26-2026.11.5-p693-09927164055f66cd",
			"mise-v1-macos-arm64-macos26-2026.11.5-p693-09927164055f66cd",
			"v0-rust-release-aarch64-apple-darwin-Darwin-arm64-748145a5-d4708442",
			"v0-rust-release-x86_64-apple-darwin-Darwin-arm64-748145a5-d4708442",
		];
		const caches = await MainCaches.saved(...keys);

		const run = caches.prune();

		expect(run.stdout).toBe("");
		expect(await caches.keys()).toEqual(keys);
	});

	it("changes nothing when main holds no cache", async () => {
		const caches = await MainCaches.saved();

		const run = caches.prune();

		expect(run.status).toBe(0);
	});
});
