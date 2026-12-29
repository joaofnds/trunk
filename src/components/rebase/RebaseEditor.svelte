<script lang="ts">
import Sortable from "sortablejs";
import { tick, untrack } from "svelte";
import type {
	RebaseAction,
	RebaseTodoAction,
} from "../../lib/command-arguments.js";
import type { RebaseTodoItem } from "../../lib/command-replies.js";
import { findScope } from "../../lib/find-scope.js";
import { itemAt } from "../../lib/item-at.js";
import { FAST_MS, motionDuration } from "../../lib/motion-duration.js";
import { RebaseColumns } from "../../lib/rebase/rebase-columns.svelte.js";
import { findInPlan, type PlanMatch } from "../../lib/rebase/rebase-find.js";
import { onRebaseKeys } from "../../lib/rebase/rebase-keys.js";
import { RebaseMessage } from "../../lib/rebase/rebase-message.svelte.js";
import { RebasePlan } from "../../lib/rebase/rebase-plan.svelte.js";
import type { RebaseBase } from "../../lib/rebase/rebase-preview.svelte.js";
import { registerUpdateBlocker } from "../../lib/updates/updates-context.js";
import PaneFind from "../PaneFind.svelte";
import RebaseColumnHeader from "./RebaseColumnHeader.svelte";
import RebaseFooter from "./RebaseFooter.svelte";
import RebaseMessageDialog from "./RebaseMessageDialog.svelte";
import RebaseRow from "./RebaseRow.svelte";
import RebaseToolbar from "./RebaseToolbar.svelte";

interface Props {
	repoPath: string;
	commits: readonly RebaseTodoItem[];
	branchName: string;
	base: RebaseBase;
	onclose: () => void;
	onstart: (steps: readonly RebaseTodoAction[]) => Promise<void>;
	onfocuschange: (oid: string) => void;
}

const {
	repoPath,
	commits,
	branchName,
	base,
	onclose,
	onstart,
	onfocuschange,
}: Props = $props();

const uid = $props.id();
const messageId = `${uid}-message-editor`;
const problemId = `${uid}-problem`;

let running = $state(false);
let editor = $state<HTMLElement>();
let list = $state<HTMLElement>();
let find = $state<ReturnType<typeof PaneFind<PlanMatch>>>();
const found = $derived(find?.currentMatch());

const columns = new RebaseColumns(untrack(() => repoPath));
const plan = new RebasePlan({
	commits: () => commits,
	onfocus: (oid) => onfocuschange(oid),
});
const message = new RebaseMessage({
	plan,
	held: () => running,
	onclose: () => focusCurrent(),
});
const ready = $derived(plan.problem === null && !message.open);

onRebaseKeys({
	plan,
	message,
	editor: () => editor,
	messageDialog: () => document.getElementById(messageId),
	held: () => running,
	act: (action) => act(plan.cursor, action),
	move: (direction) => move(plan.cursor, plan.cursor + direction),
	reveal: () => void tick().then(revealCurrent),
});
registerUpdateBlocker(
	() => "Finish or cancel the rebase editor before restarting.",
);

/** Selecting the row would read its files and stats, so that waits until the reader
 *  leaves Find. */
function revealMatch() {
	list
		?.querySelector("mark")
		?.scrollIntoView({ block: "nearest", inline: "nearest" });
}

export function openFind() {
	if (!running) find?.openFind();
}

function leaveFind(match: PlanMatch | undefined) {
	if (message.open) {
		document.getElementById(messageId)?.querySelector("input")?.focus();
		return;
	}

	if (match) plan.place(match.row);
	focusCurrent();
}

function currentRow(): HTMLElement | null {
	const selector = `[data-rebase-row="${plan.cursor}"]`;
	return list?.querySelector<HTMLElement>(selector) ?? null;
}

function focusCurrent() {
	currentRow()?.focus();
}

function revealCurrent() {
	currentRow()?.scrollIntoView({ block: "nearest" });
}

/** The list is drawn anew in the new order, so the keys it held go back to
 *  it. */
function move(from: number, to: number) {
	const heldKeys = list?.contains(document.activeElement);
	plan.move(from, to);
	void tick().then(() => {
		if (heldKeys) focusCurrent();
		revealCurrent();
	});
}

