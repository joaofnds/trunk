import { describe, expect, it } from "vitest";
import {
	commitView,
	currentFileView,
} from "../../__tests__/helpers/review/view-descriptors.js";
import { aThreadId } from "../../__tests__/helpers/review-ids.js";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import { pathKey } from "../files/file-status.js";
import {
	commentsForView,
	indexFileThreads,
	resolveViewOid,
	type ViewDescriptor,
} from "./comment-matching.js";
import { NO_SNAPSHOTS } from "./review-store-read.js";

describe(resolveViewOid, () => {
	it("resolves a commit view to its commitOid", () => {
		const view: ViewDescriptor = {
			kind: "commit",
			commitOid: "deadbeef",
			snapshots: NO_SNAPSHOTS,
		};

		expect(resolveViewOid(view)).toBe("deadbeef");
	});

	it("resolves an unstaged view to the working_tree_snapshot", () => {
		const view: ViewDescriptor = {
			kind: "unstaged",
			commitOid: null,
			snapshots: { working_tree_snapshot: "wt-oid", index_snapshot: "idx-oid" },
		};

		expect(resolveViewOid(view)).toBe("wt-oid");
	});

	it("resolves a staged view to the index_snapshot", () => {
		const view: ViewDescriptor = {
			kind: "staged",
			commitOid: null,
			snapshots: { working_tree_snapshot: "wt-oid", index_snapshot: "idx-oid" },
		};

		expect(resolveViewOid(view)).toBe("idx-oid");
	});

	it("resolves a conflicted view to null", () => {
		const view: ViewDescriptor = {
			kind: "conflicted",
			commitOid: "deadbeef",
			snapshots: { working_tree_snapshot: "wt-oid", index_snapshot: "idx-oid" },
		};

		expect(resolveViewOid(view)).toBeNull();
	});

	it("resolves an unstaged view to null when the snapshot is absent", () => {
		const view: ViewDescriptor = {
			kind: "unstaged",
			commitOid: null,
			snapshots: NO_SNAPSHOTS,
		};

		expect(resolveViewOid(view)).toBeNull();
	});
});

