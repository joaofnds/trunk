import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { LinearHistory } from "../../__tests__/helpers/linear-history.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	showUndoButtons,
	undoButtonsHost,
} from "../../__tests__/helpers/undo-buttons.js";
import { pushRedo } from "../../lib/repo/undo-redo.svelte.js";
import { setUpdateFrozen } from "../../lib/updates/updates-lifecycle.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = undoButtonsHost();
});

describe("the undo and redo keys", () => {
	let shown: LinearHistory;

	function linearHistory(...commits: string[]) {
		shown = new LinearHistory(host, commits);
		return shown;
	}

	function showButtons() {
		const view = showUndoButtons({ shownHeadOid: shown.tip });
		shown.repaint = (tip) => void view.rerender({ shownHeadOid: tip });
		return {
			undo: screen.getByRole("button", { name: "Undo" }),
			redo: screen.getByRole("button", { name: "Redo" }),
		};
	}

	function press(
		target: Element,
		chord: { key: string; shiftKey?: boolean; repeat?: boolean },
		modifier: "metaKey" | "ctrlKey" = "metaKey",
	) {
		return fireEvent.keyDown(target, { ...chord, [modifier]: true });
	}

	const cmdZ = { key: "z" };
	const cmdShiftZ = { key: "Z", shiftKey: true };

	it("undoes the last commit on Cmd+Z", async () => {
		const history = linearHistory("root", "parent", "tip");
		const { undo } = showButtons();
		await waitFor(() => expect(undo).toBeEnabled());

		const notCancelled = await press(document.body, cmdZ);

		expect(notCancelled).toBe(false);
		await waitFor(() => expect(history.tip).toBe("parent"));
	});

	it("redoes the undone commit on Cmd+Shift+Z", async () => {
		const history = linearHistory("root", "parent", "tip");
		const { undo, redo } = showButtons();
		await waitFor(() => expect(undo).toBeEnabled());
		await press(document.body, cmdZ);
		await waitFor(() => expect(redo).toBeEnabled());

		await press(document.body, cmdShiftZ);

		await waitFor(() => expect(history.tip).toBe("tip"));
	});

	it("undoes on Ctrl+Z outside macOS", async () => {
		const history = linearHistory("root", "parent", "tip");
		const { undo } = showButtons();
		await waitFor(() => expect(undo).toBeEnabled());

		await press(document.body, cmdZ, "ctrlKey");

		await waitFor(() => expect(history.tip).toBe("parent"));
	});

	it("stops offering Undo once it reaches the root commit", async () => {
		linearHistory("root", "tip");
		const { undo } = showButtons();
		await waitFor(() => expect(undo).toBeEnabled());

		await press(document.body, cmdZ);

		await waitFor(() => expect(undo).toBeDisabled());
	});

	it("redoes a second undone commit right after the first redo lands", async () => {
		const history = linearHistory("root", "one", "two", "three");
		const { undo, redo } = showButtons();
		await waitFor(() => expect(undo).toBeEnabled());
		await press(document.body, cmdZ);
		await waitFor(() => expect(history.tip).toBe("two"));
		await press(document.body, cmdZ);
		await waitFor(() => expect(history.tip).toBe("one"));
		await waitFor(() => expect(redo).toBeEnabled());
		await press(document.body, cmdShiftZ);
		await waitFor(() => expect(history.tip).toBe("two"));

		await waitFor(() => expect(redo).toBeEnabled());
		await press(document.body, cmdShiftZ);

		await waitFor(() => expect(history.tip).toBe("three"));
		expect(history.refused).toEqual([]);
	});

	describe("when on macOS", () => {
		beforeEach(() => {
			const platform = vi
				.spyOn(navigator, "platform", "get")
				.mockReturnValue("MacIntel");
			onTestFinished(() => platform.mockRestore());
		});

		it("undoes the last commit on Cmd+Z", async () => {
			const history = linearHistory("root", "parent", "tip");
			const { undo } = showButtons();
			await waitFor(() => expect(undo).toBeEnabled());

			await press(document.body, cmdZ);

			await waitFor(() => expect(history.tip).toBe("parent"));
		});

		it("leaves Ctrl+Z alone", async () => {
			const history = linearHistory("root", "parent", "tip");
			const { undo } = showButtons();
			await waitFor(() => expect(undo).toBeEnabled());

			const notCancelled = await press(document.body, cmdZ, "ctrlKey");

			expect(notCancelled).toBe(true);
			expect(history.tip).toBe("tip");
		});
	});

	describe("when the keys belong to something else", () => {
		it("leaves Cmd+Z to the text field that has focus", async () => {
			const history = linearHistory("root", "parent", "tip");
			const { undo } = showButtons();
			await waitFor(() => expect(undo).toBeEnabled());
			const field = document.body.appendChild(document.createElement("input"));
			onTestFinished(() => field.remove());
			field.focus();

			const notCancelled = await press(field, cmdZ);

			expect(notCancelled).toBe(true);
			expect(history.tip).toBe("tip");
		});

		it("leaves Cmd+Z alone while a dialog is open", async () => {
			const history = linearHistory("root", "parent", "tip");
			const { undo } = showButtons();
			await waitFor(() => expect(undo).toBeEnabled());
			const dialog = document.body.appendChild(
				document.createElement("dialog"),
			);
			onTestFinished(() => dialog.remove());
			dialog.setAttribute("open", "");

			const notCancelled = await press(document.body, cmdZ);

			expect(notCancelled).toBe(true);
			expect(history.tip).toBe("tip");
		});

		it("leaves Cmd+Z alone while an update freezes the app", async () => {
			const history = linearHistory("root", "parent", "tip");
			const { undo } = showButtons();
			await waitFor(() => expect(undo).toBeEnabled());
			setUpdateFrozen(true);
			onTestFinished(() => setUpdateFrozen(false));

			const notCancelled = await press(document.body, cmdZ);

			expect(notCancelled).toBe(true);
			expect(history.tip).toBe("tip");
		});
	});

	describe("when the history cannot take the step", () => {
		it("does nothing on Cmd+Z at the root commit", async () => {
			const history = linearHistory("root");
			showButtons();

			await press(document.body, cmdZ);

			expect(history.refused).toEqual([]);
		});

		it("does nothing on Cmd+Shift+Z when the redo belongs elsewhere", async () => {
			const history = linearHistory("root", "parent");
			pushRedo({
				kind: "commit",
				undoneOid: "tip",
				headOid: "other",
				repoPath: "/test/repo",
			});
			const { undo } = showButtons();
			await waitFor(() => expect(undo).toBeEnabled());

			await press(document.body, cmdShiftZ);

			expect(history.refused).toEqual([]);
		});

		it("takes one step for a held Cmd+Z", async () => {
			const history = linearHistory("root", "one", "two");
			const { undo } = showButtons();
			await waitFor(() => expect(undo).toBeEnabled());
			await press(document.body, cmdZ);
			await waitFor(() => expect(history.tip).toBe("one"));
			await waitFor(() => expect(undo).toBeEnabled());

			const notCancelled = await press(document.body, {
				...cmdZ,
				repeat: true,
			});

			expect(notCancelled).toBe(false);
			expect(history.tip).toBe("one");
		});

		it("ignores Cmd+Shift+Z while an undo is still running", async () => {
			const history = linearHistory("root", "one", "two");
			const { undo, redo } = showButtons();
			await waitFor(() => expect(undo).toBeEnabled());
			await press(document.body, cmdZ);
			await waitFor(() => expect(redo).toBeEnabled());
			const release = history.hold();
			await press(document.body, cmdZ);

			await press(document.body, cmdShiftZ);
			release();

			await waitFor(() => expect(history.tip).toBe("root"));
			await waitFor(() => expect(redo).toBeEnabled());
			expect(history.refused).toEqual([]);
		});

		it("ignores Cmd+Z while a redo is still running", async () => {
			const history = linearHistory("root", "one", "two");
			const { undo, redo } = showButtons();
			await waitFor(() => expect(undo).toBeEnabled());
			await press(document.body, cmdZ);
			await waitFor(() => expect(redo).toBeEnabled());
			const release = history.hold();
			await press(document.body, cmdShiftZ);

			await press(document.body, cmdZ);
			release();

			await waitFor(() => expect(history.tip).toBe("two"));
			expect(history.refused).toEqual([]);
		});
	});
});
