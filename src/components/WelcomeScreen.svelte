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
import type { StatusDotTone } from "../lib/ui/StatusDot.svelte";
import StatusLine from "../lib/ui/StatusLine.svelte";
import FolderPath from "./files/FolderPath.svelte";

interface Props {
	/** A missing choice opens the native folder chooser. */
	onopen: (choice?: RecentRepo) => void;
	opening: Opening | null;
	failure: string | null;
}

interface OpenStatus {
	readonly tone: StatusDotTone;
	readonly words: string;
}

const { onopen, opening, failure }: Props = $props();

const says = $derived.by((): OpenStatus | null => {
	if (opening) return { tone: "busy", words: underWay(opening) };

	return failure === null ? null : { tone: "fault", words: failure };
});

let openRow: HTMLDivElement;

function underWay({ machine }: Opening): string {
	return machine === null ? "Opening repository…" : `Connecting to ${machine}…`;
}

// Cancel goes with the open it stops, so the keys go to where another open starts.
function cancelOpening() {
	opening?.cancel();
	openRow.querySelector("button")?.focus();
}

interface RecentEntry {
	readonly repo: RecentRepo;
	readonly parent: string;
}

let recents = $state.raw<readonly RecentEntry[]>([]);

const DASHBOARD_RECENT_LIMIT = 10;

onMount(showRecents);

async function showRecents(): Promise<void> {
	try {
		recents = await readRecents();
	} catch (error) {
		reportErrorToast(error, "Could not load the recent repositories");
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
	} catch (error) {
		reportErrorToast(error, "Could not remove the recent repository");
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
			class="flex shrink-0 flex-col items-center gap-6 w-full max-w-welcome px-4"
		>
			<div class="flex flex-col items-center gap-2">
				<h1 class="text-display font-semibold text-text">Trunk</h1>
				<p class="text-body text-text-muted"
					>Git history, beautifully visualized</p
				>
			</div>

			<div class="flex w-full flex-col items-center gap-4" bind:this={openRow}>
				<Button variant="primary" size="lg" onclick={() => onopen()}>
					Open Repository
				</Button>
				<div class="flex min-h-lh w-full justify-center text-callout">
					<StatusLine
						tone={says?.tone}
						children={says ? sentence : undefined}
						action={opening?.machine ? cancel : undefined}
					/>
				</div>
			</div>
		</div>

		{#if recents.length > 0}
			<div class="flex flex-col min-h-0 w-full max-w-welcome px-4">
				<p class="text-callout font-semibold text-text mb-2 px-3">Recent</p>
				<ul class="flex flex-col gap-1 overflow-y-auto">
					{#each recents as { repo, parent } (repo.path)}
						{@const name = repositoryName(repo.path)}
						<li>
							<Row
								variant="entry"
								reveal="fade"
								tooltip={repo.path}
								data-tooltip-shows="when-cut"
								aria-label={`${name}, ${repo.path}`}
								onclick={() => onopen({ path: repo.path, name })}
							>
								<span class="flex flex-1 items-baseline min-w-0 gap-2">
									<span class="truncate font-medium text-text text-body"
										><bdi>{name}</bdi></span
									>
									{#if parent}
										<span class="min-w-0 flex-1"
											><FolderPath path={parent} /></span
										>
									{/if}
								</span>
								{#snippet actions()}
									<Button
										icon
										size="sm"
										variant="ghost"
										aria-label="Remove from recent"
										tooltip="Remove from recent"
										onclick={() => handleRemoveRecent(repo.path)}
									>
										<X />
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

{#snippet sentence()}
	{says?.words}
{/snippet}

{#snippet cancel()}
	<Button size="sm" onclick={cancelOpening}>Cancel</Button>
{/snippet}
