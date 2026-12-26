import { fireEvent, render, screen } from "@testing-library/svelte";
import Toolbar from "../../../components/toolbar/Toolbar.svelte";
import { WindowReview } from "../../../lib/review/window-review.svelte.js";
import { clockContext } from "../clock-context.js";
import { idleRemote } from "../remote-state.js";
import { aTabState } from "../tab-state.js";

export function showToolbar(remoteState = idleRemote()) {
	render(Toolbar, {
		props: {
			repoPath: "/test/repo",
			tab: aTabState(remoteState),
			review: new WindowReview(),
		},
		context: clockContext(),
	});
}

export async function createBranchFromToolbar(name: string) {
	showToolbar();
	await fireEvent.click(screen.getByRole("button", { name: "Branch" }));
	await fireEvent.input(screen.getByLabelText(/Branch name/), {
		target: { value: name },
	});
	await fireEvent.click(screen.getByRole("button", { name: "Create branch" }));
}
