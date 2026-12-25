import { render, screen, waitFor } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import {
	aFetchReport,
	CHECKED_AT,
	RETRY_AT,
} from "../../__tests__/helpers/fetch-report.js";
import { TooltipPage } from "../../__tests__/helpers/hovered-tooltip.js";
import { idleRemote } from "../../__tests__/helpers/remote-state.js";
import type { AutofetchReport } from "../../lib/remote/autofetch-status.js";
import PullDropdown from "./PullDropdown.svelte";

const checkedTime = new Date(CHECKED_AT).toLocaleTimeString();
const retryTime = new Date(RETRY_AT).toLocaleTimeString();

describe("Pull automatic fetch status", () => {
	it.each<{ report: AutofetchReport; expected: string }>([
		{
			report: aFetchReport("unchanged"),
			expected: `origin: last checked ${checkedTime}`,
		},
		{
			report: aFetchReport("failed", "automatic fetch failed"),
			expected: `origin: automatic fetch failed; last checked ${checkedTime}; retry after ${retryTime}`,
		},
		{
			report: aFetchReport("unsupported", "automatic fetch unavailable"),
			expected: `origin: automatic fetch unavailable; use Fetch; last checked ${checkedTime}; retry after ${retryTime}`,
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
		{
			report: {
				...aFetchReport("cancelled"),
				remotes: [
					{
						...aFetchReport("cancelled").remotes[0],
						metadata_error_code: "fetch_head_error",
						metadata_error_message: "Fetch metadata could not be restored.",
					},
				],
			},
			expected: "automatic fetch cancelled; last checked",
		},
	])(
		"associates the on-demand status $expected with Pull",
		({ report, expected }) => {
			const state = idleRemote();
			state.fetchedInBackground(report);
			render(PullDropdown, {
				props: {
					repoPath: "/repo",
					disabled: false,
					remoteState: state,
					onpull() {},
				},
			});

			expect(
				screen.getByRole("button", { name: "Pull" }),
			).toHaveAccessibleDescription(expect.stringContaining(expected));
		},
	);

	it("keeps cancellation and metadata cleanup failure visible together", () => {
		const state = idleRemote();
		state.fetchedInBackground({
			...aFetchReport("cancelled"),
			remotes: [
				{
					...aFetchReport("cancelled").remotes[0],
					metadata_error_code: "fetch_head_error",
					metadata_error_message: "Fetch metadata could not be restored.",
				},
			],
		});
		render(PullDropdown, {
			props: {
				repoPath: "/repo",
				disabled: false,
				remoteState: state,
				onpull() {},
			},
		});

		expect(
			screen.getByRole("button", { name: "Pull" }),
		).toHaveAccessibleDescription(
			expect.stringContaining(
				`automatic fetch cancelled; last checked ${checkedTime}; Fetch metadata could not be restored.`,
			),
		);
	});

	it("updates an open tooltip and accessible status after a failed check", async () => {
		const tooltips = TooltipPage.untilTestEnds();
		const state = idleRemote();
		state.fetchedInBackground(aFetchReport("unchanged"));
		render(PullDropdown, {
			props: {
				repoPath: "/repo",
				disabled: false,
				remoteState: state,
				onpull() {},
			},
		});
		const pull = screen.getByRole("button", { name: "Pull" });
		tooltips.focus(pull);

		state.fetchedInBackground(aFetchReport("failed", "automatic fetch failed"));

		await waitFor(() =>
			expect(tooltips.tooltip).toHaveTextContent(
				`origin: automatic fetch failed; last checked ${checkedTime}; retry after ${retryTime}`,
			),
		);
		expect(pull).toHaveAccessibleDescription(
			expect.stringContaining("automatic fetch failed"),
		);
	});
});
