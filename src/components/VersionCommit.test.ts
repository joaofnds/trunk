import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { CommitDetail } from "../lib/types.js";
import VersionCommit from "./VersionCommit.svelte";

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
	writeText: vi.fn().mockResolvedValue(undefined),
}));

const OID = "98ce7ab000000000000000000000000000000000";
const DETAIL: CommitDetail = {
	oid: OID,
	short_oid: "98ce7ab",
	summary: "Give busy servers more time",
	body: "Raise the attempt ceiling to four.\n\nA busy server needs room to recover.",
	message:
		"Give busy servers more time\n\nRaise the attempt ceiling to four.\n\nA busy server needs room to recover.",
	author_name: "Ana Lima",
	author_email: "ana@example.com",
	author_timestamp: 1_765_000_000,
	committer_name: "Ana Lima",
	committer_email: "ana@example.com",
	committer_timestamp: 1_765_000_000,
	parent_oids: [],
	is_stash: false,
};

describe("VersionCommit", () => {
	beforeEach(() => vi.mocked(writeText).mockClear());

	function shown(detail = DETAIL) {
		const onshowcommit = vi.fn();
		render(VersionCommit, { detail, onshowcommit });
		return { onshowcommit };
	}

	it("names who wrote the commit and when", () => {
		shown();

		expect(screen.getByText("Ana Lima")).toBeInTheDocument();
	});

	it("shows the commit in the graph from its subject", async () => {
		const { onshowcommit } = shown();

		await fireEvent.click(
			screen.getByRole("button", { name: "Give busy servers more time" }),
		);

		expect(onshowcommit).toHaveBeenCalledOnce();
	});

	it("says where its subject leads", () => {
		shown();

		expect(
			screen.getByRole("button", { name: "Give busy servers more time" }),
		).toHaveAccessibleDescription("Show in graph");
	});

	it("copies the commit's full SHA", async () => {
		shown();

		await fireEvent.click(
			screen.getByRole("button", { name: "Copy SHA 98ce7ab" }),
		);

		expect(vi.mocked(writeText)).toHaveBeenCalledWith(OID);
	});

	it("previews the message's first line", () => {
		shown();

		expect(
			screen.getByText("Raise the attempt ceiling to four."),
		).toBeInTheDocument();
	});

	it("opens the whole message on request", async () => {
		shown();

		await fireEvent.click(screen.getByRole("button", { name: "Full message" }));

		expect(
			screen.getByRole("dialog", { name: "Commit message" }),
		).toHaveTextContent("A busy server needs room to recover.");
	});

	it.each([
		["subject", /^Give busy servers more time$/],
		["body", /^A busy server needs room to recover\.$/m],
	])("sets the whole message's %s in the text font", async (_part, text) => {
		shown();

		await fireEvent.click(screen.getByRole("button", { name: "Full message" }));

		expect(
			within(screen.getByRole("dialog")).getByText(text, {
				normalizer: (raw) => raw,
			}),
		).toHaveClass("font-prose");
	});

	it("folds the message down to its subject", async () => {
		shown();

		await fireEvent.click(
			screen.getByRole("button", { name: "Collapse commit message" }),
		);

		expect(screen.queryByText("Raise the attempt ceiling to four.")).toBeNull();
		expect(
			screen.getByRole("button", { name: "Expand commit message" }),
		).toHaveAttribute("aria-expanded", "false");
	});

	it("offers no full message for a commit that has only a subject", () => {
		shown({ ...DETAIL, body: null, message: DETAIL.summary });

		expect(screen.queryByRole("button", { name: "Full message" })).toBeNull();
	});

	describe("where no graph can show the commit", () => {
		it("names its subject without leading to the graph", () => {
			render(VersionCommit, { detail: DETAIL });

			expect(screen.getByRole("heading", { level: 2 })).toHaveAccessibleName(
				"Give busy servers more time",
			);
			expect(
				screen.queryByRole("button", { name: "Give busy servers more time" }),
			).toBeNull();
			expect(
				screen.queryByRole("button", { name: "Show in graph" }),
			).toBeNull();
		});
	});
});
