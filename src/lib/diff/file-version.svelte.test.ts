import { beforeEach, describe, expect, it } from "vitest";
import {
	aVersionContent,
	FakeFileVersions,
} from "../../__tests__/helpers/fake-file-versions.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { aCommitDetail } from "../../__tests__/helpers/shown-commit-detail.js";
import type { DiffRequestOptions } from "../command-arguments.js";
import { pathKey } from "../files/file-status.js";
import { GitFileVersions, VersionRead } from "./file-version.svelte.js";

const RETRY = {
	commit: "c0ffee0000000000000000000000000000000000",
	path: pathKey("src/retry.ts"),
};
const BACKOFF = {
	commit: "decade0000000000000000000000000000000000",
	path: pathKey("src/backoff.ts"),
};
const FULL: DiffRequestOptions = {
	contextLines: 3,
	ignoreWhitespace: false,
	showFullFile: true,
};

describe("GitFileVersions", () => {
	let host: RepositoryReadHost;
	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
	});

	it("reads the commit and what it did to the file", async () => {
		const { detail, file } = aVersionContent(RETRY);
		host.seedResponse("get_commit_detail", detail);
		host.seedResponse("file_version", file);

		const content = await new GitFileVersions("/repo").contentOf(RETRY, FULL);

		expect(content).toEqual({ detail, file });
		expect(host.sent("get_commit_detail")).toEqual([
			{
				path: "/repo",
				oid: RETRY.commit,
			},
		]);
		expect(host.sent("file_version")).toEqual([
			{
				path: "/repo",
				oid: RETRY.commit,
				filePath: "src/retry.ts",
				options: FULL,
			},
		]);
	});

	it("asks for a file git holds as bytes by those bytes", async () => {
		host.seedResponse("get_commit_detail", aCommitDetail());
		host.seedResponse("file_version", null);
		const latin1 = [99, 97, 102, 233];

		await new GitFileVersions("/repo").contentOf(
			{ commit: RETRY.commit, path: pathKey("caf?", latin1) },
			FULL,
		);

		expect(host.sent("file_version")).toMatchObject([{ filePath: latin1 }]);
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

		expect(read.commitDetail?.oid).toBe(RETRY.commit);
		expect(read.path).toBe(RETRY.path);
		expect(read.mode).toBe("full");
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

		expect(read.path).toBe(BACKOFF.path);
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
		expect(read.path).toBe(RETRY.path);
	});
});
