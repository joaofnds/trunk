import { invoke } from "@tauri-apps/api/core";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { ask } from "@tauri-apps/plugin-dialog";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { BackendCall } from "../__tests__/helpers/backend-call.js";
import type { Conclusion, OperationInfo } from "../lib/command-replies";
import { _resetToasts, toasts } from "../lib/toast.svelte.js";
import OperationBanner from "./OperationBanner.svelte";

// Tauri mocks declared locally (not the shared side-effect helper) so vi.mock
// hoisting binds the invoke/ask the component sees to these mocks (76-03 decision).
vi.mock("@tauri-apps/api/core", () => ({
	invoke: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
	writeText: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
	open: vi.fn(),
	ask: vi.fn().mockResolvedValue(false),
}));

/** What continuing answers when the resolution changes something: a message is
 *  asked for first, and the commit is made once one arrives. */
function concluded(args: unknown): Conclusion {
	const message =
		typeof args === "object" && args !== null && "message" in args
			? args.message
			: null;
	return message == null ? "needs_message" : "committed";
}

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

describe("OperationBanner", () => {
	it("shows 'Merging' for merge operations", () => {
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "Merge" }),
				repoPath: "/repo",
				resolved: true,
			},
		});
		expect(screen.getByText("Merging")).toBeInTheDocument();
	});

	it("shows source and target branch names", () => {
		render(OperationBanner, {
			props: {
				info: makeInfo({
					op_type: "Merge",
					source_branch: "feature",
					target_branch: "main",
				}),
				repoPath: "/repo",
				resolved: true,
			},
		});
		expect(screen.getByText("feature")).toBeInTheDocument();
		expect(screen.getByText("main")).toBeInTheDocument();
	});

	it.each(["feature", "main"])(
		"copies %s when its branch chip is pressed",
		async (name) => {
			vi.mocked(writeText).mockClear();
			render(OperationBanner, {
				props: {
					info: makeInfo({ op_type: "Merge" }),
					repoPath: "/repo",
					resolved: true,
				},
			});

			await fireEvent.click(screen.getByRole("button", { name }));

			expect(vi.mocked(writeText)).toHaveBeenCalledWith(name);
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
			render(OperationBanner, {
				props: {
					info: makeInfo({ op_type: "Merge", source_branch: null }),
					repoPath: "/repo",
					resolved: true,
				},
			});

			expect(bannerText()).toBe("Merging into main");
			expect(screen.getByRole("button", { name: "main" })).toBeVisible();
		});

		it("names only the branch being merged", () => {
			render(OperationBanner, {
				props: {
					info: makeInfo({ op_type: "Merge", target_branch: null }),
					repoPath: "/repo",
					resolved: true,
				},
			});

			expect(bannerText()).toBe("Merging feature");
		});
	});

	it("shows 'into' for merge instead of 'onto'", () => {
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "Merge" }),
				repoPath: "/repo",
				resolved: true,
			},
		});
		expect(screen.getByText("into")).toBeInTheDocument();
		expect(screen.queryByText("onto")).toBeNull();
	});

	it("does not show Continue/Skip/Abort for merge", () => {
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "Merge" }),
				repoPath: "/repo",
				resolved: true,
			},
		});
		expect(screen.queryByText("Continue")).toBeNull();
		expect(screen.queryByText("Skip")).toBeNull();
		expect(screen.queryByText("Abort")).toBeNull();
	});

	it("shows cherry-pick label", () => {
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "CherryPick" }),
				repoPath: "/repo",
				resolved: true,
			},
		});
		expect(screen.getByText("Cherry-picking")).toBeInTheDocument();
	});

	it.each([
		["CherryPick", "Cherry-picking"],
		["Revert", "Reverting"],
	] as const)("names the commit a %s applies", (op_type, label) => {
		render(OperationBanner, {
			props: {
				info: makeInfo({
					op_type,
					commit: {
						oid: "abc1234def5678abc1234def5678abc1234def56",
						summary: "Fix the parser",
					},
				}),
				repoPath: "/repo",
				resolved: true,
			},
		});

		const banner = screen.getByText(label).parentElement;
		expect(banner).toHaveTextContent(`${label} abc1234 Fix the parser`);
	});

	it("shows revert label", () => {
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "Revert" }),
				repoPath: "/repo",
				resolved: true,
			},
		});

		expect(screen.getByText("Reverting")).toBeInTheDocument();
	});
});

