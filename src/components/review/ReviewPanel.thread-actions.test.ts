import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { editMessage } from "../../__tests__/helpers/review/edit-message.js";
import { aReplyId } from "../../__tests__/helpers/review-ids.js";
import {
	lineThread,
	ReviewPanelHost,
	SETTLED,
} from "../../__tests__/helpers/review-panel-host.js";
import { aReply } from "../../__tests__/helpers/thread-fixture.js";
import ReviewPanel from "./ReviewPanel.svelte";

let host: ReviewPanelHost;

beforeEach(() => {
	host = ReviewPanelHost.untilTestEnds();
	host.holds({
		threads: [
			{
				...lineThread("c1", "original"),
				replies: [aReply({ id: aReplyId("r1"), text: "original reply" })],
			},
		],
	});
});

describe(ReviewPanel, () => {
	describe("editing a comment", () => {
		it("starts from what the comment says", async () => {
			await host.open();

			await fireEvent.click(
				screen.getByRole("button", { name: "Edit comment" }),
			);

			expect(screen.getByRole("textbox", { name: "Edit comment" })).toHaveValue(
				"original",
			);
		});

		it("saves the new text", async () => {
			await host.open();
			await editMessage("Edit comment", "edited text");

			await fireEvent.click(screen.getByText("Save"));
			await repliesShown();

			expect(host.sent("edit_thread")).toEqual([
				{ path: "/repo", id: "c1", text: "edited text" },
			]);
		});

		it("saves nothing while the text is only spaces", async () => {
			await host.open();

			await editMessage("Edit comment", "  ");

			expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
		});

		it("saves nothing on Cancel", async () => {
			await host.open();
			await editMessage("Edit comment", "edited text");

			await fireEvent.click(screen.getByText("Cancel"));
			await repliesShown();

			expect(host.commands).not.toContain("edit_thread");
			expect(screen.getByText("original")).toBeInTheDocument();
		});

		it("keeps the text while the filter hides the thread and the panel is closed", async () => {
			const props = host.propsWith();
			const first = await host.open(props);
			await editMessage("Edit comment", "unfinished edit");
			await first.rerender({ threadFilter: SETTLED });
			expect(screen.queryByDisplayValue("unfinished edit")).not.toBeVisible();
			first.unmount();

			await host.open(props);

			expect(screen.getByDisplayValue("unfinished edit")).toBeVisible();
		});
	});

	describe("replying to a thread", () => {
		it("sends the reply", async () => {
			await host.open();
			const field = screen.getByLabelText("Reply");
			await fireEvent.input(field, { target: { value: "reply text" } });

			await fireEvent.keyDown(field, { key: "Enter", metaKey: true });
			await repliesShown();

			expect(host.sent("add_reply")).toEqual([
				{ path: "/repo", threadId: "c1", text: "reply text", delivery: "send" },
			]);
		});

		it("saves an edit to a reply", async () => {
			await host.open();
			await editMessage("Edit reply", "corrected");

			await fireEvent.click(screen.getByText("Save"));
			await repliesShown();

			expect(host.sent("edit_reply")).toEqual([
				{ path: "/repo", id: "r1", text: "corrected" },
			]);
		});

		it("keeps an edit to a reply while the panel is closed", async () => {
			const props = host.propsWith();
			const first = await host.open(props);
			await editMessage("Edit reply", "unfinished edit");
			first.unmount();

			await host.open(props);

			expect(screen.getByRole("textbox", { name: "Edit reply" })).toHaveValue(
				"unfinished edit",
			);
		});

		it("deletes a reply once the user confirms", async () => {
			host.dialog.confirms();
			await host.open();

			await fireEvent.click(
				screen.getByRole("button", { name: "Delete reply" }),
			);
			await waitFor(() => expect(host.commands).toContain("delete_reply"));

			expect(host.sent("delete_reply")).toEqual([{ path: "/repo", id: "r1" }]);
		});
	});

	describe("settling a thread", () => {
		it("marks it done", async () => {
			await host.open();

			await fireEvent.click(screen.getByText("Mark done"));
			await repliesShown();

			expect(host.sent("set_thread_state")).toEqual([
				{ path: "/repo", id: "c1", next: "done" },
			]);
		});
	});

	describe("deleting a thread", () => {
		beforeEach(async () => {
			await host.open();
			await fireEvent.click(
				screen.getByRole("button", { name: "Delete comment" }),
			);
		});

		it("deletes it once the user confirms", async () => {
			await fireEvent.click(screen.getByRole("button", { name: "Delete" }));
			await repliesShown();

			expect(host.sent("delete_thread")).toEqual([{ path: "/repo", id: "c1" }]);
		});

		it("keeps it when the user cancels", async () => {
			await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
			await repliesShown();

			expect(host.commands).not.toContain("delete_thread");
		});
	});
});
