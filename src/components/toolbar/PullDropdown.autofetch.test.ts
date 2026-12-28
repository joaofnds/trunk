import { screen, waitFor } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	aFetchReport,
	CHECKED_AT,
	type FetchFailure,
	RETRY_AT,
} from "../../__tests__/helpers/fetch-report.js";
import { TooltipPage } from "../../__tests__/helpers/hovered-tooltip.js";
import { renderPull } from "../../__tests__/helpers/pull-options.js";
import { idleRemote } from "../../__tests__/helpers/remote-state.js";
import type { AutofetchReport } from "../../lib/remote/autofetch-status.js";
import PullDropdown from "./PullDropdown.svelte";

const WHAT_IS_WRONG = "couldn't find remote ref refs/heads/gone";
const NO_SUCH_BRANCH: FetchFailure = {
	code: "remote_error",
	message: `fatal: ${WHAT_IS_WRONG}`,
};
const checkedTime = new Date(CHECKED_AT).toLocaleTimeString();
const retryTime = new Date(RETRY_AT).toLocaleTimeString();

describe(PullDropdown, () => {
	describe("Pull automatic fetch status", () => {
		it.each<{ report: AutofetchReport; expected: string }>([
			{
				report: aFetchReport("unchanged"),
				expected: `origin: last checked ${checkedTime}`,
			},
			{
				report: aFetchReport("failed", NO_SUCH_BRANCH),
				expected: `origin: Could not fetch: ${WHAT_IS_WRONG}; last checked ${checkedTime}; retry after ${retryTime}`,
			},
			{
				report: aFetchReport("failed", {
					code: "remote_error",
					message: [
						"** WARNING: connection is not using a post-quantum key exchange algorithm.",
						"Connection closed by 203.0.113.7 port 22",
						"fatal: Could not read from remote repository.",
						"",
						"Please make sure you have the correct access rights",
						"and the repository exists.",
					].join("\n"),
				}),
				expected:
					"origin: Could not fetch: Connection closed by 203.0.113.7 port 22; last checked",
			},
			{
				report: aFetchReport("failed", {
					code: "remote_error",
					message: [
						"From https://git.example/repo",
						"   1b2c3d4..5e6f7a8  main       -> origin/main",
						" ! [rejected]        v1         -> v1  (would clobber existing tag)",
					].join("\n"),
				}),
				expected:
					"origin: Could not fetch: [rejected] v1 -> v1 (would clobber existing tag); last checked",
			},
			{
				report: aFetchReport("failed", {
					code: "remote_error",
					message: "git could not be started",
				}),
				expected:
					"origin: Could not fetch: git could not be started; last checked",
			},
			{
				report: aFetchReport("failed", {
					code: "auth_failure",
					message:
						"fatal: could not read Username for 'https://git.example': terminal prompts disabled",
				}),
				expected:
					"origin: Could not fetch because authentication failed. Check your SSH key or credential helper; last checked",
			},
			{
				report: aFetchReport("timed_out", {
					code: "timed_out",
					message: "git ran past its deadline and was stopped",
				}),
				expected: "origin: automatic fetch timed out; last checked",
			},
			{
				report: aFetchReport("cancelled"),
				expected: "origin: automatic fetch cancelled; last checked",
			},
			{
				report: { ...aFetchReport("unchanged"), graph_error: "graph_changed" },
				expected: "The graph could not refresh; try refreshing the repository.",
			},
			{
				report: {
					...aFetchReport("unchanged"),
					remotes: [],
					graph_error: "graph_changed",
				},
				expected: "The graph could not refresh; try refreshing the repository.",
			},
			{
				report: {
					...aFetchReport("failed"),
					remotes: [],
					job_error: "Automatic fetch could not start; try Fetch.",
				},
				expected: "Automatic fetch could not start; try Fetch.",
			},
		])(
			"associates the on-demand status $expected with Pull",
			({ report, expected }) => {
				const state = idleRemote();
				state.fetchedInBackground(report);
				renderPull({ remoteState: state });

				expect(
					screen.getByRole("button", { name: "Pull" }),
				).toHaveAccessibleDescription(expect.stringContaining(expected));
			},
		);

		it("updates an open tooltip and accessible status after a failed check", async () => {
			const tooltips = TooltipPage.untilTestEnds();
			const state = idleRemote();
			state.fetchedInBackground(aFetchReport("unchanged"));
			renderPull({ remoteState: state });
			const pull = screen.getByRole("button", { name: "Pull" });
			tooltips.focus(pull);

			state.fetchedInBackground(aFetchReport("failed", NO_SUCH_BRANCH));

			await waitFor(() =>
				expect(tooltips.tooltip).toHaveTextContent(
					`origin: Could not fetch: ${WHAT_IS_WRONG}; last checked ${checkedTime}; retry after ${retryTime}`,
				),
			);
			expect(pull).toHaveAccessibleDescription(
				expect.stringContaining(WHAT_IS_WRONG),
			);
		});
	});
});