describe("OperationBanner revert recovery", () => {
	const mockInvoke = vi.mocked<BackendCall>(invoke);
	const mockAsk = vi.mocked(ask);

	beforeEach(() => {
		mockInvoke.mockReset();
		mockInvoke.mockImplementation((cmd, args?: unknown) => {
			if (cmd === "get_merge_message")
				return Promise.resolve('Revert "x"\n\nThis reverts commit abc.');
			if (cmd === "revert_continue") return Promise.resolve(concluded(args));
			return Promise.resolve(undefined);
		});
		mockAsk.mockReset();
		mockAsk.mockResolvedValue(true);
	});

	it("renders Continue and Abort buttons for a revert state", () => {
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "Revert" }),
				repoPath: "/repo",
				resolved: true,
			},
		});
		expect(screen.getByText("Continue")).toBeInTheDocument();
		expect(screen.getByText("Abort")).toBeInTheDocument();
	});

	it.each(["CherryPick", "Revert"] as const)(
		"holds %s's Continue while a conflicted file remains",
		(op_type) => {
			render(OperationBanner, {
				props: {
					info: makeInfo({ op_type }),
					repoPath: "/repo",
					resolved: false,
				},
			});

			expect(screen.getByRole("button", { name: "Continue" })).toBeDisabled();
			expect(screen.getByRole("button", { name: "Abort" })).toBeEnabled();
		},
	);

	it("calls revert_abort and onaction when Abort is confirmed", async () => {
		const onaction = vi.fn();
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "Revert" }),
				repoPath: "/repo",
				resolved: true,
				onaction,
			},
		});
		await fireEvent.click(screen.getByText("Abort"));
		await waitFor(() => {
			expect(mockInvoke).toHaveBeenCalledWith("revert_abort", {
				path: "/repo",
			});
		});
		await waitFor(() => {
			expect(onaction).toHaveBeenCalled();
		});
	});

	it("routes Continue through get_merge_message, the editor, then revert_continue", async () => {
		const onopenmessageeditor = vi.fn().mockResolvedValue("edited revert");
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "Revert" }),
				repoPath: "/repo",
				resolved: true,
				onopenmessageeditor,
			},
		});
		await fireEvent.click(screen.getByText("Continue"));
		await waitFor(() => {
			expect(mockInvoke).toHaveBeenCalledWith("get_merge_message", {
				path: "/repo",
			});
		});
		expect(onopenmessageeditor).toHaveBeenCalledWith(
			'Revert "x"\n\nThis reverts commit abc.',
			"Revert commit message",
		);
		await waitFor(() => {
			expect(mockInvoke).toHaveBeenCalledWith("revert_continue", {
				path: "/repo",
				message: "edited revert",
			});
		});
	});

	it("makes no revert_continue commit when the editor is cancelled", async () => {
		const onopenmessageeditor = vi.fn().mockResolvedValue(null);
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "Revert" }),
				repoPath: "/repo",
				resolved: true,
				onopenmessageeditor,
			},
		});
		await fireEvent.click(screen.getByText("Continue"));
		await waitFor(() => {
			expect(onopenmessageeditor).toHaveBeenCalled();
		});
		expect(mockInvoke).not.toHaveBeenCalledWith("revert_continue", {
			path: "/repo",
			message: expect.any(String),
		});
	});

	it("does not wire a merge-continue editor button for a merge state", () => {
		const onopenmessageeditor = vi.fn();
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "Merge" }),
				repoPath: "/repo",
				resolved: true,
				onopenmessageeditor,
			},
		});
		expect(screen.queryByText("Continue")).toBeNull();
		expect(screen.queryByText("Abort")).toBeNull();
	});
});

