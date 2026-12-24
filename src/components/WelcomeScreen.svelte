<script lang="ts">
import X from "@lucide/svelte/icons/x";
import { onMount } from "svelte";
import { reportErrorToast } from "../lib/error-report.js";
import { pathFromHome, repositoryName, repositoryParent } from "../lib/path.js";
import {
	getRecentRepos,
	type RecentRepo,
	removeRecentRepo,
} from "../lib/picker/recent-repos.js";
import type { Opening } from "../lib/tabs/repository-opens.svelte.js";
import Button from "../lib/ui/Button.svelte";
import Row from "../lib/ui/Row.svelte";
import StatusLine from "../lib/ui/StatusLine.svelte";

interface Props {
	/** A missing choice opens the native folder chooser. */
	onopen: (choice?: RecentRepo) => void;
	opening: Opening | null;
	error: string | null;
}

let { onopen, opening, error }: Props = $props();

let openRow: HTMLDivElement;

// Cancel goes with the open it stops, so the keys go to where another open starts.
function cancelOpening() {
	opening?.cancel();
	openRow.querySelector("button")?.focus();
}

interface RecentEntry {
	readonly repo: RecentRepo;
	/** The folder it sits in, as the user reads it. */
	readonly parent: string;
}

let recents = $state.raw<readonly RecentEntry[]>([]);

// Storage is uncapped (the picker shows full history); the dashboard intentionally
// shows only the most recent few to keep the welcome screen compact.
const DASHBOARD_RECENT_LIMIT = 10;

onMount(showRecents);

async function showRecents(): Promise<void> {
	try {
		recents = await readRecents();
	} catch (e) {
		reportErrorToast(e, "Could not load the recent repositories");
	}
}

async function readRecents(): Promise<RecentEntry[]> {
	const opened = await getRecentRepos();
	const repos = opened.slice(0, DASHBOARD_RECENT_LIMIT);

	return Promise.all(
		repos.map(async (repo) => ({
			repo,
			parent: repositoryParent({
				path: repo.path,
				displayed: await pathFromHome(repo.path),
			}),
		})),
	);
}

async function handleRemoveRecent(path: string) {
	try {
		await removeRecentRepo(path);
	} catch (e) {
		reportErrorToast(e, "Could not remove the recent repository");
		return;
	}

	await showRecents();
}
</script>

<div data-testid="welcome-screen" class="h-full min-h-0 overflow-y-auto bg-bg">
	<div
		class="flex h-full min-h-min flex-col items-center justify-center gap-4 py-4"
	>
		<div
			class="flex shrink-0 flex-col items-center gap-4 w-full max-w-welcome px-4"
		>
			<h1 class="text-display font-semibold text-text">Trunk</h1>
			<p class="text-body text-text-muted"
				>Git history, beautifully visualized</p
			>

			{#if error}
				<div
					role="alert"
					class="error-banner w-full rounded px-4 py-2 text-body"
				>
					{error}
				</div>
			{/if}

			<div class="grid w-full" bind:this={openRow}>
				<Button variant="primary" size="lg" onclick={() => onopen()}>
					Open Repository
				</Button>
			</div>
			{#if opening?.machine}
				<div class="w-full">
					<StatusLine tone="busy">
						Connecting to {opening.machine}…
						{#snippet action()}
							<Button size="sm" onclick={cancelOpening}>Cancel</Button>
						{/snippet}
					</StatusLine>
				</div>
			{:else if opening}
				<p role="status" class="text-callout text-text-muted"
					>Opening repository…</p
				>
			{/if}
		</div>

		{#if recents.length > 0}
			<div class="flex flex-col min-h-0 w-full max-w-welcome px-4">
				<p class="text-callout font-semibold text-text mb-2">Recent</p>
				<ul class="flex flex-col gap-1 overflow-y-auto">
					{#each recents as { repo, parent } (repo.path)}
						{@const name = repositoryName(repo.path)}
						<li>
							<Row
								variant="entry"
								reveal="fade"
								title={repo.path}
								aria-label={`${name}, ${repo.path}`}
								onclick={() => onopen({ path: repo.path, name })}
							>
								<span class="flex flex-1 items-baseline min-w-0 gap-2">
									<span class="truncate font-medium text-text text-body"
										><bdi>{name}</bdi></span
									>
									{#if parent}
										<span
											dir="rtl"
											class="min-w-0 flex-1 truncate text-left text-callout text-text-muted"
											><bdi>{parent}</bdi></span
										>
									{/if}
								</span>
								{#snippet actions()}
									<Button
										icon
										size="sm"
										variant="ghost"
										aria-label="Remove from recent"
										title="Remove from recent"
										onclick={() => handleRemoveRecent(repo.path)}
									>
										<X size={12} />
									</Button>
								{/snippet}
							</Row>
						</li>
					{/each}
				</ul>
			</div>
		{/if}
	</div>
</div>

<style>
.error-banner {
	background: var(--color-danger-bg);
	border: 1px solid var(--color-danger-border);
	color: var(--color-danger);
}
</style>