describe(commentsForView, () => {
	const FILE = "src/main.ts";

	it("returns a comment whose anchor OID and file_path match the commit view", () => {
		const comment = new ThreadBuilder({ id: aThreadId("c1") })
			.onLines({ commit_oid: "deadbeef", file_path: FILE, start_line: 10 })
			.build();

		expect(
			commentsForView([comment], commitView("deadbeef"), pathKey(FILE)),
		).toEqual([comment]);
	});

	it("excludes a comment anchored to a different commit OID", () => {
		const comment = new ThreadBuilder({ id: aThreadId("c1") })
			.onLines({ commit_oid: "other-oid", file_path: FILE, start_line: 10 })
			.build();

		expect(
			commentsForView([comment], commitView("deadbeef"), pathKey(FILE)),
		).toEqual([]);
	});

	it("excludes the comments of a file whose name only reads the same", () => {
		const comment = new ThreadBuilder({ id: aThreadId("c1") })
			.onLines({ commit_oid: "deadbeef", file_path: FILE, start_line: 10 })
			.build();

		expect(
			commentsForView([comment], commitView("deadbeef"), pathKey(FILE, [255])),
		).toEqual([]);
	});

	it("matches an unstaged comment against the working_tree_snapshot", () => {
		const view: ViewDescriptor = {
			kind: "unstaged",
			commitOid: null,
			snapshots: { working_tree_snapshot: "wt-oid", index_snapshot: "idx-oid" },
		};
		const comment = new ThreadBuilder({ id: aThreadId("c1") })
			.onLines({ commit_oid: "wt-oid", file_path: FILE, start_line: 3 })
			.build();

		expect(commentsForView([comment], view, pathKey(FILE))).toEqual([comment]);
	});

	it("does not match an index-anchored comment in the unstaged view", () => {
		const view: ViewDescriptor = {
			kind: "unstaged",
			commitOid: null,
			snapshots: { working_tree_snapshot: "wt-oid", index_snapshot: "idx-oid" },
		};
		const comment = new ThreadBuilder({ id: aThreadId("c1") })
			.onLines({ commit_oid: "idx-oid", file_path: FILE, start_line: 3 })
			.build();

		expect(commentsForView([comment], view, pathKey(FILE))).toEqual([]);
	});

	it("matches a staged comment against the index_snapshot", () => {
		const view: ViewDescriptor = {
			kind: "staged",
			commitOid: null,
			snapshots: { working_tree_snapshot: "wt-oid", index_snapshot: "idx-oid" },
		};
		const comment = new ThreadBuilder({ id: aThreadId("c1") })
			.onLines({ commit_oid: "idx-oid", file_path: FILE, start_line: 5 })
			.build();

		expect(commentsForView([comment], view, pathKey(FILE))).toEqual([comment]);
	});

	it("returns [] for a conflicted view even with an OID-bearing anchor", () => {
		const view: ViewDescriptor = {
			kind: "conflicted",
			commitOid: "deadbeef",
			snapshots: NO_SNAPSHOTS,
		};
		const comment = new ThreadBuilder({ id: aThreadId("c1") })
			.onLines({ commit_oid: "deadbeef", file_path: FILE, start_line: 5 })
			.build();

		expect(commentsForView([comment], view, pathKey(FILE))).toEqual([]);
	});

	it("returns [] when the resolved OID is null", () => {
		const view: ViewDescriptor = {
			kind: "unstaged",
			commitOid: null,
			snapshots: NO_SNAPSHOTS,
		};
		const comment = new ThreadBuilder({ id: aThreadId("c1") })
			.onLines({ commit_oid: "wt-oid", file_path: FILE, start_line: 3 })
			.build();

		expect(commentsForView([comment], view, pathKey(FILE))).toEqual([]);
	});

	it("excludes a comment anchored to a different file path", () => {
		const comment = new ThreadBuilder({ id: aThreadId("c1") })
			.onLines({
				commit_oid: "deadbeef",
				file_path: "src/other.ts",
				start_line: 10,
			})
			.build();

		expect(
			commentsForView([comment], commitView("deadbeef"), pathKey(FILE)),
		).toEqual([]);
	});

	it("excludes commit-level notes (anchor null)", () => {
		const note = new ThreadBuilder({ id: aThreadId("n1") }).build();

		expect(
			commentsForView([note], commitView("deadbeef"), pathKey(FILE)),
		).toEqual([]);
	});

	it("keeps only the matching comments out of a mixed list", () => {
		const match = new ThreadBuilder({ id: aThreadId("match") })
			.onLines({ commit_oid: "deadbeef", file_path: FILE, start_line: 10 })
			.build();
		const wrongOid = new ThreadBuilder({ id: aThreadId("wrongOid") })
			.onLines({ commit_oid: "other", file_path: FILE, start_line: 10 })
			.build();
		const wrongFile = new ThreadBuilder({ id: aThreadId("wrongFile") })
			.onLines({
				commit_oid: "deadbeef",
				file_path: "src/other.ts",
				start_line: 10,
			})
			.build();
		const note = new ThreadBuilder({ id: aThreadId("note") }).build();

		expect(
			commentsForView(
				[match, wrongOid, wrongFile, note],
				commitView("deadbeef"),
				pathKey(FILE),
			),
		).toEqual([match]);
	});

	describe("when the view is the file's own content", () => {
		it("returns a thread pinned to the file being viewed", () => {
			const comment = new ThreadBuilder({ id: aThreadId("p1") })
				.pinnedTo({ file_path: FILE, start_line: 3 })
				.build();

			expect(
				commentsForView([comment], currentFileView(), pathKey(FILE)),
			).toEqual([comment]);
		});

		it("excludes a thread pinned to another file", () => {
			const comment = new ThreadBuilder({ id: aThreadId("p1") })
				.pinnedTo({ file_path: "src/other.ts", start_line: 3 })
				.build();

			expect(
				commentsForView([comment], currentFileView(), pathKey(FILE)),
			).toEqual([]);
		});

		it("excludes a thread whose pinned block the file no longer holds", () => {
			const comment = new ThreadBuilder({ id: aThreadId("p1") })
				.pinnedTo({ file_path: FILE, start_line: 3 })
				.with({ resolved_start_line: null })
				.build();

			expect(
				commentsForView([comment], currentFileView(), pathKey(FILE)),
			).toEqual([]);
		});

		it("excludes an anchored thread on the same file", () => {
			const comment = new ThreadBuilder({ id: aThreadId("c1") })
				.onLines({ commit_oid: "deadbeef", file_path: FILE, start_line: 10 })
				.build();

			expect(
				commentsForView([comment], currentFileView(), pathKey(FILE)),
			).toEqual([]);
		});
	});

	it("keeps a pinned thread out of a commit diff of the same file", () => {
		const comment = new ThreadBuilder({ id: aThreadId("p1") })
			.pinnedTo({ file_path: FILE, start_line: 3 })
			.build();

		expect(
			commentsForView([comment], commitView("deadbeef"), pathKey(FILE)),
		).toEqual([]);
	});
});

