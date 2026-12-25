import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeMessageEditor } from "../../__tests__/helpers/fake-message-editor.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { messagesShown } from "../../__tests__/helpers/shown-toasts.js";
import type { OperationInfo } from "../../lib/command-replies.js";
import { StoppedOperation } from "../../lib/repo/stopped-operation.svelte.js";
import OperationBanner from "./OperationBanner.svelte";

let host: RepositoryReadHost;
beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

function makeInfo(overrides: Partial<OperationInfo> = {}): OperationInfo {
	return {
		op_type: "Merge",
		source_branch: "feature",
		target_branch: "main",
		onto_oid: null,
		progress: null,
		rebase_message: null,
		commit: null,
		...overrides,
	};
}

/** Shows `operation` with a message editor the user closes with `message`, or
 *  cancels where it is null. */
function renderBanner({
	operation,
	resolved = true,
	message = null,
}: {
	operation: OperationInfo;
	resolved?: boolean;
	message?: string | null;
}) {
	const editor = new FakeMessageEditor(message);
	const shown = { settled: 0, editors: editor.opened };
	const stopped = new StoppedOperation("/repo", {
		openMessageEditor: editor.open,
		onsettled: () => {
			shown.settled += 1;
		},
	});
	render(OperationBanner, { props: { operation, stopped, resolved } });

	return shown;
}

describe("OperationBanner", () => {
	it("shows 'Merging' for merge operations", () => {
		renderBanner({
			operation: makeInfo({ op_type: "Merge" }),
		});
		expect(screen.getByText("Merging")).toBeInTheDocument();
	});

	it("shows source and target branch names", () => {
		renderBanner({
			operation: makeInfo({
				op_type: "Merge",
				source_branch: "feature",
				target_branch: "main",
			}),
		});
		expect(screen.getByText("feature")).toBeInTheDocument();
		expect(screen.getByText("main")).toBeInTheDocument();
	});

	it.each(["feature", "main"])(
		"copies %s when its branch chip is pressed",
		async (name) => {
			renderBanner({
				operation: makeInfo({ op_type: "Merge" }),
			});

			await fireEvent.click(screen.getByRole("button", { name }));

			expect(host.clipboard.text).toBe(name);
		},
	);

	describe("when git names no branch for a side", () => {
		function bannerText() {
			return screen
				.getByText("Merging")
				.parentElement?.textContent?.replace(/\s+/g, " ")
				.trim();
		}

		it("names only the branch merged into", () => {
			renderBanner({
				operation: makeInfo({ op_type: "Merge", source_branch: null }),
			});

			expect(bannerText()).toBe("Merging into main");
			expect(screen.getByRole("button", { name: "main" })).toBeVisible();
		});

		it("names only the branch being merged", () => {
			renderBanner({
				operation: makeInfo({ op_type: "Merge", target_branch: null }),
			});

			expect(bannerText()).toBe("Merging feature");
		});
	});

	it("shows 'into' for merge instead of 'onto'", () => {
		renderBanner({
			operation: makeInfo({ op_type: "Merge" }),
		});
		expect(screen.getByText("into")).toBeInTheDocument();
		expect(screen.queryByText("onto")).toBeNull();
	});

	it("does not show Continue/Skip/Abort for merge", () => {
		renderBanner({
			operation: makeInfo({ op_type: "Merge" }),
		});
		expect(screen.queryByText("Continue")).toBeNull();
		expect(screen.queryByText("Skip")).toBeNull();
		expect(screen.queryByText("Abort")).toBeNull();
	});

	it("shows cherry-pick label", () => {
		renderBanner({
			operation: makeInfo({ op_type: "CherryPick" }),
		});
		expect(screen.getByText("Cherry-picking")).toBeInTheDocument();
	});

	it.each([
		["CherryPick", "Cherry-picking"],
		["Revert", "Reverting"],
	] as const)("names the commit a %s applies", (op_type, label) => {
		renderBanner({
			operation: makeInfo({
				op_type,
				commit: {
					oid: "abc1234def5678abc1234def5678abc1234def56",
					summary: "Fix the parser",
				},
			}),
		});

		const banner = screen.getByText(label).parentElement;
		expect(banner).toHaveTextContent(`${label} abc1234 Fix the parser`);
	});

	it("shows revert label", () => {
		renderBanner({
			operation: makeInfo({ op_type: "Revert" }),
		});

		expect(screen.getByText("Reverting")).toBeInTheDocument();
	});
});

