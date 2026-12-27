import { render, screen, waitFor, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { expect } from "vitest";
import type { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import RepoView from "../../../components/repo/RepoView.svelte";
import type { RefsResponse } from "../../../lib/command-replies.js";
import { clockContext } from "../clock-context.js";
import { makeBranch } from "../factories.js";
import { repoViewProps } from "../repo-view-props.js";

export function refsWith(head: string, names: readonly string[]): RefsResponse {
	return {
		detached_head: null,
		local: names.map((name) => makeBranch(name, { is_head: name === head })),
		remote: [],
		tags: [],
		stashes: [],
	};
}

export async function mountRepo(clock: FakeScheduler, tabActive: boolean) {
	const view = render(RepoView, {
		props: repoViewProps({
			tabActive,
		}),
		context: clockContext(clock),
	});
	await screen.findByText("initial commit");
	await waitFor(() =>
		expect(within(headStatus()).getByText("main")).toBeTruthy(),
	);
	await tick();

	return view;
}

export function headStatus(): HTMLElement {
	const status = screen.getByText("0 files changed").parentElement;
	if (!status) throw new Error("missing worktree branch status");

	return status;
}
