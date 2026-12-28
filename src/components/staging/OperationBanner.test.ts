import { fireEvent, screen, waitFor } from "@testing-library/svelte";

import { beforeEach, describe, expect, it } from "vitest";

import { aMerge, aRebase } from "../../__tests__/helpers/operations.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { messagesShown } from "../../__tests__/helpers/shown-toasts.js";
import {
	bannerText,
	operationBanner,
	showOperationBanner,
} from "../../__tests__/helpers/staging/shown-operation-banner.js";
import {
	askForAMessage,
	messagesContinuedWith,
} from "../../__tests__/helpers/staging/stopped-pick.js";
import OperationBanner from "./OperationBanner.svelte";

let host: RepositoryReadHost;
beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(OperationBanner, () => {
	it("shows 'Merging' for merge operations", () => {
		showOperationBanner({
			operation: aMerge(),
		});
		expect(screen.getByText("Merging")).toBeInTheDocument();
	});

	it("shows source and target branch names", () => {
		showOperationBanner({
			operation: aMerge({ source: "feature", target: "main" }),
		});
		expect(screen.getByText("feature")).toBeInTheDocument();
		expect(screen.getByText("main")).toBeInTheDocument();
	});

	it.each(["feature", "main"])(
		"copies %s when its branch chip is pressed",
		async (name) => {
			showOperationBanner({
				operation: aMerge(),
			});

			await fireEvent.click(screen.getByRole("button", { name }));

			expect(host.clipboard.text).toBe(name);
		},
	);

	describe("when git names no branch for a side", () => {
		it("names only the branch merged into", () => {
			showOperationBanner({
				operation: aMerge({ source: null }),
			});

			expect(bannerText()).toBe("Merging into main");
			expect(screen.getByRole("button", { name: "main" })).toBeVisible();
		});

		it("names only the branch being merged", () => {
			showOperationBanner({
				operation: aMerge({ target: null }),
			});

			expect(bannerText()).toBe("Merging feature");
		});
	});

	it("names the branch a rebase replays and the one it goes onto", () => {
		showOperationBanner({ operation: aRebase() });

		expect(bannerText()).toBe("Rebasing feature onto main");
	});

	it("names the commit a rebase goes onto where no branch points", () => {
		showOperationBanner({
			operation: aRebase({
				onto: {
					commit: "7d6008b2c4e1f0a9b8c7d6e5f4a3b2c1d0e9f8a7",
					branch: null,
				},
			}),
		});

		expect(bannerText()).toBe("Rebasing feature onto 7d6008b");
	});

	it("names only the side of a rebase git knows", () => {
		showOperationBanner({ operation: aRebase({ onto: null }) });

		expect(bannerText()).toBe("Rebasing feature");
	});

	it("does not show Continue/Skip/Abort for merge", () => {
		showOperationBanner({
			operation: aMerge(),
		});
		expect(screen.queryByText("Continue")).toBeNull();
		expect(screen.queryByText("Skip")).toBeNull();
		expect(screen.queryByText("Abort")).toBeNull();
	});

	it("shows cherry-pick label", () => {
		showOperationBanner({
			operation: { kind: "cherry_pick", commit: null },
		});
		expect(screen.getByText("Cherry-picking")).toBeInTheDocument();
	});

	it.each([
		["cherry_pick", "Cherry-picking"],
		["revert", "Reverting"],
	] as const)("names the commit a %s applies", (kind, label) => {
		showOperationBanner({
			operation: {
				kind,
				commit: {
					oid: "abc1234def5678abc1234def5678abc1234def56",
					summary: "Fix the parser",
				},
			},
		});

		const banner = screen.getByText(label).parentElement;
		expect(banner).toHaveTextContent(`${label} abc1234 Fix the parser`);
	});

	it.each(["cherry_pick", "revert"] as const)(
		"warns while files of a %s are conflicted",
		(kind) => {
			showOperationBanner({
				operation: { kind, commit: null },
				resolved: false,
			});

			expect(operationBanner()).toHaveClass("bg-banner-warning-bg");
		},
	);

	it.each([
		["bisect", "Bisecting in your terminal"],
		["apply_mailbox", "Applying patches in your terminal"],
	] as const)(
		"says a %s is under way and leaves ending it to the terminal",
		(kind, said) => {
			showOperationBanner({ operation: { kind } });

			expect(screen.getByText(said)).toBeInTheDocument();
			expect(screen.queryByRole("button")).toBeNull();
		},
	);

	it("shows revert label", () => {
		showOperationBanner({
			operation: { kind: "revert", commit: null },
		});

		expect(screen.getByText("Reverting")).toBeInTheDocument();
	});

	describe.each([
		{
			kind: "cherry_pick",
			abort: "cherry_pick_abort",
			continue: "cherry_pick_continue",
			message: "Side change\n",
			editor: "Cherry-pick Commit Message",
			completed: "Cherry-pick completed",
			aborted: "Cherry-pick aborted",
			skipped:
				"Nothing was left to commit, so the cherry-pick skipped that commit.",
		},
		{
			kind: "revert",
			abort: "revert_abort",
			continue: "revert_continue",
			message: 'Revert "x"\n\nThis reverts commit abc.',
			editor: "Revert Commit Message",
			completed: "Revert completed",
			aborted: "Revert aborted",
			skipped: "Nothing was left to commit, so the revert skipped that commit.",
		},
	] as const)("while a $kind is stopped", (pick) => {
		const operation = { kind: pick.kind, commit: null };

		it("offers Continue and Abort", () => {
			showOperationBanner({ operation });

			expect(screen.getByRole("button", { name: "Continue" })).toBeEnabled();
			expect(screen.getByRole("button", { name: "Abort" })).toBeEnabled();
		});

		it("holds Continue while a conflicted file remains", () => {
			showOperationBanner({ operation, resolved: false });

			expect(screen.getByRole("button", { name: "Continue" })).toBeDisabled();
			expect(screen.getByRole("button", { name: "Abort" })).toBeEnabled();
		});

		it("aborts once the user agrees", async () => {
			host.accepts(pick.abort);
			host.dialog.confirms();
			const shown = showOperationBanner({ operation });

			await press("Abort");

			await waitFor(() => expect(messagesShown()).toEqual([pick.aborted]));
			expect(host.sent(pick.abort)).toEqual([{ path: "/repo" }]);
			expect(shown.settled).toBe(1);
		});

		it("goes on when the user declines to abort", async () => {
			const shown = showOperationBanner({ operation });

			await press("Abort");

			await waitFor(() => expect(host.dialog.questions).toHaveLength(1));
			expect(host.count(pick.abort)).toBe(0);
			expect(shown.settled).toBe(0);
		});

		it("commits with the message the user edits git's into", async () => {
			askForAMessage(host, pick);
			const shown = showOperationBanner({ operation, message: "edited" });

			await press("Continue");

			await waitFor(() => expect(messagesShown()).toEqual([pick.completed]));
			expect(shown.editors).toEqual([
				{ title: pick.editor, message: pick.message },
			]);
			expect(messagesContinuedWith(host, pick).at(-1)).toBe("edited");
		});

		it("commits nothing when the user cancels the message", async () => {
			askForAMessage(host, pick);
			const shown = showOperationBanner({ operation, message: null });

			await press("Continue");

			await waitFor(() => expect(shown.settled).toBe(1));
			expect(shown.editors).toHaveLength(1);
			expect(messagesContinuedWith(host, pick)).toHaveLength(1);
			expect(messagesShown()).toEqual([]);
		});

		it("asks for no message where the resolution leaves nothing to commit", async () => {
			host.seedResponse(pick.continue, { kind: "skipped" });
			const shown = showOperationBanner({ operation });

			await press("Continue");

			await waitFor(() => expect(messagesShown()).toEqual([pick.skipped]));
			expect(shown.editors).toEqual([]);
		});

		it("reports no failure when it stops on its next commit's conflicts", async () => {
			askForAMessage(host, pick, {
				kind: "stopped",
				operation: pick.kind,
				commit: "1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b",
			});
			const shown = showOperationBanner({ operation, message: "edited" });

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
				const reply = host.holdNextReply(pick[step]);
				showOperationBanner({ operation });

				await press(running);
				await reply.entered;

				const pressed = screen.getByRole("button", { name: running });
				expect(pressed).toHaveAttribute("aria-busy", "true");
				expect(pressed).toBeEnabled();
				expect(screen.getByRole("button", { name: held })).toBeDisabled();
				reply.release({ kind: "committed" });
			},
		);
	});
});
