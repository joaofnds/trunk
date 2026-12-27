import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { shownAtOnce } from "../../__tests__/helpers/review/shown-at-once.js";
import {
	inAList,
	lineComment,
	showInlineThread,
	showThread,
} from "../../__tests__/helpers/review/thread-card.js";
import { shownEntries } from "../../__tests__/helpers/review/thread-replies.js";
import { aReplyId } from "../../__tests__/helpers/review-ids.js";
import {
	aFollow,
	aReply,
	aStateChange,
} from "../../__tests__/helpers/thread-fixture.js";
import {
	fieldNamed,
	pressEscapeIn,
	writeIn,
} from "../../__tests__/helpers/write-in.js";
import { ThreadEditorSession } from "../../lib/review/review-editors.svelte.js";
import ThreadCard from "./ThreadCard.svelte";

const answeredByYou = lineComment
	.with({
		replies: [
			aReply({ id: aReplyId("r1"), text: "original", channel: "human" }),
		],
	})
	.build();
const answeredByTheAgent = lineComment
	.with({
		replies: [
			aReply({
				id: aReplyId("r1"),
				text: "fixed",
				text_html: aMarkup("fixed"),
				channel: "agent",
			}),
		],
	})
	.build();

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts("edit_reply", "delete_reply");
});

describe(ThreadCard, () => {
	it("draws each reply under its author", () => {
		const { container } = showThread(answeredByTheAgent);

		expect(shownEntries(container)).toEqual([
			expect.stringMatching(/Agent via trunk CLI .* fixed$/),
		]);
	});

	it("tells its state changes and the commits it followed among the replies", () => {
		const { container } = showThread(
			lineComment
				.with({
					history: [
						aStateChange({ state: "done", channel: "human", created_at: 100 }),
					],
					follows: [aFollow({ created_at: 200 })],
				})
				.build(),
		);

		expect(shownEntries(container)).toEqual([
			expect.stringMatching(/^You marked done · /),
			expect.stringMatching(/^Followed its commit from d6348df to 1c0540b · /),
		]);
	});

	it("marks only the replies the agent cannot read yet as pending", () => {
		const { container } = showThread(
			lineComment
				.with({
					batch_held: true,
					replies: [
						aReply({
							id: aReplyId("r1"),
							text_html: aMarkup("sent"),
							pending: false,
						}),
						aReply({
							id: aReplyId("r2"),
							text_html: aMarkup("held"),
							pending: true,
						}),
					],
				})
				.build(),
		);

		expect(shownEntries(container)).toEqual([
			expect.not.stringContaining("Pending"),
			expect.stringMatching(/Pending.*held$/),
		]);
	});

	describe("editing a reply", () => {
		it("starts from what it says", async () => {
			showThread(answeredByYou);

			await press("Edit reply");

			expect(fieldNamed("Edit reply")).toHaveValue("original");
		});

		it("saves the new text", async () => {
			showThread(answeredByYou);
			await press("Edit reply");
			await writeIn("Edit reply", "corrected");

			await press("Save");

			expect(host.sent("edit_reply")).toEqual([
				{ path: "/repo", id: "r1", text: "corrected" },
			]);
		});

		it("keeps the text when the save is refused", async () => {
			host.refuses("edit_reply", { code: "store", message: "locked" });
			showThread(answeredByYou);
			await press("Edit reply");
			await writeIn("Edit reply", "keep this edit");

			await press("Save");

			expect(fieldNamed("Edit reply")).toHaveValue("keep this edit");
		});

		it("keeps the text when the card comes back", async () => {
			const editor = new ThreadEditorSession(shownAtOnce);
			const first = showThread(answeredByYou, { editor });
			await press("Edit reply");
			await writeIn("Edit reply", "unfinished edit");
			first.unmount();

			showThread(answeredByYou, { editor });

			expect(fieldNamed("Edit reply")).toHaveValue("unfinished edit");
		});

		it("leaves the reply as it was on Escape", async () => {
			showThread(answeredByYou);
			await press("Edit reply");

			await pressEscapeIn("Edit reply");

			expect(
				screen.queryByRole("textbox", { name: "Edit reply" }),
			).not.toBeInTheDocument();
			expect(host.commands).not.toContain("edit_reply");
		});

		it("offers it no batch", async () => {
			showThread(answeredByYou);

			await press("Edit reply");

			expect(
				screen.queryByRole("button", { name: "Start a Batch" }),
			).not.toBeInTheDocument();
		});

		it("is not offered for the agent's words", () => {
			showThread(answeredByTheAgent);

			expect(
				screen.queryByRole("button", { name: "Edit reply" }),
			).not.toBeInTheDocument();
		});
	});

	describe("the focus of an editor in a list that drops cards out of view", () => {
		it.each(["Edit comment", "Edit reply"])(
			"goes to %s once asked for",
			async (name) => {
				showInlineThread(answeredByYou, inAList());

				await press(name);

				expect(fieldNamed(name)).toHaveFocus();
			},
		);

		it.each(["Edit comment", "Edit reply"])(
			"is left where it is when %s comes back into view",
			async (name) => {
				const props = inAList();
				const first = showInlineThread(answeredByYou, props);
				await press(name);
				first.unmount();

				showInlineThread(answeredByYou, props);

				expect(fieldNamed(name)).not.toHaveFocus();
			},
		);
	});

	describe("deleting a reply", () => {
		it("deletes one of the agent's once confirmed", async () => {
			host.dialog.confirms();
			showThread(answeredByTheAgent);

			await press("Delete reply");

			expect(host.dialog.questions).toHaveLength(1);
			expect(host.sent("delete_reply")).toEqual([{ path: "/repo", id: "r1" }]);
		});

		it("keeps it once cancelled", async () => {
			host.dialog.dismisses();
			showThread(answeredByTheAgent);

			await press("Delete reply");

			expect(host.dialog.questions).toHaveLength(1);
			expect(host.commands).not.toContain("delete_reply");
		});
	});
});