describe.each([
	{
		op_type: "CherryPick",
		command: "cherry_pick",
		message: "Side change\n",
		editor: "Cherry-pick commit message",
		completed: "Cherry-pick completed",
		aborted: "Cherry-pick aborted",
		skipped:
			"Nothing was left to commit, so the cherry-pick skipped that commit.",
	},
	{
		op_type: "Revert",
		command: "revert",
		message: 'Revert "x"\n\nThis reverts commit abc.',
		editor: "Revert commit message",
		completed: "Revert completed",
		aborted: "Revert aborted",
		skipped: "Nothing was left to commit, so the revert skipped that commit.",
	},
] as const)("OperationBanner while a $op_type is stopped", (pick) => {
	const operation = makeInfo({ op_type: pick.op_type });

	/** Continuing asks for a message first where the resolution changes
	 *  something, and commits once one arrives. */
	function needsAMessage() {
		host.seedResponse("get_merge_message", pick.message);
		host.answers(`${pick.command}_continue`, ({ message }) =>
			message == null ? "needs_message" : "committed",
		);
	}

	function continued() {
		return host.sent(`${pick.command}_continue`).map(({ message }) => message);
	}

	const press = (name: string) =>
		fireEvent.click(screen.getByRole("button", { name }));

	it("offers Continue and Abort", () => {
		renderBanner({ operation });

		expect(screen.getByRole("button", { name: "Continue" })).toBeEnabled();
		expect(screen.getByRole("button", { name: "Abort" })).toBeEnabled();
	});

	it("holds Continue while a conflicted file remains", () => {
		renderBanner({ operation, resolved: false });

		expect(screen.getByRole("button", { name: "Continue" })).toBeDisabled();
		expect(screen.getByRole("button", { name: "Abort" })).toBeEnabled();
	});

	it("aborts once the user agrees", async () => {
		host.accepts(`${pick.command}_abort`);
		host.dialog.confirms();
		const shown = renderBanner({ operation });

		await press("Abort");

		await waitFor(() => expect(messagesShown()).toEqual([pick.aborted]));
		expect(host.sent(`${pick.command}_abort`)).toEqual([{ path: "/repo" }]);
		expect(shown.settled).toBe(1);
	});

	it("goes on when the user declines to abort", async () => {
		const shown = renderBanner({ operation });

		await press("Abort");

		await waitFor(() => expect(host.dialog.questions).toHaveLength(1));
		expect(host.count(`${pick.command}_abort`)).toBe(0);
		expect(shown.settled).toBe(0);
	});

	it("commits with the message the user edits git's into", async () => {
		needsAMessage();
		const shown = renderBanner({ operation, message: "edited" });

		await press("Continue");

		await waitFor(() => expect(messagesShown()).toEqual([pick.completed]));
		expect(shown.editors).toEqual([
			{ title: pick.editor, message: pick.message },
		]);
		expect(continued().at(-1)).toBe("edited");
	});

	it("commits nothing when the user cancels the message", async () => {
		needsAMessage();
		const shown = renderBanner({ operation, message: null });

		await press("Continue");

		await waitFor(() => expect(shown.settled).toBe(1));
		expect(shown.editors).toHaveLength(1);
		expect(continued()).toHaveLength(1);
		expect(messagesShown()).toEqual([]);
	});

	it("asks for no message where the resolution leaves nothing to commit", async () => {
		host.seedResponse(`${pick.command}_continue`, "skipped");
		const shown = renderBanner({ operation });

		await press("Continue");

		await waitFor(() => expect(messagesShown()).toEqual([pick.skipped]));
		expect(shown.editors).toEqual([]);
	});

	it("reports no failure when it stops on its next commit's conflicts", async () => {
		host.seedResponse("get_merge_message", pick.message);
		host.seedResponse(`${pick.command}_continue`, "needs_message");
		host.refusesNext(
			`${pick.command}_continue`,
			{
				code: "conflict_state",
				message: "error: could not apply 1a2b3c4... Side change again",
			},
			({ message }) => message != null,
		);
		const shown = renderBanner({ operation, message: "edited" });

		await press("Continue");

		await waitFor(() => expect(shown.settled).toBe(1));
		expect(messagesShown()).toEqual([]);
	});

	it.each([
		{ running: "Continue", held: "Abort", step: "continue" },
		{ running: "Abort", held: "Continue", step: "abort" },
	] as const)(
		"shows $running as busy under its own label and holds $held",
		async ({ running, held, step }) => {
			host.dialog.confirms();
			const reply = host.holdNextReply(`${pick.command}_${step}`);
			renderBanner({ operation });

			await press(running);
			await reply.entered;

			const pressed = screen.getByRole("button", { name: running });
			expect(pressed).toHaveAttribute("aria-busy", "true");
			expect(pressed).toBeEnabled();
			expect(screen.getByRole("button", { name: held })).toBeDisabled();
			reply.release("committed");
		},
	);
});
