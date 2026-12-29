<script lang="ts">
import { onMount } from "svelte";
import RecentReposPicker from "./components/picker/RecentReposPicker.svelte";
import RepositoryLoading from "./components/repo/RepositoryLoading.svelte";
import RepoView from "./components/repo/RepoView.svelte";
import { repoPanels } from "./components/repo/repo-panels.js";
import SettingsDialog from "./components/settings/SettingsDialog.svelte";
import Toast from "./components/Toast.svelte";
import TabBar from "./components/tabs/TabBar.svelte";
import Toolbar from "./components/toolbar/Toolbar.svelte";
import TitleBarUpdates from "./components/updates/TitleBarUpdates.svelte";
import WelcomeScreen from "./components/WelcomeScreen.svelte";
import { onAppEvent } from "./lib/app-event.js";
import { installCodeCopy } from "./lib/diff/code-copy.js";
import { installCodeSelection } from "./lib/diff/code-selection.js";
import { installParagraphSelection } from "./lib/diff/paragraph-selection.js";
import { installSelectionBand } from "./lib/diff/selection-band.svelte.js";
import { provideFileLabelStyle } from "./lib/files/file-label-style.svelte.js";
import { onMac } from "./lib/keyboard.js";
import { provideMachineConnections } from "./lib/machines/machine-connections.svelte.js";
import { onMenuCommand } from "./lib/menu-command.js";
import { provideMinuteClock } from "./lib/minute-clock.svelte.js";
import { repositoryName } from "./lib/path.js";
import { PaneLayout } from "./lib/repo/pane-layout.svelte.js";
import { WindowReview } from "./lib/review/window-review.svelte.js";
import { getScheduler } from "./lib/scheduler.js";
import { WindowZoom } from "./lib/settings/window-zoom.svelte.js";
import { RepositoryOpens } from "./lib/tabs/repository-opens.svelte.js";
import { TabAutofetch } from "./lib/tabs/tab-autofetch.svelte.js";
import type { TabInfo } from "./lib/tabs/tab-info.js";
import { showClosedGroupMenu, showTabMenu } from "./lib/tabs/tab-menus.js";
import { WindowTabs } from "./lib/tabs/window-tabs.svelte.js";
import { showToast } from "./lib/toast.svelte.js";
import Button from "./lib/ui/Button.svelte";
import PaneMessage from "./lib/ui/PaneMessage.svelte";
import { AppUpdates } from "./lib/updates/app-updates.svelte.js";
import { provideUpdatePreparation } from "./lib/updates/updates-context.js";
import { ViewSettings } from "./lib/view-settings.svelte.js";
import { onWindowShortcuts } from "./lib/window-shortcuts.js";
import { WindowState } from "./lib/window-state.svelte.js";

provideFileLabelStyle();
provideMachineConnections();
onMount(() => installCodeCopy(document));
onMount(() => installCodeSelection(document));
onMount(() => installParagraphSelection(document));
onMount(() => installSelectionBand(document));

const scheduler = getScheduler();
provideMinuteClock();
const updates = new AppUpdates({
	random: Math.random,
	startupReady: () =>
		tabs.restored &&
		viewSettings.loaded &&
		tabs.all.every((tab) => tabs.isRecovered(tab)),
});
provideUpdatePreparation(updates.preparation);
const WINDOW_BUTTONS_WIDTH = 78;
const windowState = new WindowState();
const windowButtonsShown = $derived(onMac() && !windowState.fullscreen);
const zoom = new WindowZoom();
const viewSettings = new ViewSettings();
onMount(() => void viewSettings.load());
const review = new WindowReview();
onMount(() => review.load());
const panes = new PaneLayout({ reviewing: () => review.open });

const frozen = () => updates.frozen;
const revealActive = () => tabBar?.revealActive();
const tabs: WindowTabs = new WindowTabs({
	scheduler,
	newId: () => crypto.randomUUID(),
	groupsMachines: () => viewSettings.machineGrouping.value,
	frozen,
	revealActive,
	drawable: () => viewSettings.loaded,
	opening: (tabId) => opens.isOpening(tabId),
	onunopened: (tab, error) => opens.restoreFailed(tab, error),
	onfetched: (path) => autofetch.checked(path),
	onunrecovered: (error) => updates.report(error),
});
const opens = new RepositoryOpens({ tabs, frozen, revealActive });
const autofetch = new TabAutofetch({
	scheduler,
	tabs,
	attended: () => windowState.focused && !updates.frozen,
	restarting: () => updates.frozen || updates.waiting,
});
updates.preparation.register({ capture: () => tabs.captureForUpdate() });

let tabBar: ReturnType<typeof TabBar> | undefined;
let settingsOpen = $state(false);