// A CherryPick state rendered a label and no buttons, so a conflicted
// cherry-pick had no exit inside the app. This is the same trap the revert
// recovery above was written to close.
describe("OperationBanner cherry-pick recovery", () => {
	const mockInvoke = vi.mocked<BackendCall>(invoke);
	const mockAsk = vi.mocked(ask);

	beforeEach(() => {
		mockInvoke.mockReset();
		mockInvoke.mockImplementation((cmd, args?: unknown) => {
			if (cmd === "get_merge_message") return Promise.resolve("Side change\n");
			if (cmd === "cherry_pick_continue")
				return Promise.resolve(concluded(args));
			return Promise.resolve(undefined);
		});
		mockAsk.mockReset();
		mockAsk.mockResolvedValue(true);
	});

	it("renders Continue and Abort buttons for a cherry-pick state", () => {
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "CherryPick" }),
				repoPath: "/repo",
				resolved: true,
			},
		});
		expect(screen.getByText("Continue")).toBeInTheDocument();
		expect(screen.getByText("Abort")).toBeInTheDocument();
	});

	it("calls cherry_pick_abort and onaction when Abort is confirmed", async () => {
		const onaction = vi.fn();
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "CherryPick" }),
				repoPath: "/repo",
				resolved: true,
				onaction,
			},
		});
		await fireEvent.click(screen.getByText("Abort"));
		await waitFor(() => {
			expect(mockInvoke).toHaveBeenCalledWith("cherry_pick_abort", {
				path: "/repo",
			});
		});
		await waitFor(() => {
			expect(onaction).toHaveBeenCalled();
		});
	});

	it("routes Continue through get_merge_message, the editor, then cherry_pick_continue", async () => {
		const onopenmessageeditor = vi.fn().mockResolvedValue("edited pick");
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "CherryPick" }),
				repoPath: "/repo",
				resolved: true,
				onopenmessageeditor,
			},
		});
		await fireEvent.click(screen.getByText("Continue"));
		await waitFor(() => {
			expect(onopenmessageeditor).toHaveBeenCalledWith(
				"Side change\n",
				"Cherry-pick commit message",
			);
		});
		await waitFor(() => {
			expect(mockInvoke).toHaveBeenCalledWith("cherry_pick_continue", {
				path: "/repo",
				message: "edited pick",
			});
		});
	});

	it("makes no commit when the editor is cancelled", async () => {
		const onopenmessageeditor = vi.fn().mockResolvedValue(null);
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "CherryPick" }),
				repoPath: "/repo",
				resolved: true,
				onopenmessageeditor,
			},
		});
		await fireEvent.click(screen.getByText("Continue"));
		await waitFor(() => {
			expect(onopenmessageeditor).toHaveBeenCalled();
		});
		expect(mockInvoke).not.toHaveBeenCalledWith("cherry_pick_continue", {
			path: "/repo",
			message: expect.any(String),
		});
	});

	it("says the cherry-pick completed once its message is committed", async () => {
		_resetToasts();
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "CherryPick" }),
				repoPath: "/repo",
				resolved: true,
				onopenmessageeditor: vi.fn().mockResolvedValue("edited pick"),
			},
		});

		await fireEvent.click(screen.getByText("Continue"));

		await waitFor(() => {
			expect(toasts.items.map(({ message }) => message)).toEqual([
				"Cherry-pick completed",
			]);
		});
	});

	it("reports no failure when the sequence stops on its next commit's conflicts", async () => {
		_resetToasts();
		mockInvoke.mockImplementation((cmd, args?: unknown) => {
			if (cmd === "get_merge_message") return Promise.resolve("Side change\n");
			if (cmd !== "cherry_pick_continue") return Promise.resolve(undefined);
			return concluded(args) === "needs_message"
				? Promise.resolve("needs_message")
				: Promise.reject({
						code: "conflict_state",
						message: "error: could not apply 1a2b3c4... Side change again",
					});
		});
		const onaction = vi.fn();
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "CherryPick" }),
				repoPath: "/repo",
				resolved: true,
				onopenmessageeditor: vi.fn().mockResolvedValue("edited pick"),
				onaction,
			},
		});

		await fireEvent.click(screen.getByText("Continue"));

		await waitFor(() => expect(onaction).toHaveBeenCalled());
		expect(toasts.items).toEqual([]);
	});

	it("ends a cherry-pick resolved back to HEAD without asking for a message", async () => {
		_resetToasts();
		mockInvoke.mockImplementation((cmd) =>
			Promise.resolve(cmd === "cherry_pick_continue" ? "skipped" : undefined),
		);
		const onopenmessageeditor = vi.fn();
		render(OperationBanner, {
			props: {
				info: makeInfo({ op_type: "CherryPick" }),
				repoPath: "/repo",
				resolved: true,
				onopenmessageeditor,
			},
		});

		await fireEvent.click(screen.getByText("Continue"));

		await waitFor(() => {
			expect(toasts.items.map(({ message }) => message)).toEqual([
				"Nothing was left to commit, so the cherry-pick skipped that commit.",
			]);
		});
		expect(onopenmessageeditor).not.toHaveBeenCalled();
	});
});

describe("OperationBanner while an action runs", () => {
	const mockInvoke = vi.mocked<BackendCall>(invoke);
	let release = () => {};

	beforeEach(() => {
		mockInvoke.mockReset();
		vi.mocked(ask).mockReset();
		vi.mocked(ask).mockResolvedValue(true);
	});

	afterEach(() => {
		release();
	});

	describe.each([
		{ op_type: "CherryPick", command: "cherry_pick" },
		{ op_type: "Revert", command: "revert" },
	] as const)("for a $op_type", ({ op_type, command }) => {
		it.each([
			{ running: "Continue", held: "Abort", cmd: `${command}_continue` },
			{ running: "Abort", held: "Continue", cmd: `${command}_abort` },
		])(
			"shows $running as busy under its own label and holds $held",
			async ({ running, held, cmd }) => {
				mockInvoke.mockImplementation((name) =>
					name === cmd
						? new Promise((resolve) => {
								release = () => resolve("committed");
							})
						: Promise.resolve(undefined),
				);
				render(OperationBanner, {
					props: {
						info: makeInfo({ op_type }),
						repoPath: "/repo",
						resolved: true,
					},
				});

				await fireEvent.click(screen.getByRole("button", { name: running }));
				await waitFor(() =>
					expect(mockInvoke).toHaveBeenCalledWith(cmd, expect.anything()),
				);

				const pressed = screen.getByRole("button", { name: running });
				expect(pressed).toHaveAttribute("aria-busy", "true");
				expect(pressed).toBeEnabled();
				expect(screen.getByRole("button", { name: held })).toBeDisabled();
			},
		);
	});
});
