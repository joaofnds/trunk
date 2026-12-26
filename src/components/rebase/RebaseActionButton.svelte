<script lang="ts">
import ChevronDown from "@lucide/svelte/icons/chevron-down";
import type { RebaseAction } from "../../lib/command-arguments.js";
import { popupMenu } from "../../lib/native-menu.js";
import type { PlannedCommit } from "../../lib/rebase/rebase-plan.svelte.js";
import Button from "../../lib/ui/Button.svelte";

interface Props {
	commit: PlannedCommit;
	disabled: boolean;
	onchoose: (action: RebaseAction) => void;
	canmove: (direction: 1 | -1) => boolean;
	onmove: (direction: 1 | -1) => void;
}

const { commit, disabled, onchoose, canmove, onmove }: Props = $props();

const LABELS: Record<RebaseAction, string> = {
	pick: "Pick",
	reword: "Reword",
	squash: "Squash",
	drop: "Drop",
};
const ACTIONS = ["pick", "reword", "squash", "drop"] as const;
const COLORS: Record<RebaseAction, string> = {
	pick: "bg-success",
	reword: "bg-warning",
	squash: "bg-accent-alt",
	drop: "bg-danger",
};

function openMenu(event: MouseEvent & { currentTarget: HTMLElement }) {
	event.stopPropagation();
	void popupMenu(
		[
			ACTIONS.map((action) => ({
				text: LABELS[action],
				checked: commit.action === action,
				action: () => onchoose(action),
			})),
			[
				{
					text: "Move Up",
					enabled: canmove(-1),
					action: () => onmove(-1),
				},
				{
					text: "Move Down",
					enabled: canmove(1),
					action: () => onmove(1),
				},
			],
		],
		event.currentTarget.getBoundingClientRect(),
	);
}
</script>

<span
	class={["dot inline-block shrink-0 rounded-full", COLORS[commit.action]]}
></span>
<Button
	variant="ghost"
	size="sm"
	aria-label="Action for {commit.summary}"
	aria-haspopup="menu"
	data-rebase-action
	{disabled}
	onclick={openMenu}
	>{LABELS[commit.action]}<ChevronDown size={12} /></Button
>

<style>
.dot {
	width: calc(3 * var(--u) / 2);
	height: calc(3 * var(--u) / 2);
}
</style>