// Page order shows nothing here, since the views stack in one place. Moving a view when
// the strip reorders would drop its scroll offsets and its focus.
const tabViews = $derived(tabs.all.toSorted(byId));

function openSettings(): void {
	settingsOpen = true;
}

function byId(one: TabInfo, other: TabInfo): number {
	if (one.id === other.id) return 0;

	return one.id < other.id ? -1 : 1;
}

onWindowShortcuts({
	tabs,
	opens,
	zoom,
	panes,
	openSettings,
});
onMenuCommand({ event: "settings-open", name: "Settings" }, openSettings);
onMenuCommand({ event: "review-toggle", name: "Toggle Review Panel" }, () =>
	review.press(),
);
onAppEvent("watch-unavailable", ({ repo }) => {
	const name = repositoryName(repo);
	showToast(
		`Changes made outside Trunk won't show in ${name} until you close it and open it again.`,
		"error",
	);
});
</script>

<!-- A restart freezes the two inert boxes and not the root, since the update
     panel between them is where the user calls the restart off. -->
<div class="flex flex-col h-screen bg-bg">
	<header
		data-tauri-drag-region
		class="flex items-center flex-shrink-0 box-content h-topbar border-b border-border bg-surface"
		style:padding-left="{windowButtonsShown
			? WINDOW_BUTTONS_WIDTH / zoom.level
			: 0}px"
	>
		<div
			data-tauri-drag-region
			class="flex h-full min-w-0 flex-1 items-center"
			inert={updates.frozen}
		>
			<TabBar
				bind:this={tabBar}
				{tabs}
				oncontextmenu={(id, event) => showTabMenu(tabs, id, event)}
				onclosedmenu={(id, event) => showClosedGroupMenu(tabs, id, event)}
			/>
			<div data-tauri-drag-region class="flex-1 min-w-6 h-full"></div>
			{#if tabs.active?.repoPath && tabs.repositories.isReady(tabs.active)}
				<Toolbar
					repoPath={tabs.active.repoPath}
					tab={tabs.states.of(tabs.activeId)}
					{review}
				/>
			{/if}
		</div>
		<TitleBarUpdates {updates} />
	</header>

	<div class="flex min-h-0 flex-1 flex-col" inert={updates.frozen}>
		<div class="stacked flex-1 overflow-hidden">
			{#if tabs.restoreError !== null}
				<PaneMessage tone="fault" cause={tabs.restoreError}>
					Could not restore tabs
					{#snippet actions()}
						<Button onclick={() => void tabs.restore()}>Retry</Button>
					{/snippet}
				</PaneMessage>
			{/if}
			{#each tabViews as tab (tab.id)}
				<div
					class="flex flex-col"
					class:invisible={tab.id !== tabs.activeId}
					class:pointer-events-none={tab.id !== tabs.activeId}
				>
					{#if tab.repoPath}
						{#if viewSettings.diff && tabs.isDrawn(tab)}
							{#key tab.repoPath}
								<RepoView
									panels={repoPanels}
									repoPath={tab.repoPath}
									tab={tabs.states.of(tab.id)}
									{panes}
									tabActive={tab.id === tabs.activeId}
									windowFocused={windowState.focused}
									windowReview={review}
									contentMode={viewSettings.contentMode.value}
									oncontentmodechange={(mode) =>
										viewSettings.contentMode.choose(mode)}
									diffPreferences={viewSettings.diff}
									treeView={viewSettings.treeView}
									columnVisibility={viewSettings.columnVisibility}
									onready={() => {
										if (tab.repoPath) tabs.repositories.viewReady(tab);
									}}
								/>
							{/key}
						{:else}
							<RepositoryLoading
								repoPath={tab.repoPath}
								tabActive={tab.id === tabs.activeId}
							/>
						{/if}
					{:else}
						<WelcomeScreen
							opening={opens.openingIn(tab.id)}
							failure={tabs.states.of(tab.id).openError}
							onopen={(choice) => opens.open(tab.id, choice)}
						/>
					{/if}
				</div>
			{/each}
		</div>

		{#key opens.picker}
			{#if opens.picker}
				{@const picker = opens.picker}
				<RecentReposPicker
					openingName={opens.nameOpening(picker.tabId)}
					hiddenFolders={viewSettings.hiddenFolders}
					onpick={(choice) => opens.open(picker.tabId, choice, picker)}
					onclose={() => opens.closePicker(picker)}
				/>
			{/if}
		{/key}

		{#if settingsOpen}
			<SettingsDialog
				focused={windowState.focused}
				diffPreferences={viewSettings.diff}
				machineGrouping={viewSettings.machineGrouping}
				onclose={() => (settingsOpen = false)}
			/>
		{/if}

		<Toast shownRepositoryPath={tabs.active?.repoPath ?? null} />
	</div>
</div>