function act(index: number, action: RebaseAction) {
	const commit = itemAt(plan.items, index);
	if (message.isOn(commit)) message.close();
	plan.act(commit.oid, action);
}

function choose(index: number, action: RebaseAction) {
	act(index, action);
	if (action === "reword" || action === "squash") message.edit(index);
}

function reset() {
	message.close();
	plan.reset();
}

async function start() {
	if (!ready || running) return;

	running = true;
	try {
		await onstart(plan.steps);
	} finally {
		running = false;
	}
}

function reorderable(node: HTMLElement) {
	const sortable = Sortable.create(node, {
		animation: motionDuration(FAST_MS),
		forceFallback: true,
		ghostClass: "rebase-row-ghost",
		chosenClass: "rebase-row-chosen",
		dragClass: "rebase-row-drag",
		fallbackClass: "rebase-row-fallback",
		filter: "[data-rebase-action]",
		preventOnFilter: false,
		disabled: running,
		onStart: ({ oldIndex }) => {
			if (oldIndex !== undefined) plan.place(oldIndex);
		},
		onEnd: ({ oldIndex, newIndex }) => {
			if (oldIndex === undefined || newIndex === undefined) return;

			if (oldIndex !== newIndex) move(oldIndex, newIndex);
		},
	});
	return () => sortable.destroy();
}
</script>

<div
	class="rebase-editor keyed-list flex h-full flex-col bg-bg outline-none"
	tabindex="-1"
	data-testid="rebase-editor"
	aria-owns={message.open ? messageId : undefined}
	bind:this={editor}
	{@attach findScope(openFind, () => find?.closeFind() ?? false)}
	{@attach (node) => node.focus()}
>
	<RebaseToolbar
		branch={branchName}
		{base}
		changed={plan.changed}
		held={running}
		onfind={openFind}
		onreset={reset}
	/>
	<PaneFind
		bind:this={find}
		placeholder="Find in rebase plan…"
		matches={(text) => findInPlan(plan, text)}
		onmatch={revealMatch}
		onclose={leaveFind}
	/>
	<RebaseColumnHeader {columns} />

	<!-- A drag moves the rows itself, so they are drawn anew once the order
	     changes rather than moved a second time. -->
	{#key plan.order}
		<div
			class="flex-1 overflow-y-auto"
			role="listbox"
			aria-label="Commits to rebase"
			bind:this={list}
			{@attach reorderable}
		>
			{#each plan.items as commit, index (commit.oid)}
				{@const problem =
					plan.problem?.index === index ? plan.problem.message : null}
				<div class="relative">
					<RebaseRow
						{commit}
						message={plan.messageAt(index).shown}
						{index}
						{columns}
						current={plan.cursor === index}
						held={running}
						match={found?.row === index ? found : undefined}
						problemId={problem === null ? undefined : problemId}
						onselect={() => plan.press(index)}
						onedit={() => message.edit(index)}
						onact={(action) => choose(index, action)}
						canmove={(direction) => plan.holds(index + direction)}
						onmove={(direction) => move(index, index + direction)}
					/>
					{#if problem !== null}
						<div
							class="bg-danger-bg-subtle px-3 py-1 text-small leading-normal text-danger"
							id={problemId}
							aria-hidden="true"
						>
							{problem}
						</div>
					{/if}
					{#if message.isOn(commit)}
						<div class="message">
							<RebaseMessageDialog
								id={messageId}
								title={commit.action === "squash"
									? "Edit Squash Message"
									: "Reword Commit Message"}
								{message}
							/>
						</div>
					{/if}
				</div>
			{/each}
		</div>
	{/key}

	<RebaseFooter {ready} {running} oncancel={onclose} onstart={start} />
</div>

<style>
.rebase-editor {
	--rebase-action-width: calc(45 * var(--u) / 2);
}

:global(.rebase-row-ghost) {
	opacity: var(--opacity-drag-ghost);
}

:global(.rebase-row-chosen) {
	background: var(--color-selected-row);
}

:global(.rebase-row-drag) {
	opacity: 0;
}

:global(.rebase-row-fallback) {
	background: var(--color-surface);
	box-shadow: var(--shadow-sm);
	opacity: var(--opacity-dragged);
}

.message {
	position: absolute;
	top: 100%;
	left: calc(12 * var(--u));
	right: calc(12 * var(--u));
	z-index: var(--layer-pane);
}
</style>
