import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { showAuthor } from "../../__tests__/helpers/commit/shown-author.js";
import { dateTimeLabel, exactLabel } from "../../lib/relative-time.js";
import CommitAuthor from "./CommitAuthor.svelte";

const PARENT = "a1b2c3d4e5f6a7b8c9d0a1b2c3d4e5f6a7b8c9d0";
const MERGED = "e4f5a6b7c8d9e0f1a2b3c4d5e6f7a8b9c0d1e2f3";
const CHILD = "c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6";

describe(CommitAuthor, () => {
	it("shows when the commit was authored, to the minute", () => {
		showAuthor({ parentOids: [], childOids: [] });

		expect(screen.getByText(dateTimeLabel(1_700_000_000))).toBeInTheDocument();
	});

	it("names the exact moment, seconds and zone, behind the date", () => {
		showAuthor({ parentOids: [], childOids: [] });

		expect(screen.getByText(dateTimeLabel(1_700_000_000))).toHaveAttribute(
			"aria-label",
			exactLabel(1_700_000_000),
		);
	});

	it("jumps to the parent whose chip is clicked", async () => {
		const visited = showAuthor({ parentOids: [PARENT], childOids: [] });

		await fireEvent.click(screen.getByRole("button", { name: /a1b2c3d/ }));

		expect(visited).toEqual([PARENT]);
	});

	it("jumps to the child whose chip is clicked", async () => {
		const visited = showAuthor({ parentOids: [], childOids: [CHILD] });

		await fireEvent.click(screen.getByRole("button", { name: /c7d8e9f/ }));

		expect(visited).toEqual([CHILD]);
	});

	it("draws a chip per parent of a merge", () => {
		showAuthor({ parentOids: [PARENT, MERGED], childOids: [] });

		expect(screen.getAllByRole("button")).toHaveLength(2);
	});

	it("draws no lineage row for a commit with no parent and no child", () => {
		showAuthor({ parentOids: [], childOids: [] });

		expect(screen.queryByRole("button")).toBeNull();
	});
});