describe(indexFileThreads, () => {
	const location = { commit_oid: "oid", file_path: "src/main.ts" };

	it("marks the start of a range and hangs its comment only on the last line", () => {
		const block = new ThreadBuilder({ id: aThreadId("range") })
			.onLines({ ...location, start_line: 10, end_line: 13 })
			.build();

		const { starts, ends } = indexFileThreads([block], []);

		expect(starts.on("New", 10)).toEqual([block]);
		expect(starts.on("New", 13)).toEqual([]);
		expect(starts.on("Old", 10)).toEqual([]);
		expect(ends.on("New", 10)).toEqual([]);
		expect(ends.on("New", 12)).toEqual([]);
		expect(ends.on("New", 13)).toEqual([block]);
		expect(ends.on("Old", 13)).toEqual([]);
	});

	it("keeps the two sides separate and shows the new side first on a shared row", () => {
		const old = new ThreadBuilder({ id: aThreadId("old") })
			.onLines({ ...location, start_line: 42, side: "Old" })
			.build();
		const added = new ThreadBuilder({ id: aThreadId("new") })
			.onLines({ ...location, start_line: 42 })
			.build();

		const { starts, ends } = indexFileThreads([old, added], []);

		expect(starts.on("Old", 42)).toEqual([old]);
		expect(ends.on("Old", 42)).toEqual([old]);
		expect(ends.on("New", 42)).toEqual([added]);
		expect(ends.across({ oldLine: 42, newLine: 42 })).toEqual([added, old]);
	});

	it("finds no thread on a side with no line", () => {
		const note = new ThreadBuilder({ id: aThreadId("new") })
			.onLines({ ...location, start_line: 42 })
			.build();

		const { starts, ends } = indexFileThreads([note], []);

		expect(starts.on("New", null)).toEqual([]);
		expect(ends.on("New", null)).toEqual([]);
	});

	it("places a pin once at its resolved range in the current file", () => {
		const pin = new ThreadBuilder({ id: aThreadId("pin") })
			.pinnedTo({ file_path: location.file_path, start_line: 10, end_line: 12 })
			.with({ resolved_start_line: 20 })
			.build();

		const { starts, ends } = indexFileThreads([pin], []);

		expect(starts.on("New", 20)).toEqual([pin]);
		expect(ends.on("New", 22)).toEqual([pin]);
		expect(ends.on("New", 20)).toEqual([]);
		expect(ends.on("New", 12)).toEqual([]);
		expect(ends.on("Old", 22)).toEqual([]);
	});

	it("leaves an unresolved pin out of both the lines and the gaps", () => {
		const lost = new ThreadBuilder({ id: aThreadId("lost") })
			.pinnedTo({ file_path: location.file_path, start_line: 10, end_line: 12 })
			.with({ resolved_start_line: null })
			.build();

		const { ends, gaps } = indexFileThreads([lost], []);

		expect(ends.on("New", 12)).toEqual([]);
		expect(gaps.size).toBe(0);
	});
});
