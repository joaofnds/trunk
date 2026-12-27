import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import type { Thread } from "../../../lib/command-replies.js";
import { aMarkup } from "../markup.js";
import { RepositoryReadHost } from "../repository-read-host.js";
import { aReplyId, aThreadId } from "../review-ids.js";
import { ThreadBuilder } from "../thread-builder.js";

const commented = new ThreadBuilder({
	id: aThreadId("t1"),
	replies: [
		{
			id: aReplyId("r1"),
			text: "original",
			text_html: aMarkup(""),
			channel: "human",
			created_at: 1_000,
			pending: false,
			seen: true,
		},
	],
})
	.onLines({
		commit_oid: "abc123",
		file_path: "src/main.ts",
		source: "FullFile",
		start_line: 11,
	})
	.build();

export function describeInlineThread(renderWith: (thread: Thread) => unknown) {
	describe("a thread between the lines", () => {
		let host: RepositoryReadHost;

		beforeEach(() => {
			host = RepositoryReadHost.untilTestEnds();
			host.accepts("add_reply", "delete_reply");
			renderWith(commented);
		});

		it("takes a reply for the repository on screen", async () => {
			const reply = screen.getByLabelText("Reply");

			await fireEvent.input(reply, { target: { value: "reply text" } });
			await fireEvent.keyDown(reply, { key: "Enter", metaKey: true });

			expect(host.sent("add_reply")).toEqual([
				{
					path: "/repo",
					threadId: "t1",
					text: "reply text",
					delivery: "send",
				},
			]);
		});

		it("asks before it deletes a reply", async () => {
			host.dialog.confirms();

			await fireEvent.click(
				screen.getByRole("button", { name: "Delete reply" }),
			);

			await waitFor(() => expect(host.commands).toContain("delete_reply"));
			expect(host.dialog.questions).toHaveLength(1);
			expect(host.sent("delete_reply")).toEqual([{ path: "/repo", id: "r1" }]);
		});

		it("folds in place", async () => {
			await fireEvent.click(
				screen.getByRole("button", { name: "Collapse thread" }),
			);

			expect(
				screen.getByRole("button", { name: "Expand thread" }),
			).toHaveAttribute("aria-expanded", "false");
		});
	});
}
