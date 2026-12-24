import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import type { Thread } from "../../lib/command-replies.js";
import { aMarkup } from "./markup.js";
import { RepositoryReadHost } from "./repository-read-host.js";
import { aReplyId, aThreadId } from "./review-ids.js";
import { aThread } from "./thread-fixture.js";

const commented = aThread({
	id: aThreadId("t1"),
	anchor: {
		commit_oid: "abc123",
		file_path: "src/main.ts",
		source: "FullFile",
		side: "New",
		start_line: 11,
		end_line: 11,
	},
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
});

/** What a thread drawn between a diff's lines does, in whichever layout draws
 *  it. `renderWith` draws the thread in the repository `/repo`. */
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

		it("deletes a reply without asking first", async () => {
			await fireEvent.click(
				screen.getByRole("button", { name: "Delete reply" }),
			);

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
