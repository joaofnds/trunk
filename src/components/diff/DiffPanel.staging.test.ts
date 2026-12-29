import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import DiffPanel from "../../__tests__/helpers/diff/controlled-diff-panel.svelte";
import { rowOf, selectLines } from "../../__tests__/helpers/diff/diff-lines.js";
import { diffPanelHost } from "../../__tests__/helpers/diff/diff-panel-host.js";
import {
	diffProps,
	flushPrefs,
	showDiff,
} from "../../__tests__/helpers/diff/shown-diff.js";
import {
	hunkActionsShown,
	sentLines,
	showWorkingDiff,
} from "../../__tests__/helpers/diff/working-diff.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../lib/machines/machine-connections.svelte.js";
import {
	DISCARD,
	STAGING,
	UNSTAGING,
} from "../../lib/machines/unconfirmed-writes.svelte.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

describe(DiffPanel, () => {
	describe("staging", () => {
		describe.each(["inline", "split"] as const)(
			"in the %s layout",
			(layout) => {
				beforeEach(() => {
					host.preferences.set("diff_layout_mode", layout);
				});

				it.each([
					{ kind: "unstaged", offered: ["Stage hunk", "Discard hunk"] },
					{ kind: "staged", offered: ["Unstage hunk"] },
					{ kind: "commit", offered: [] },
				] as const)(
					"offers $offered on a hunk of $kind changes",
					async ({ kind, offered }) => {
						await showDiff({ kind, repoPath: "/repo" });

						expect(hunkActionsShown()).toEqual(offered);
					},
				);

				it("offers no hunk action on a file shown whole", async () => {
					await showDiff({
						contentMode: "full",
						kind: "unstaged",
						repoPath: "/repo",
					});

					expect(hunkActionsShown()).toEqual([]);
				});

				it("stages the hunk as the diff shows it while whitespace changes are ignored", async () => {
					host.preferences.set("diff_ignore_whitespace", true);
					await showDiff({ kind: "unstaged", repoPath: "/repo" });

					await fireEvent.click(
						screen.getByRole("button", { name: "Stage hunk" }),
					);
					await flushPrefs();

					expect(host.sent("stage_hunk")).toEqual([
						expect.objectContaining({
							options: expect.objectContaining({ ignoreWhitespace: true }),
						}),
					]);
				});
			},
		);

		describe("when the selection holds context lines", () => {
			it("draws no comment action when its changed lines are all removed ones on the working tree", async () => {
				await showWorkingDiff("unstaged");

				await selectLines("import { foo } from 'bar';", "const x = 1;");

				expect(
					screen.queryByRole("button", { name: /^Comment on \d+ Lines?$/ }),
				).toBeNull();
			});

			it("counts only the changed lines on its staging actions", async () => {
				await showWorkingDiff("unstaged");

				await selectLines("const x = 2;", "export { x };");

				expect(
					screen.getByRole("button", { name: "Stage lines (2)" }),
				).toBeTruthy();
				expect(
					screen.getByRole("button", { name: "Discard lines (2)" }),
				).toBeTruthy();
			});

			it("stages only the changed lines", async () => {
				await showWorkingDiff("unstaged");
				await selectLines("const x = 2;", "export { x };");

				await fireEvent.click(
					screen.getByRole("button", { name: "Stage lines (2)" }),
				);

				await waitFor(() =>
					expect(sentLines(host, "stage_lines")).toEqual([2, 3]),
				);
			});

			it("discards only the changed lines", async () => {
				host.dialog.confirms();
				await showWorkingDiff("unstaged");
				await selectLines("const x = 2;", "export { x };");

				await fireEvent.click(
					screen.getByRole("button", { name: "Discard lines (2)" }),
				);

				await waitFor(() =>
					expect(sentLines(host, "discard_lines")).toEqual([2, 3]),
				);
				expect(host.dialog.questions).toEqual([
					"Discard 2 selected lines? This cannot be undone.",
				]);
			});

			it("names one discarded line in the singular", async () => {
				await showWorkingDiff("unstaged");
				await selectLines("const x = 2;", "const x = 2;");

				await fireEvent.click(
					screen.getByRole("button", { name: "Discard lines (1)" }),
				);

				await waitFor(() =>
					expect(host.dialog.questions).toEqual([
						"Discard 1 selected line? This cannot be undone.",
					]),
				);
			});

			it("reports one discarded line in the singular", async () => {
				host.dialog.confirms();
				await showWorkingDiff("unstaged");
				await selectLines("const x = 2;", "const x = 2;");

				await fireEvent.click(
					screen.getByRole("button", { name: "Discard lines (1)" }),
				);

				await waitFor(() =>
					expect(toastsShown()).toEqual([
						{ message: "Discarded 1 line", kind: "success" },
					]),
				);
			});

			it("unstages only the changed lines", async () => {
				await showWorkingDiff("staged");
				await selectLines("const x = 2;", "export { x };");

				await fireEvent.click(
					screen.getByRole("button", { name: "Unstage lines (2)" }),
				);

				await waitFor(() =>
					expect(sentLines(host, "unstage_lines")).toEqual([2, 3]),
				);
			});

			it.each([
				{ kind: "unstaged", action: "Stage hunk", command: "stage_hunk" },
				{ kind: "staged", action: "Unstage hunk", command: "unstage_hunk" },
			] as const)(
				"acts on the whole hunk from $kind changes while no changed line is selected",
				async ({ kind, action, command }) => {
					await showWorkingDiff(kind);
					await selectLines("export { x };", "export { x };");

					await fireEvent.click(screen.getByRole("button", { name: action }));

					await waitFor(() => expect(host.commands).toContain(command));
				},
			);

			it.each([
				{
					kind: "unstaged",
					action: "Stage hunk",
					command: "stage_hunk",
					write: STAGING,
				},
				{
					kind: "staged",
					action: "Unstage hunk",
					command: "unstage_hunk",
					write: UNSTAGING,
				},
			] as const)(
				"holds $command as unconfirmed over its repository, with no toast, when its connection ended",
				async ({ kind, action, command, write }) => {
					const onDelta = "tailnet://delta/home/me/atlas";
					const connections = new MachineConnections(
						new FakeScheduler(),
						() => new Promise(() => {}),
					);
					host.refuses(command, {
						code: "connection_ended",
						message: "The connection to delta ended before it answered.",
					});
					render(DiffPanel, {
						props: diffProps({ kind, repoPath: onDelta }),
						context: new Map<symbol, unknown>([
							...clockContext(),
							[MACHINE_CONNECTIONS, connections],
						]),
					});
					await flushPrefs();
					await selectLines("export { x };", "export { x };");

					await fireEvent.click(screen.getByRole("button", { name: action }));

					await waitFor(() =>
						expect(connections.unconfirmed.of(onDelta)).toBe(write),
					);
					expect(toastsShown()).toEqual([]);
				},
			);

			it("holds a discarded hunk as unconfirmed under its own name when its connection ended", async () => {
				host.dialog.confirms();
				const onDelta = "tailnet://delta/home/me/atlas";
				const connections = new MachineConnections(
					new FakeScheduler(),
					() => new Promise(() => {}),
				);
				host.refuses("discard_hunk", {
					code: "connection_ended",
					message: "The connection to delta ended before it answered.",
				});
				render(DiffPanel, {
					props: diffProps({ kind: "unstaged", repoPath: onDelta }),
					context: new Map<symbol, unknown>([
						...clockContext(),
						[MACHINE_CONNECTIONS, connections],
					]),
				});
				await flushPrefs();

				await fireEvent.click(
					screen.getByRole("button", { name: "Discard hunk" }),
				);

				await waitFor(() =>
					expect(connections.unconfirmed.of(onDelta)).toBe(DISCARD),
				);
				expect(toastsShown()).toEqual([]);
			});

			it("draws no line number control on a context line where neither comments nor history are taken", async () => {
				await showWorkingDiff("unstaged", { takesComments: false });

				expect(
					rowOf("export { x };").querySelector("[data-gutter-grip]"),
				).toBeNull();
			});
		});
	});
});
