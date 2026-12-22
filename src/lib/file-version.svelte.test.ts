import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { BackendCall } from "../__tests__/helpers/backend-call.js";
import {
	aVersionContent,
	FakeFileVersions,
} from "../__tests__/helpers/fake-file-versions.js";
import type { DiffRequestOptions } from "./command-arguments.js";
import { pathKey } from "./file-status.js";
import { GitFileVersions, VersionRead } from "./file-version.svelte.js";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const RETRY = {
	commit: "c0ffee0000000000000000000000000000000000",
	path: "src/retry.ts",
};
const BACKOFF = {
	commit: "decade0000000000000000000000000000000000",
	path: "src/backoff.ts",
};
const FULL: DiffRequestOptions = {
	contextLines: 3,
	ignoreWhitespace: false,
	showFullFile: true,
};

describe("GitFileVersions", () => {
	beforeEach(() => {
		vi.mocked<BackendCall>(invoke).mockReset();
	});

	it("reads the commit and what it did to the file", async () => {
		const { detail, files } = aVersionContent(RETRY);
		vi.mocked<BackendCall>(invoke).mockImplementation(async (command) =>
			command === "get_commit_detail" ? detail : files,
		);

		const content = await new GitFileVersions("/repo").contentOf(RETRY, FULL);

		expect(content).toEqual({ detail, files });
		expect(invoke).toHaveBeenCalledWith("get_commit_detail", {
			path: "/repo",
			oid: RETRY.commit,
		});
		expect(invoke).toHaveBeenCalledWith("file_version", {
			path: "/repo",
			oid: RETRY.commit,
			filePath: "src/retry.ts",
			options: FULL,
		});
	});

	it("asks for a file git holds as bytes by those bytes", async () => {
		vi.mocked<BackendCall>(invoke).mockResolvedValue([]);
		const latin1 = [99, 97, 102, 233];

		await new GitFileVersions("/repo").contentOf(
			{ commit: RETRY.commit, path: pathKey("caf?", latin1) },
			FULL,
		);

		expect(invoke).toHaveBeenCalledWith(
			"file_version",
			expect.objectContaining({ filePath: latin1 }),
		);
	});
});

describe("VersionRead", () => {
	const versions = new FakeFileVersions();

	beforeEach(() => {
		versions.reset();
		versions.seed(RETRY);
		versions.seed(BACKOFF);
	});

	it("holds the version it read, with the options it read it with", async () => {
		const read = new VersionRead({ versions });

		await read.read(RETRY, FULL);

		expect(read.content?.detail.oid).toBe(RETRY.commit);
		expect(read.shown).toEqual(RETRY);
		expect(versions.asked).toEqual([{ file: RETRY, options: FULL }]);
	});

	it("is loading while it reads", () => {
		versions.hold();
		const read = new VersionRead({ versions });

		void read.read(RETRY, FULL);

		expect(read.loading).toBe(true);
	});

	it("drops a version the reader moved on from", async () => {
		versions.hold();
		const read = new VersionRead({ versions });
		const first = read.read(RETRY, FULL);
		const second = read.read(BACKOFF, FULL);

		versions.releaseLatestFirst();
		await Promise.all([first, second]);

		expect(read.shown).toEqual(BACKOFF);
		expect(read.loading).toBe(false);
	});

	it("says why a version could not be read, and reads it again on retry", async () => {
		versions.failOn(RETRY, "bad object c0ffee0");
		const read = new VersionRead({ versions });
		await read.read(RETRY, FULL);

		expect(read.error).toBe("bad object c0ffee0");

		versions.reset();
		versions.seed(RETRY);
		await read.retry();

		expect(read.error).toBeNull();
		expect(read.shown).toEqual(RETRY);
	});
});
