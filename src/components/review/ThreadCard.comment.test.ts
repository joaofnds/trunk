import { screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { recordReveals } from "../../__tests__/helpers/reveal-recorder.js";
import { pressEscape } from "../../__tests__/helpers/review/delete-question.js";
import {
	commentBody,
	lineComment,
	showInlineThread,
	showThread,
} from "../../__tests__/helpers/review/thread-card.js";
import {
	EXCERPT_NUMBER,
	THREAD_MESSAGE,
} from "../../__tests__/helpers/thread-parts.js";
import {
	fieldNamed,
	pressEscapeIn,
	sendWithKeys,
	writeIn,
} from "../../__tests__/helpers/write-in.js";
import { REVIEWER } from "../../lib/review/reviewer.svelte.js";
import ThreadCard from "./ThreadCard.svelte";

const DELETE_WARNING =
	"Delete this thread and its replies? This cannot be undone.";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts("edit_thread", "delete_thread");
});

describe(ThreadCard, () => {
	describe("the comment it starts with", () => {
		it("draws the markup the backend made of it", () => {
			const { container } = showThread(
				lineComment
					.with({
						text: "**bold** body",
						text_html: aMarkup("<p><strong>bold</strong> body</p>"),
					})
					.build(),
			);

			expect(commentBody(container)?.innerHTML).toContain(
				"<p><strong>bold</strong> body</p>",
			);
		});

		it("says where a link in it leads", () => {
			const text = '<p>the <a href="docs/install.md">guide</a></p>';

			showThread(lineComment.with({ text_html: aMarkup(text) }).build());

			expect(tooltipOver(screen.getByRole("link"))).toBe("docs/install.md");
		});

		it("lets the reader select its text, but no line number", () => {
			const { container } = showThread(lineComment.build());

			expect(commentBody(container)).toHaveAttribute("data-prose");
			expect(container.querySelector(EXCERPT_NUMBER)).toHaveClass(
				"select-none",
			);
		});

		it("says how long ago it was written", () => {
			const clock = new FakeScheduler(Date.UTC(2026, 9, 6, 12));

			showThread(
				lineComment
					.with({ created_at: Date.UTC(2026, 9, 4, 11) / 1000 })
					.build(),
				{},
				clockContext(clock),
			);

			expect(screen.getByText("2d")).toBeInTheDocument();
		});

		it("marks one the agent cannot read yet as pending", () => {
			showThread(lineComment.with({ pending: true, batch_held: true }).build());

			expect(screen.getByText("Pending")).toBeInTheDocument();
		});

		it("marks one that was sent as nothing", () => {
			showThread(lineComment.with({ pending: false }).build());

			expect(screen.queryByText("Pending")).not.toBeInTheDocument();
		});

		it("dims in a dismissed thread", async () => {
			const { container } = showThread(
				lineComment.with({ state: "dismissed" }).build(),
			);

			await press("Expand thread");

			expect(commentBody(container)).toHaveClass("message-text-dimmed");
		});

		it("stays strong in a done thread", async () => {
			const { container } = showThread(
				lineComment.with({ state: "done" }).build(),
			);

			await press("Expand thread");

			expect(commentBody(container)).not.toHaveClass("message-text-dimmed");
		});

		it.each(["Edit comment", "Delete comment"])(
			"holds %s on its author's line",
			(name) => {
				showThread(lineComment.build());

				expect(
					screen.getByRole("button", { name }).closest(THREAD_MESSAGE),
				).toHaveTextContent("needs a null check here");
			},
		);

		it("keeps its delete quiet until it is pointed at", () => {
			showThread(lineComment.build());

			const remove = screen.getByRole("button", { name: "Delete comment" });
			expect(remove).toHaveClass("text-text-subtle", "hover:text-danger");
			expect(remove).not.toHaveClass("text-danger");
		});
	});

	describe("who wrote it", () => {
		it("is you, drawn as yourself, from the window", () => {
			showThread(lineComment.with({ channel: "human" }).build());

			expect(screen.getByText("You")).toBeInTheDocument();
			expect(getByTooltip(document.body, "You")).toBeInTheDocument();
		});

		it("is the agent, drawn as a prompt, from the command line", () => {
			showThread(lineComment.with({ channel: "agent" }).build());

			expect(screen.getByText("Agent")).toBeInTheDocument();
			expect(
				getByTooltip(document.body, "Agent (via trunk CLI)"),
			).toHaveTextContent(">_");
		});

		it("draws your initials once the repository names you", () => {
			showThread(
				lineComment.build(),
				{},
				clockContext().set(REVIEWER, { initials: "JF" }),
			);

			expect(getByTooltip(document.body, "You")).toHaveTextContent("JF");
		});
	});

	describe("editing it", () => {
		it("saves from the keyboard", async () => {
			showThread(lineComment.build());
			await press("Edit comment");
			await writeIn("Edit comment", "a sharper note");

			await sendWithKeys("Edit comment");

			expect(host.sent("edit_thread")).toEqual([
				{ path: "/repo", id: "c1", text: "a sharper note" },
			]);
		});

		it("closes once the save lands", async () => {
			showThread(lineComment.build());
			await press("Edit comment");
			await writeIn("Edit comment", "a sharper note");

			await press("Save");

			expect(
				screen.queryByRole("textbox", { name: "Edit comment" }),
			).not.toBeInTheDocument();
		});

		it("keeps the text when the save is refused", async () => {
			host.refuses("edit_thread", { code: "store", message: "locked" });
			showThread(lineComment.build());
			await press("Edit comment");
			await writeIn("Edit comment", "keep this edit");

			await press("Save");

			expect(fieldNamed("Edit comment")).toHaveValue("keep this edit");
		});

		it("saves once while the first save is under way", async () => {
			host.holdNextReply("edit_thread");
			showThread(lineComment.build());
			await press("Edit comment");
			await writeIn("Edit comment", "a sharper note");
			await press("Save");

			await sendWithKeys("Edit comment");

			expect(host.sent("edit_thread")).toHaveLength(1);
		});

		it("leaves the comment as it was on Escape", async () => {
			showThread(lineComment.build());
			await press("Edit comment");

			await pressEscapeIn("Edit comment");

			expect(
				screen.queryByRole("textbox", { name: "Edit comment" }),
			).not.toBeInTheDocument();
			expect(host.commands).not.toContain("edit_thread");
		});

		it("offers it no batch", async () => {
			showThread(lineComment.build());

			await press("Edit comment");

			expect(
				screen.queryByRole("button", { name: "Start a Batch" }),
			).not.toBeInTheDocument();
		});
	});

	describe("deleting it", () => {
		it("asks in the card first", async () => {
			showThread(lineComment.build());

			await press("Delete comment");

			expect(screen.getByText(DELETE_WARNING)).toBeInTheDocument();
			expect(host.commands).not.toContain("delete_thread");
		});

		it("deletes the thread once confirmed", async () => {
			showThread(lineComment.build());
			await press("Delete comment");

			await press("Delete");

			expect(host.sent("delete_thread")).toEqual([{ path: "/repo", id: "c1" }]);
		});

		it("keeps the thread once cancelled", async () => {
			showThread(lineComment.build());
			await press("Delete comment");

			await press("Cancel");

			expect(screen.queryByText(DELETE_WARNING)).not.toBeInTheDocument();
			expect(host.commands).not.toContain("delete_thread");
		});

		it("keeps the thread on Escape, which reaches nothing else", async () => {
			showThread(lineComment.build());
			await press("Delete comment");

			const unhandled = await pressEscape();

			expect(screen.queryByText(DELETE_WARNING)).not.toBeInTheDocument();
			expect(host.commands).not.toContain("delete_thread");
			expect(unhandled).toBe(false);
		});

		it("asks in the diff too", async () => {
			showInlineThread(lineComment.build());

			await press("Delete comment");

			expect(screen.getByText(DELETE_WARNING)).toBeInTheDocument();
			expect(host.commands).not.toContain("delete_thread");
		});

		it("brings the question into view, since a long thread ends below it", async () => {
			const revealed = recordReveals();
			showThread(lineComment.build());

			await press("Delete comment");

			expect(revealed).toHaveLength(1);
			expect(revealed[0]).toContainElement(screen.getByText(DELETE_WARNING));
		});
	});
});
