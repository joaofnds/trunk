import { fireEvent, render, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { getByTooltip } from "../../__tests__/helpers/by-tooltip.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	aDoneComment,
	aLineComment,
	showThread,
	threadCardProps,
} from "../../__tests__/helpers/thread-card.js";
import {
	COMMENT_BODY,
	EXCERPT_NUMBER,
	THREAD_MESSAGE,
} from "../../__tests__/helpers/thread-parts.js";
import {
	fieldNamed,
	sendWithKeys,
	writeIn,
} from "../../__tests__/helpers/write-in.js";
import { REVIEWER } from "../../lib/review/reviewer.svelte.js";
import ThreadCard from "./ThreadCard.svelte";

const DELETE_WARNING =
	"Delete this thread and its replies? This cannot be undone.";

beforeEach(() => {
	RepositoryReadHost.untilTestEnds();
});

function commentBody(container: Element) {
	return container.querySelector(COMMENT_BODY);
}

describe(ThreadCard, () => {
	describe("the comment it starts with", () => {
		it("draws the markup the backend made of it", () => {
			const { container } = showThread(
				aLineComment({
					text: "**bold** body",
					text_html: aMarkup("<p><strong>bold</strong> body</p>"),
				}),
			);

			expect(commentBody(container)?.innerHTML).toContain(
				"<p><strong>bold</strong> body</p>",
			);
		});

		it("lets the reader select its text and its code, but no line number", () => {
			const { container } = showThread(aLineComment());

			expect(commentBody(container)).toHaveClass("select-text");
			expect(
				screen.getByText("const x = 2;").closest("[data-code-line]"),
			).toHaveClass("select-text");
			expect(container.querySelector(EXCERPT_NUMBER)).toHaveClass(
				"select-none",
			);
		});

		it("says how long ago it was written", () => {
			const clock = new FakeScheduler(Date.UTC(2026, 9, 6, 12));

			render(ThreadCard, {
				props: threadCardProps(
					aLineComment({ created_at: Date.UTC(2026, 9, 4, 11) / 1000 }),
				),
				context: clockContext(clock),
			});

			expect(screen.getByText("2d")).toBeInTheDocument();
		});

		it("marks one the agent cannot read yet as pending", () => {
			showThread(aLineComment({ pending: true, batch_held: true }));

			expect(screen.getByText("Pending")).toBeInTheDocument();
		});

		it("marks one that was sent as nothing", () => {
			showThread(aLineComment({ pending: false }));

			expect(screen.queryByText("Pending")).not.toBeInTheDocument();
		});

		it("dims in a dismissed thread", async () => {
			const { container } = showThread(aDoneComment({ state: "dismissed" }));

			await press("Expand thread");

			expect(commentBody(container)).toHaveClass("comment-card-text-dim");
		});

		it("stays strong in a done thread", async () => {
			const { container } = showThread(aDoneComment());

			await press("Expand thread");

			expect(commentBody(container)).not.toHaveClass("comment-card-text-dim");
		});

		it.each(["Edit comment", "Delete comment"])(
			"holds %s on its author's line, in sight without the pointer",
			(name) => {
				showThread(aLineComment());

				const action = screen.getByRole("button", { name });
				expect(action.closest(THREAD_MESSAGE)).toHaveTextContent(
					"needs a null check here",
				);
				expect(action.closest(".opacity-0")).toBeNull();
			},
		);

		it("keeps its delete quiet until it is pointed at", () => {
			showThread(aLineComment());

			const remove = screen.getByRole("button", { name: "Delete comment" });
			expect(remove).toHaveClass("text-text-subtle", "hover:text-danger");
			expect(remove).not.toHaveClass("text-danger");
		});
	});

	describe("who wrote it", () => {
		it("is you, drawn as yourself, from the window", () => {
			showThread(aLineComment({ channel: "human" }));

			expect(screen.getByText("You")).toBeInTheDocument();
			expect(getByTooltip(document.body, "You")).toBeInTheDocument();
		});

		it("is the agent, drawn as a prompt, from the command line", () => {
			showThread(aLineComment({ channel: "agent" }));

			expect(screen.getByText("Agent")).toBeInTheDocument();
			expect(
				getByTooltip(document.body, "Agent (via trunk CLI)"),
			).toHaveTextContent(">_");
		});

		it("draws your initials once the repository names you", () => {
			render(ThreadCard, {
				props: threadCardProps(aLineComment()),
				context: clockContext().set(REVIEWER, { initials: "JF" }),
			});

			expect(getByTooltip(document.body, "You")).toHaveTextContent("JF");
		});
	});

	describe("editing it", () => {
		it("saves from the keyboard", async () => {
			const edits: [string, string][] = [];
			showThread(aLineComment(), {
				onedit: async (id, text) => {
					edits.push([id, text]);
					return true;
				},
			});
			await press("Edit comment");
			await writeIn("Edit comment", "a sharper note");

			await sendWithKeys("Edit comment");

			expect(edits).toEqual([["c1", "a sharper note"]]);
		});

		it("closes once the save lands", async () => {
			showThread(aLineComment(), { onedit: async () => true });
			await press("Edit comment");
			await writeIn("Edit comment", "a sharper note");

			await press("Save");

			expect(
				screen.queryByRole("textbox", { name: "Edit comment" }),
			).not.toBeInTheDocument();
		});

		it("keeps the text when the save is refused", async () => {
			showThread(aLineComment(), { onedit: async () => false });
			await press("Edit comment");
			await writeIn("Edit comment", "keep this edit");

			await press("Save");

			expect(fieldNamed("Edit comment")).toHaveValue("keep this edit");
		});

		it("saves once while the first save is under way", async () => {
			const edits: string[] = [];
			showThread(aLineComment(), {
				onedit: (_id, text) => {
					edits.push(text);
					return new Promise<boolean>(() => {});
				},
			});
			await press("Edit comment");
			await writeIn("Edit comment", "a sharper note");
			await press("Save");

			await sendWithKeys("Edit comment");

			expect(edits).toEqual(["a sharper note"]);
		});

		it("leaves the comment as it was on Escape", async () => {
			const edits: string[] = [];
			showThread(aLineComment(), {
				onedit: async (_id, text) => {
					edits.push(text);
					return true;
				},
			});
			await press("Edit comment");

			await fireEvent.keyDown(fieldNamed("Edit comment"), { key: "Escape" });

			expect(
				screen.queryByRole("textbox", { name: "Edit comment" }),
			).not.toBeInTheDocument();
			expect(edits).toEqual([]);
		});
	});

	describe("deleting it", () => {
		let deleted: string[];
		const ondelete = (id: string) => void deleted.push(id);

		beforeEach(() => {
			deleted = [];
		});

		it("asks in the card first", async () => {
			showThread(aLineComment(), { ondelete });

			await press("Delete comment");

			expect(screen.getByText(DELETE_WARNING)).toBeInTheDocument();
			expect(deleted).toEqual([]);
		});

		it("deletes the thread once confirmed", async () => {
			showThread(aLineComment(), { ondelete });
			await press("Delete comment");

			await press("Delete");

			expect(deleted).toEqual(["c1"]);
		});

		it("keeps the thread once cancelled", async () => {
			showThread(aLineComment(), { ondelete });
			await press("Delete comment");

			await press("Cancel");

			expect(screen.queryByText(DELETE_WARNING)).not.toBeInTheDocument();
			expect(deleted).toEqual([]);
		});

		it("deletes at once where nothing is to be confirmed", async () => {
			showThread(aLineComment(), { confirmDelete: false, ondelete });

			await press("Delete comment");

			expect(deleted).toEqual(["c1"]);
		});
	});
});
