import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-button.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	lineComment,
	showInlineThread,
	showThread,
} from "../../__tests__/helpers/review/thread-card.js";
import type { ThreadState } from "../../lib/command-replies.js";
import ThreadCard from "./ThreadCard.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts("set_thread_state");
});

function offeredActions(): (string | undefined)[] {
	const actions = within(screen.getByRole("banner")).getByRole("group", {
		name: "Thread actions",
	});

	return within(actions)
		.queryAllByRole("button")
		.map((button) => button.textContent?.trim());
}

describe(ThreadCard, () => {
	it("names the thread's state in its header", () => {
		showThread(lineComment.with({ state: "dismissed" }).build());

		expect(screen.getByRole("banner")).toHaveTextContent("Dismissed");
	});

	describe("the states its header offers", () => {
		it.each<{
			state: ThreadState;
			allowed: readonly ThreadState[];
			labels: readonly string[];
		}>([
			{
				state: "open",
				allowed: ["done", "dismissed"],
				labels: ["Dismiss", "Mark done"],
			},
			{
				state: "addressed",
				allowed: ["done", "dismissed", "open"],
				labels: ["Dismiss", "Mark done"],
			},
			{ state: "done", allowed: ["open"], labels: ["Reopen"] },
			{ state: "dismissed", allowed: ["open"], labels: ["Reopen"] },
		])("are $labels for a $state thread", ({ state, allowed, labels }) => {
			showThread(
				lineComment.with({ state, allowed_transitions: allowed }).build(),
			);

			expect(offeredActions()).toEqual(labels);
		});

		it("follow what the backend allows, not the state", () => {
			showThread(
				lineComment
					.with({
						state: "done",
						allowed_transitions: ["done", "dismissed"],
					})
					.build(),
			);

			expect(offeredActions()).toEqual(["Dismiss", "Mark done"]);
		});
	});

	describe("changing the state", () => {
		it.each([
			{ action: "Mark done", thread: lineComment.build(), next: "done" },
			{ action: "Dismiss", thread: lineComment.build(), next: "dismissed" },
			{
				action: "Reopen",
				thread: lineComment.with({ state: "done" }).build(),
				next: "open",
			},
			{
				action: "Mark done",
				thread: lineComment
					.with({
						state: "addressed",
						allowed_transitions: ["done", "dismissed", "open"],
					})
					.build(),
				next: "done",
			},
		])(
			"sets a $thread.state thread to $next on $action",
			async ({ action, thread, next }) => {
				showThread(thread);

				await press(action);

				expect(host.sent("set_thread_state")).toEqual([
					{ path: "/repo", id: "c1", next },
				]);
			},
		);

		it("changes it once for a double click", async () => {
			showThread(lineComment.build());
			const markDone = screen.getByRole("button", { name: "Mark done" });

			await fireEvent.click(markDone, { detail: 1 });
			await fireEvent.click(markDone, { detail: 2 });

			expect(host.sent("set_thread_state")).toHaveLength(1);
		});
	});

	describe("the keys its controls name", () => {
		it.each([
			{
				role: "button",
				name: "Mark done",
				title: "Mark done (D)",
				key: "D",
				thread: lineComment.build(),
			},
			{
				role: "button",
				name: "Dismiss",
				title: "Dismiss (X)",
				key: "X",
				thread: lineComment.build(),
			},
			{
				role: "textbox",
				name: "Reply",
				title: "Write a reply (R)",
				key: "R",
				thread: lineComment.build(),
			},
			{
				role: "button",
				name: "Reopen",
				title: "Reopen (O)",
				key: "O",
				thread: lineComment.with({ state: "done" }).build(),
			},
		])(
			"are $key for $name on the thread the keys act on",
			({ role, name, title, key, thread }) => {
				showThread(thread, { focused: true });

				const control = screen.getByRole(role, { name });
				expect(control).toHaveAttribute("data-tooltip", title);
				expect(control).toHaveAttribute("aria-keyshortcuts", key);
			},
		);

		it("wait for the thread to be selected on any other", () => {
			showThread(lineComment.build(), { focused: false });

			const dismiss = screen.getByRole("button", { name: "Dismiss" });
			expect(dismiss).toHaveAttribute(
				"data-tooltip",
				"Dismiss (select this thread to use X)",
			);
			expect(dismiss).not.toHaveAttribute("aria-keyshortcuts");
		});

		it.each([
			{ role: "button", name: "Mark done" },
			{ role: "textbox", name: "Reply" },
		])("are none for $name inside the diff", ({ role, name }) => {
			showInlineThread(lineComment.build());

			const control = screen.getByRole(role, { name });
			expect(control).not.toHaveAttribute("data-tooltip");
			expect(control).not.toHaveAttribute("aria-keyshortcuts");
		});
	});
});
