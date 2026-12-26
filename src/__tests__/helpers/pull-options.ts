import { fireEvent, render, screen } from "@testing-library/svelte";
import PullDropdown from "../../components/toolbar/PullDropdown.svelte";
import type { RemoteState } from "../../lib/remote/remote-state.svelte.js";
import { idleRemote } from "./remote-state.js";
import { repliesShown } from "./replies-shown.js";

interface PullButtons {
	readonly disabled?: boolean;
	readonly remoteState?: RemoteState;
	readonly onpull?: () => void;
}

export function renderPull({
	disabled = false,
	remoteState = idleRemote(),
	onpull = () => {},
}: PullButtons = {}): void {
	render(PullDropdown, {
		props: { repoPath: "/repo", disabled, remoteState, onpull },
	});
}

export function pullOptions(): HTMLElement {
	return screen.getByRole("button", { name: "Pull options" });
}

export async function openPullOptions(): Promise<void> {
	await fireEvent.click(pullOptions());
	await repliesShown();
}
